use super::super::super::attack_helicopter::{EXPLODE, ROTORS};
use super::*;
use crate::ai::relationships::Disposition;
use crate::npc::Controller;
use crate::projectiles::{ProjectileKind, Projectiles};
use modkit_core::Entity;

pub(in crate::ai::runtime) fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: pairs.iter().map(own).collect(),
    }
}

pub(in crate::ai::runtime) fn track(
    name: &str,
    target: &str,
    origin: &str,
    on_pass: &str,
) -> Entity {
    entity(&[
        ("classname", "path_track"),
        ("targetname", name),
        ("target", target),
        ("origin", origin),
        ("OnPass", on_pass),
    ])
}

pub(in crate::ai::runtime) struct Rig {
    pub world: World,
    pub scene: Scene,
    pub physics: Physics,
    pub controller: Controller,
    pub ai: AiRuntime,
    pub player: PlayerState,
    /// The sounds of the whole run.
    pub heard: Vec<SoundRequest>,
}

impl Rig {
    pub fn new(world: World) -> Self {
        let mut ai = AiRuntime::new(&world, None);
        ai.enabled = true;
        Self {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            controller: Controller::new(None, Default::default()),
            ai,
            player: PlayerState::default(),
            heard: Vec::new(),
            world,
        }
    }

    pub fn run(&mut self, seconds: f64, mut each: impl FnMut(&Self)) {
        self.run_steps(seconds, |r| each(r));
    }

    fn run_steps(&mut self, seconds: f64, mut each: impl FnMut(&mut Self)) {
        for _ in 0..(seconds / 0.015).round() as usize {
            let Self { world, scene, .. } = self;
            scene.tick(world, self.player.feet, 0.015);
            crate::npc_makers::tick(world, scene, &self.physics, None, 0.015);
            self.ai.tick(
                world,
                scene,
                &mut self.controller,
                &self.physics,
                &[],
                self.player,
            );
            self.heard.append(&mut scene.sounds);
            each(self);
            // Some AI-only tests deliberately omit the projectile stage.
            self.scene.parts.helicopters.dropped.clear();
        }
    }

    pub fn named(&self, name: &str) -> usize {
        crate::entities::named(&self.world, name).unwrap()
    }
}

/// d1_canals_01's first fly-by, on a shorter way: a maker, two relays and a path whose last node
/// removes it.
fn fly_by() -> World {
    World {
        entities: vec![
            entity(&[
                ("classname", "npc_template_maker"),
                ("targetname", "tunnel"),
                ("TemplateName", "chopper"),
                ("StartDisabled", "1"),
                ("MaxNPCCount", "1"),
                ("MaxLiveChildren", "5"),
                ("angles", "0 90 0"),
                ("origin", "0 0 1000"),
                ("OnSpawnNPC", "go,Trigger,,0,-1"),
            ]),
            entity(&[
                ("classname", "logic_relay"),
                ("targetname", "go"),
                ("OnTrigger", "chopper,MoveTopSpeed,,0.5,-1"),
                ("OnTrigger", "chopper,FlyToSpecificTrackViaPath,p3,0.01,-1"),
                ("OnTrigger", "chopper,StartPatrol,,0.01,-1"),
                ("OnTrigger", "chopper,Activate,,0,-1"),
            ]),
            entity(&[
                ("classname", "npc_helicopter"),
                ("targetname", "chopper"),
                ("spawnflags", "2240"),
                ("angles", "0 0 0"),
                ("origin", "50 -200 1100"),
            ]),
            track("p1", "p2", "0 500 1000", ""),
            track("p2", "p3", "0 3000 1000", ""),
            track("p3", "", "0 6000 1000", "chopper,Kill,,0,-1"),
        ],
        ..Default::default()
    }
}

#[test]
fn a_maker_sends_it_along_its_path_until_the_last_node_removes_it() {
    let mut r = Rig::new(fly_by());
    let id = r.named("chopper");
    r.run(0.5, |_| {});
    assert!(r.scene.states[id].killed, "held for its maker");
    r.scene.send_named("tunnel", "Spawn", "", 0.);
    r.run(4., |_| {});
    let at = r.scene.states[id].origin;
    assert!(!r.scene.states[id].killed);
    assert!(at.y > 1500. && at.x.abs() < 300., "{at}");
    let started = |s: &SoundRequest| {
        s.name == ROTORS && matches!(s.patch, Some(PatchOp::Play { .. })) && s.origin.is_some()
    };
    assert_eq!(r.heard.iter().filter(|s| started(s)).count(), 1);
    // The last node kills it: silent at once, gone three seconds on.
    let (mut silent, mut gone) = (None, None);
    r.run(9., |r| {
        let now = r.scene.time;
        let h = &r.scene.parts.helicopters.machines[&id];
        silent = silent.or(h.craft.silent.then_some(now));
        gone = gone.or(r.scene.states[id].killed.then_some(now));
    });
    let (silent, gone) = (silent.expect("silent"), gone.expect("gone"));
    assert!((gone - silent - 3.).abs() < 0.05, "{silent} {gone}");
    let destroyed = |s: &SoundRequest| s.name == ROTORS && s.patch == Some(PatchOp::Destroy);
    assert!(r.heard.iter().any(destroyed));
}

/// A chopper that lives from the start, 600 units up.
fn hunting() -> Rig {
    let mut r = Rig::new(World {
        entities: vec![entity(&[
            ("classname", "npc_helicopter"),
            ("targetname", "chopper"),
            ("origin", "0 0 600"),
        ])],
        ..Default::default()
    });
    r.player.feet = Vec3::new(1200., 0., 0.);
    r
}

fn rounds(r: &Rig) -> usize {
    r.ai.shots.iter().map(|s| s.directions.len()).sum()
}

#[test]
fn it_shoots_at_the_player_it_hates_and_not_at_one_the_map_spares() {
    let mut r = hunting();
    r.run(6., |_| {});
    // Charged after its grace period of two seconds, it fires five rounds a think.
    assert!(rounds(&r) > 50, "{}", rounds(&r));
    let shot = &r.ai.shots[0];
    assert_eq!((shot.attacker, shot.damage), (0, 6.));
    assert_eq!(shot.ammo_type, "HelicopterGun");
    let aim = (r.player.center() - shot.origin).normalize();
    assert!(shot.directions[0].dot(aim) > 0.97, "the first goes at him");
    // As d1_canals_01's chopper_state has it.
    let mut spared = hunting();
    let pair = (0, PLAYER);
    spared
        .ai
        .relationship_overrides
        .insert(pair, Disposition::NU);
    spared.run(6., |_| {});
    assert_eq!(rounds(&spared), 0);
}

#[test]
fn it_does_not_see_through_a_wall() {
    let mut r = hunting();
    let sides = [
        (Vec3::X, 640.),
        (-Vec3::X, -600.),
        (Vec3::Y, 2000.),
        (-Vec3::Y, 2000.),
        (Vec3::Z, 2000.),
        (-Vec3::Z, 2000.),
    ];
    let plane = |(normal, distance)| modkit_core::Plane { normal, distance };
    r.world.brushes.push(modkit_core::Brush {
        contents: 1,
        planes: sides.into_iter().map(plane).collect(),
    });
    r.physics = Physics::new(&r.world);
    r.run(6., |_| {});
    assert_eq!(rounds(&r), 0);
}

#[test]
fn it_tells_its_losses_smokes_and_comes_apart_at_the_end() {
    let mut r = hunting();
    r.player.noclip = true;
    r.run(0.5, |_| {});
    let effects = |r: &Rig, kind| {
        r.scene
            .impact_effects
            .iter()
            .filter(|e| e.kind == kind)
            .count()
    };
    assert_eq!(effects(&r, EffectKind::TrailSmoke), 0);
    r.scene.states[0].value = 3000.;
    r.run(0.5, |_| {});
    // From 5600: past a fifth of its health and past thirteenths.
    assert!(effects(&r, EffectKind::TrailSmoke) > 0);
    assert_eq!(effects(&r, EffectKind::GrenadeExplosion), 1);
    // What the damage paths leave of a dead one.
    r.scene.states[0].corpse = true;
    r.run(0.1, |_| {});
    assert!(r.scene.states[0].killed && !r.scene.states[0].visible);
    assert!(r.heard.iter().any(|s| s.name == EXPLODE));
    assert_eq!(effects(&r, EffectKind::GrenadeExplosion), 2);
}

/// The model's attachments and pose parameters are what the aim counts on.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_model_turns_its_gun_where_it_aims() {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let mut world = World {
        entities: vec![entity(&[
            ("classname", "npc_helicopter"),
            ("origin", "0 0 600"),
        ])],
        ..Default::default()
    };
    source_assets::models::append_models(&mut world, &vfs);
    let mut r = Rig::new(world);
    r.player.noclip = true;
    r.run(0.03, |_| {});
    for (pitch, yaw) in [(0., 0.), (30., 0.), (20., 25.), (60., -35.)] {
        let h = r.scene.parts.helicopters.machines.get_mut(&0).unwrap();
        (h.gun.pitch, h.gun.yaw) = (pitch, yaw);
        let h = h.clone();
        let stage = Stage {
            world: &r.world,
            physics: &r.physics,
            player: r.player,
        };
        let model = stage.mounts(&h, &r.scene, 0);
        let bare = World::default();
        let drawn = Stage {
            world: &bare,
            ..stage
        };
        let own = drawn.mounts(&h, &r.scene, 0);
        let aim = |m: &Mounts| (m.muzzle - m.gun).normalize();
        // The two turns do not add up exactly far from straight ahead.
        let near = if pitch < 45. { 0.995 } else { 0.94 };
        assert!(aim(&model).dot(aim(&own)) > near, "{pitch} {yaw}");
        assert!(model.gun.distance(own.gun) < 5.);
        assert!(model.bomb.distance(own.bomb) < 5.);
    }
}

/// d1_canals_09's pipegap triggers: for the sensor under the chopper only, they give it the
/// target of a bomb.
#[test]
fn a_trigger_on_its_way_makes_it_bomb_a_target() {
    let half = Vec3::new(200., 200., 200.);
    let planes = Vec3::AXES.into_iter().flat_map(|axis| {
        [axis, -axis].map(|normal| modkit_core::Plane {
            normal,
            distance: half.x,
        })
    });
    let model = modkit_core::BrushModel {
        id: 1,
        brushes: vec![modkit_core::Brush {
            contents: 1,
            planes: planes.collect(),
        }],
        mins: -half,
        maxs: half,
        ..Default::default()
    };
    let mut r = Rig::new(World {
        entities: vec![
            entity(&[
                ("classname", "npc_helicopter"),
                ("targetname", "chopper"),
                ("target", "p1"),
                ("origin", "0 0 1000"),
            ]),
            track("p1", "p2", "0 0 1000", ""),
            track("p2", "", "4000 0 1000", ""),
            entity(&[
                ("classname", "filter_activator_class"),
                ("targetname", "sensor"),
                ("filterclass", "npc_helicoptersensor"),
            ]),
            entity(&[
                ("classname", "trigger_multiple"),
                ("model", "*1"),
                ("origin", "2000 0 1000"),
                ("spawnflags", "64"),
                ("filtername", "sensor"),
                ("wait", "3"),
                ("OnTrigger", "chopper,DropBombAtTargetAlways,spot,0,-1"),
            ]),
            entity(&[
                ("classname", "info_target"),
                ("targetname", "spot"),
                ("origin", "2600 0 0"),
            ]),
        ],
        brush_models: vec![model],
        ..Default::default()
    });
    r.player.noclip = true;
    r.scene
        .send_named("chopper", "FlyToSpecificTrackViaPath", "p2", 0.5);
    let mut dropped = Vec::new();
    r.run(8., |r| {
        let at = r.scene.states[0].origin.x;
        dropped.extend(r.scene.parts.helicopters.dropped.iter().map(|d| (at, *d)));
    });
    let &(at, released) = dropped.first().expect("released over the trigger");
    assert!((1700. ..2100.).contains(&at), "{at}");
    // Replay the captured command without moving the physics clock. A pause must
    // preserve it and the following two ticks must materialize only one body.
    let mut shots = Projectiles::default();
    r.scene.parts.helicopters.dropped.push(released);
    let mut created = None;
    for dt in [0., 0.015, 0.015] {
        shots.tick(
            &r.world,
            &mut r.scene,
            &mut r.physics,
            r.player.feet,
            false,
            dt,
        );
        if dt == 0. {
            assert!(shots.active.is_empty());
            assert_eq!(r.scene.parts.helicopters.dropped, [released]);
            continue;
        }
        assert!(r.scene.parts.helicopters.dropped.is_empty());
        assert_eq!(shots.active.len(), 1);
        let p = &shots.active[0];
        assert_eq!(p.npc_owner(), Some(0));
        assert_eq!(p.kind, ProjectileKind::ChopperBomb);
        let identity = (p.id, p.body.expect("body on the first live tick"));
        assert_eq!(*created.get_or_insert(identity), identity);
        assert!(p.bomb.is_some());
        assert!(p.position.distance(released.from) < 0.1);
    }
}

pub(in crate::ai::runtime) fn owned_map(name: &str) -> World {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    bsp.world(name).unwrap()
}

/// The basin of d1_canals_02: its trigger sends the chopper in, and it hunts the player there.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_basin_chopper_comes_and_shoots_at_the_player() {
    let mut r = Rig::new(owned_map("d1_canals_02"));
    let id = r.named("underground_npc_basincopter1");
    r.player.feet = Vec3::new(336., -900., -800.);
    r.run(0.5, |_| {});
    for (input, parameter, delay) in [
        ("StartBreakableMovement", "", 0.),
        ("Activate", "", 0.1),
        (
            "FlyToSpecificTrackViaPath",
            "canals_path_heliinyourface1",
            0.25,
        ),
        ("MoveTopSpeed", "", 0.5),
    ] {
        r.scene
            .send_named("underground_npc_basincopter1", input, parameter, delay);
    }
    r.scene.send_named(
        "underground_relat_basincopter02",
        "ApplyRelationship",
        "",
        0.,
    );
    let mut track = Vec::new();
    r.run(40., |r| {
        let h = &r.scene.parts.helicopters.machines[&id];
        track.push((
            r.scene.time,
            r.scene.states[id].origin,
            h.pather.current,
            rounds(r),
        ));
    });
    for (time, at, node, shots) in track.iter().step_by(66) {
        let name = node.and_then(|n| r.world.entities[n].get("targetname"));
        println!("{time:.1} {at:.0} {} {shots}", name.unwrap_or(""));
    }
    assert!(rounds(&r) > 100, "{} rounds", rounds(&r));
}

/// Read each projectile's damage and presentation requests without applying damage.
#[derive(Default)]
struct DropAudit {
    pings: std::collections::HashSet<u64>,
    player_hits: usize,
    marks: u64,
}

impl DropAudit {
    fn step(&mut self, r: &mut Rig, shots: &mut Projectiles, owner: usize) {
        use crate::physics::{projectile_entity, PROJECTILE_ENTITY_BASE};
        use crate::projectiles::chopper_bomb::PING;

        let sounds = r.scene.sounds.len();
        let now = r.scene.time;
        let blast_mark = |e: &&Effect| e.at == now && e.kind == EffectKind::GrenadeExplosion;
        let imported = r.scene.impact_effects.iter().filter(blast_mark).count();
        let damage = shots.tick(
            &r.world,
            &mut r.scene,
            &mut r.physics,
            r.player.feet,
            false,
            0.015,
        );
        r.physics.tick(0.015);
        assert!(r.scene.parts.helicopters.dropped.is_empty());
        for hit in damage {
            assert_eq!(hit.attacker, Attacker::Entity(owner));
            assert!(hit.amount.is_finite() && hit.amount >= 0.);
            self.player_hits += usize::from(hit.target == DamageTarget::Player);
        }
        // Count only new blasts, excluding same-tick impacts imported from the scene.
        let marks = shots.effects.iter().filter(blast_mark).count();
        self.marks += marks.checked_sub(imported).unwrap() as u64;
        assert_eq!(self.marks, shots.diagnostics.grenade_detonations);
        for sound in r.scene.sounds[sounds..].iter().filter(|s| s.name == PING) {
            let emitter = sound.emitter.expect("ping emitter");
            match sound.patch.expect("ping operation") {
                PatchOp::Play { .. } => assert!(self.pings.insert(emitter)),
                PatchOp::Destroy => assert!(self.pings.remove(&emitter)),
                _ => assert!(self.pings.contains(&emitter)),
            }
        }
        let bound = r.physics.dynamic.range(PROJECTILE_ENTITY_BASE..usize::MAX);
        assert_eq!(bound.count(), shots.active.len());
        for (i, p) in shots.active.iter().enumerate() {
            assert_eq!(p.kind, ProjectileKind::ChopperBomb);
            assert_eq!(p.npc_owner(), Some(owner));
            let handle = p.body.expect("live bomb has a physics body");
            assert!(shots.active[..i]
                .iter()
                .all(|other| other.id != p.id && other.body != p.body));
            assert_eq!(r.physics.entity_body(projectile_entity(p.id)), Some(handle));
            assert!(r.physics.body_state(handle).is_some());
        }
    }
}

/// The reservoir of d1_canals_13: its relay starts the bullrush.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_reservoir_chopper_rushes_the_player_with_gun_and_bombs() {
    let mut r = Rig::new(owned_map("d1_canals_13"));
    let id = r.named("canals_npc_reservoircopter01");
    // In the open water.
    r.player.feet = Vec3::new(3000., 600., -300.);
    r.run(0.5, |_| {});
    r.scene
        .send_named("logic_start_helicopter", "Trigger", "", 0.);
    let mut audit = DropAudit::default();
    let baseline = (r.physics.bodies.len(), r.physics.colliders.len());
    let (mut tick, mut bombs) = (0_u32, 0);
    let mut projectiles = Projectiles::default();
    r.run_steps(90., |r| {
        bombs += r.scene.parts.helicopters.dropped.len();
        let at = r.scene.states[id].origin;
        assert!(at.abs().max_element() < 12000., "{at}");
        if tick.is_multiple_of(200) {
            println!(
                "{:.1} {at:.0} {} rounds {bombs} bombs",
                r.scene.time,
                rounds(r)
            );
        }
        tick += 1;
        audit.step(r, &mut projectiles, id);
    });
    assert!(rounds(&r) > 100 && bombs > 5, "{} {bombs}", rounds(&r));
    let d = &projectiles.diagnostics;
    println!(
        "{} rounds, {bombs} drops, {} explosions, {} still active, {} left the world",
        rounds(&r),
        d.grenade_detonations,
        projectiles.active.len(),
        d.out_of_world
    );
    assert_eq!(d.grenades_spawned, bombs as u64);
    assert!(d.grenade_detonations > 0);
    assert_eq!(
        d.grenade_detonations + d.out_of_world + projectiles.active.len() as u64,
        d.grenades_spawned
    );

    // Stop producing drops. Keep the physics world and advance only the clock,
    // projectile and physics stages. The 15 s timeout only bounds this test.
    let cutoff = r.scene.time;
    let residual: Vec<_> = projectiles
        .active
        .iter()
        .map(|p| {
            let age = cutoff - p.spawned_at;
            assert!(age.is_finite() && age >= 0.);
            println!("residual {} age {age:.3}s", p.id);
            (crate::physics::projectile_entity(p.id), p.body.unwrap())
        })
        .collect();
    for _ in 0..1000 {
        if projectiles.active.is_empty() {
            break;
        }
        r.scene.time += 0.015;
        audit.step(&mut r, &mut projectiles, id);
    }
    for (entity, body) in residual {
        assert!(
            r.physics.entity_body(entity).is_none(),
            "{entity} still bound"
        );
        assert!(
            r.physics.body_state(body).is_none(),
            "{body:?} still present"
        );
    }
    assert!(projectiles.active.is_empty());
    assert_eq!(
        (r.physics.bodies.len(), r.physics.colliders.len()),
        baseline
    );
    assert!(audit.pings.is_empty(), "unclosed pings {:?}", audit.pings);
    let d = &projectiles.diagnostics;
    assert_eq!(d.grenades_spawned, bombs as u64);
    assert_eq!(d.grenade_detonations + d.out_of_world, d.grenades_spawned);
    println!(
        "drained in {:.3}s, {} blast effects, {} left the world, {} decals, {} damage events ({} player), none applied",
        r.scene.time - cutoff, audit.marks, d.out_of_world, projectiles.decals.len(),
        d.damage_events, audit.player_hits
    );
}

/// The triggers of d1_canals_01a and _06 send their choppers to a node each: they get there.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_triggers_send_their_choppers_to_their_nodes() {
    let flights = [
        (
            "d1_canals_01a",
            "2813456",
            "chopper_flyby_traincars",
            "fly_over_trains2",
        ),
        ("d1_canals_01a", "2983007", "chopper_flyby", "t19"),
        (
            "d1_canals_06",
            "1599045",
            "canals_npc_05a_heli1",
            "canals_05a_path_heli1_4",
        ),
    ];
    for (map, trigger, chopper, goal) in flights {
        let mut r = Rig::new(owned_map(map));
        r.player.feet = Vec3::new(0., 0., -4000.);
        let entities = r.world.entities.iter();
        let hammer = |e: &Entity| e.get("hammerid") == Some(trigger);
        let trigger = entities.clone().position(hammer).unwrap();
        let (id, goal) = (r.named(chopper), r.named(goal));
        let goal = r.world.entities[goal].origin();
        r.run(0.5, |_| {});
        r.scene.fire(trigger, "OnStartTouch", PLAYER);
        r.scene.fire(trigger, "OnTrigger", PLAYER);
        let (mut near, mut shown) = (f32::MAX, 0);
        r.run(60., |r| {
            let state = &r.scene.states[id];
            if !state.killed {
                near = near.min(state.origin.distance(goal));
                shown += 1;
            }
        });
        let (seconds, left) = (f64::from(shown) * 0.015, !r.scene.states[id].killed);
        println!(
            "{map} {chopper}: {near:.0} from its node, {seconds:.0} s, there at the end: {left}"
        );
        assert!(near < 150., "{map} {chopper}: {near}");
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_first_fly_by_leaves_its_maker_and_follows_its_track() {
    let mut r = Rig::new(owned_map("d1_canals_01"));
    // In room3, where the trigger is.
    r.player.feet = Vec3::new(208., -2328., 380.);
    let id = r.named("chopper_flyby_01");
    r.run(0.5, |_| {});
    let maker = r.world.entities[r.named("chopper_tunnel")].origin();
    r.scene
        .send_named("logic_room3_chopper_01_spawn", "Trigger", "", 0.);
    let mut track = Vec::new();
    r.run(23., |r| {
        let state = &r.scene.states[id];
        if !state.killed {
            track.push((r.scene.time, state.origin));
        }
    });
    let first = track.first().expect("spawned").1;
    assert!(first.distance(maker) < 60., "{first}");
    for name in ["flyby_2", "flyby_3"] {
        let node = r.world.entities[r.named(name)].origin();
        let near = track.iter().map(|(_, at)| at.distance(node));
        let near = near.min_by(f32::total_cmp).unwrap();
        assert!(near < 400., "{name}: {near}");
    }
    // Its last node kills it: gone three seconds later.
    let (since, until) = (track[0].0, track.last().unwrap().0);
    println!("{:.1} s in the air", until - since);
    assert!(r.scene.states[id].killed, "flyby_4 kills it");
}
