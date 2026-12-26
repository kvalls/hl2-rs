use super::super::super::dropship::{sounds, Landing, CLASS};
use super::super::helicopters::tests::{entity, owned_map, track, Rig};
use super::*;
use crate::player_damage::{DMG_AIRBOAT, DMG_BLAST};
use modkit_core::Entity;

/// One tick after another with the bodies in the world, as the game has them.
fn fly(r: &mut Rig, seconds: f64, mut each: impl FnMut(&mut Rig)) {
    for _ in 0..(seconds / 0.015).round() as usize {
        let Rig { world, scene, .. } = r;
        scene.tick(world, r.player.feet, 0.015);
        crate::npc_makers::tick(world, scene, &r.physics, None, 0.015);
        for (id, state) in scene.states.iter().enumerate() {
            (r.physics).set_entity(id, state.origin, state.rotation, state.collides());
        }
        crate::posed_colliders::pose(world, scene, &mut r.physics);
        r.physics.refresh_entity_queries();
        let controller = &mut r.controller;
        (r.ai).tick(world, scene, controller, &r.physics, &[], r.player);
        let body = modkit_core::movement::Player::new(r.player.eye());
        crate::actors::tick_npcs(controller, scene, world, &mut r.physics, &body, false);
        r.heard.append(&mut scene.sounds);
        crate::awakening::physics_step(world, scene, &mut r.physics, 0.015);
        each(r);
    }
}

fn slab(low: Vec3, high: Vec3) -> modkit_core::Brush {
    let side = |normal: Vec3, distance| modkit_core::Plane { normal, distance };
    modkit_core::Brush {
        contents: 1,
        planes: vec![
            side(Vec3::X, high.x),
            side(-Vec3::X, -low.x),
            side(Vec3::Y, high.y),
            side(-Vec3::Y, -low.y),
            side(Vec3::Z, high.z),
            side(-Vec3::Z, -low.z),
        ],
    }
}

/// As d1_canals_06 has it: a ship with these keys on its way over a floor to the node by its pad,
/// where it is told `there`; two soldiers to let out and a point for one of them. Done, it flies on
/// to the end of its path, which removes it.
fn over_floor(ship: &[(&str, &str)], there: &str, more: Vec<Entity>) -> Rig {
    let common = [
        ("classname", CLASS),
        ("targetname", "ship"),
        ("origin", "0 0 700"),
        ("target", "way1"),
        ("LandTarget", "pad"),
        ("NPCTemplate", "one"),
        ("NPCTemplate2", "two"),
        ("Dustoff1", "point"),
        (
            "OnFinishedDropoff",
            "ship,FlyToSpecificTrackViaPath,way3,0,-1",
        ),
    ];
    let soldier = |name: &str| {
        entity(&[
            ("classname", "npc_combine_s"),
            ("targetname", name),
            ("spawnflags", "2048"),
            ("origin", "0 0 -4000"),
        ])
    };
    let spot = |name: &str, origin: &str| {
        entity(&[
            ("classname", "info_target"),
            ("targetname", name),
            ("origin", origin),
            ("angles", "0 90 0"),
        ])
    };
    let keys: Vec<_> = common.iter().chain(ship).copied().collect();
    let mut entities = vec![
        entity(&keys),
        spot("pad", "3000 0 0"),
        spot("point", "3000 900 0"),
        soldier("one"),
        soldier("two"),
        track("way1", "way2", "500 0 700", ""),
        track("way2", "way3", "2800 0 700", there),
        track("way3", "", "8000 0 700", "!activator,Kill,,0,-1"),
    ];
    entities.extend(more);
    let mut world = World {
        entities,
        ..Default::default()
    };
    parts::append_loads(&mut world);
    let floor = slab(Vec3::new(-9000., -9000., -64.), Vec3::new(9000., 9000., 0.));
    world.brushes.push(floor);
    let mut r = Rig::new(world);
    r.player.feet = Vec3::new(-6000., -6000., 0.);
    r.player.noclip = true;
    (r.scene).send_named("ship", "FlyToSpecificTrackViaPath", "way2", 0.1);
    r
}

fn ship(r: &Rig) -> &Dropship {
    &r.scene.parts.dropships.ships[&0]
}

/// How often one of the map's outputs of the ship ran by now.
fn fired(r: &Rig, relay: &str) -> bool {
    r.scene.states[r.named(relay)].killed
}

fn note(name: &str) -> Entity {
    entity(&[("classname", "info_target"), ("targetname", name)])
}

#[test]
fn it_brings_its_container_down_and_both_soldiers_out() {
    let keys = [("CrateType", "1"), ("OnFinishedDropoff", "done,Kill,,0,-1")];
    let mut r = over_floor(&keys, "ship,LandTakeCrate,2,0,-1", vec![note("done")]);
    let load = parts::load_of(&r.world.entities[0]).unwrap();
    let (one, two) = (r.named("one"), r.named("two"));
    fly(&mut r, 1.5, |_| {});
    assert_eq!(ship(&r).carried, Some(load));
    assert!(r.scene.states[load].visible);
    assert!(r.scene.states[one].killed, "a template");
    let mut apart = 0f32;
    let (mut out, mut left) = ([None, None], None);
    fly(&mut r, 40., |r| {
        if fired(r, "done") && left.is_none() {
            left = Some(ship(r).body().origin.z);
        }
        let (ship, own) = (&r.scene.states[0], &r.scene.states[load]);
        apart = apart.max(ship.origin.distance(own.origin));
        for (npc, out) in [one, two].into_iter().zip(&mut out) {
            let now = r.scene.time;
            match *out {
                None if !r.scene.states[npc].killed => {
                    *out = Some((now, r.scene.states[npc].origin));
                }
                // There is no model here to play his run: this is its end.
                Some((since, _)) if (1.493..1.508).contains(&(now - since)) => {
                    r.scene.states[npc].origin = Vec3::new(3250., 0., 0.);
                    r.scene.send_named("ship", "NPCFinishDustoff", "one", 0.);
                }
                _ => {}
            }
        }
    });
    assert!(apart < 1e-3, "{apart}");
    let (first, second) = (out[0].unwrap(), out[1].unwrap());
    assert!((second.0 - first.0 - 1.5).abs() < 0.1, "{out:?}");
    assert!(first.1.distance(Vec3::new(3000., 0., 60.)) < 90., "{out:?}");
    assert!(left.unwrap() > 180., "{left:?}");
    let warned = |s: &crate::sounds::SoundRequest| s.name == sounds::NAMES[3];
    assert!(r.heard.iter().any(warned));
}

#[test]
fn somebody_in_the_way_holds_a_soldier_back() {
    let mut r = over_floor(
        &[("CrateType", "1")],
        "ship,LandTakeCrate,1,0,-1",
        Vec::new(),
    );
    let one = r.named("one");
    r.player.feet = Vec3::new(3000., 0., 20.);
    fly(&mut r, 20., |_| {});
    assert_eq!(ship(&r).landing, Landing::Unloading);
    assert!(r.scene.states[one].killed);
    r.player.feet = Vec3::new(3000., 400., 0.);
    fly(&mut r, 1.2, |_| {});
    assert!(!r.scene.states[one].killed);
}

fn hit(target: usize, kind: u32, at: Vec3) -> Damage {
    Damage {
        target: DamageTarget::Entity(target),
        amount: 100.,
        kind,
        dissolve: false,
        direction: Vec3::Z,
        origin: at,
        attacker: Attacker::Player,
    }
}

/// The damage paths' part of a hit.
fn strike(r: &mut Rig, hits: Vec<Damage>) {
    let hits = r.scene.parts.dropships.passed_on(hits);
    for damage in hits {
        let DamageTarget::Entity(id) = damage.target else {
            continue;
        };
        let now = r.scene.time;
        r.scene.parts.dropships.struck(id, &damage, now);
    }
}

#[test]
fn four_rockets_at_the_ship_bring_its_container_down() {
    let keys = [
        ("CrateType", "1"),
        ("OnCrateShotDownBeforeDropoff", "lost,Kill,,0,-1"),
    ];
    let mut r = over_floor(&keys, "", vec![note("lost")]);
    let load = parts::load_of(&r.world.entities[0]).unwrap();
    fly(&mut r, 0.3, |_| {});
    for rocket in 0..4 {
        assert!(!r.scene.states[load].killed, "{rocket}");
        // Its blast meets the ship and the container.
        let at = Vec3::new(0., 0., 650. + rocket as f32);
        strike(
            &mut r,
            vec![hit(0, DMG_BLAST, at), hit(load, DMG_BLAST, at)],
        );
        fly(&mut r, 0.1, |_| {});
    }
    assert!(r.scene.states[load].killed && !r.scene.states[load].visible);
    assert!(!r.scene.states[0].killed && ship(&r).carried.is_none());
    fly(&mut r, 0.1, |_| {});
    assert!(fired(&r, "lost"));
    // Three single pieces, then four to six. Its model's own pieces need the model.
    let pieces = r.scene.prop_breaks.len();
    assert!((7..=9).contains(&pieces), "{pieces}");
}

#[test]
fn one_that_cannot_be_hurt_keeps_its_load_whole() {
    let keys = [("CrateType", "1"), ("Invulnerable", "1")];
    let mut r = over_floor(&keys, "", Vec::new());
    let load = parts::load_of(&r.world.entities[0]).unwrap();
    fly(&mut r, 0.3, |_| {});
    for i in 0..8 {
        let at = Vec3::Z * i as f32;
        strike(
            &mut r,
            vec![hit(0, DMG_BLAST, at), hit(load, DMG_AIRBOAT, at)],
        );
    }
    let health = r.scene.parts.dropships.containers[&load].health;
    assert_eq!(health, container::HEALTH);
}

#[test]
fn what_it_carries_goes_with_it_at_the_end_of_its_path() {
    let pass = "ship,FlyToSpecificTrackViaPath,way3,0,-1";
    let mut r = over_floor(&[("CrateType", "1")], pass, Vec::new());
    let load = parts::load_of(&r.world.entities[0]).unwrap();
    let mut silent = None;
    fly(&mut r, 25., |r| {
        silent = silent.or(ship(r).craft.silent.then_some(r.scene.time));
    });
    assert!(silent.is_some());
    assert!(r.scene.states[0].killed && r.scene.states[load].killed);
}

/// A whole map as the game loads it.
fn owned(name: &str) -> Rig {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let mut world = owned_map(name);
    parts::append_loads(&mut world);
    source_assets::models::append_models(&mut world, &vfs);
    source_assets::models::append_break_physics(&mut world, &vfs);
    let scene = Scene::new(&world);
    let controller = crate::actors::prepare_npcs(&mut world, &vfs, name, 0, &scene);
    let mut r = Rig::new(world);
    (r.controller, r.player.noclip) = (controller, true);
    r.scene.load_vehicles(&r.world, &vfs);
    r.ai = AiRuntime::new(&r.world, Some(&vfs));
    r.ai.enabled = true;
    r
}

/// d1_canals_06: it lands behind the lock with three Metrocops, waits until the player is through
/// the gate and flies off to where its path removes it.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_ship_brings_three_cops_behind_the_lock() {
    let mut r = owned("d1_canals_06");
    let id = r.named("dropship2");
    let load = parts::load_of(&r.world.entities[id]).unwrap();
    let cops = [1, 2, 3].map(|n| r.named(&format!("dropship2_cop{n}")));
    // Out of the trigger that ends its waiting.
    r.player.feet = Vec3::new(-1280., 10240., 900.);
    fly(&mut r, 0.3, |_| {});
    r.scene.send_named("dropship2", "Activate", "", 0.);
    (r.scene).send_named(
        "dropship2",
        "FlyToSpecificTrackViaPath",
        "dropship2_path2",
        0.1,
    );
    let (mut out, mut landed) = (Vec::new(), None);
    fly(&mut r, 75., |r| {
        let now = r.scene.time;
        let state = &r.scene.states[id];
        if !state.killed && (now * 0.5).fract() < 0.0075 {
            let ship = &r.scene.parts.dropships.ships[&id];
            let body = ship.body();
            println!(
                "{now:.1} {:?} {:.0} {:.0}",
                ship.landing, body.origin, body.angles
            );
        }
        let ship = &r.scene.parts.dropships.ships[&id];
        if ship.landing == Landing::Touchdown && landed.is_none() {
            landed = Some(now);
            (r.scene).send_named("dropship2", "StopWaitingForDropoff", "", 5.);
        }
        for cop in cops {
            if !r.scene.states[cop].killed && !out.contains(&cop) {
                println!("{now:.2} {cop} is out at {:.0}", r.scene.states[cop].origin);
                out.push(cop);
            }
        }
    });
    for (cop, n) in cops.into_iter().zip(1..) {
        let point = r.named(&format!("canals_target_dropshipdustpoint2_{n}"));
        let off = r.scene.states[cop].origin - r.scene.states[point].origin;
        assert!(off.truncate().length() < 24., "{n}: {off}");
    }
    assert_eq!(out, cops);
    assert!(landed.is_some());
    assert!(
        r.scene.states[id].killed && r.scene.states[load].killed,
        "gone"
    );
}

/// d1_canals_12: it carries an APC over the canal, lets go of it when that is shot, and is removed
/// at the end of its path.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_ship_brings_its_apc_and_drops_its_wreck() {
    let mut r = owned("d1_canals_12");
    r.player.feet = Vec3::new(7584., 4960., 494.);
    fly(&mut r, 0.3, |_| {});
    r.scene
        .send_named("logic_apc_dropship_8", "Trigger", "", 0.);
    let (id, car) = (r.named("dropship_8_apc_drop"), r.named("apc_26"));
    let mut fell = None;
    let mut shot = false;
    fly(&mut r, 14., |r| {
        let now = r.scene.time;
        let motion = r.physics.vehicle_motion(car);
        let Some((own, _)) = motion.filter(|_| !r.scene.states[id].killed) else {
            return;
        };
        let ship = &r.scene.parts.dropships.ships[&id];
        let down = ship.body().origin - own.origin;
        if now.fract() < 0.015 {
            println!("{now:.1} {:.0} its car {down:.1} below", ship.body().origin);
        }
        if ship.carried == Some(car) && !shot {
            assert!(down.length() < 60., "{now} {down}");
        }
        if now > 5. && !shot {
            shot = true;
            r.scene.send_named("apc_26", "Destroy", "", 0.);
        } else if shot && ship.carried.is_none() && fell.is_none() {
            fell = Some((now, own.velocity));
        }
    });
    println!("{fell:?}, then at {:?}", r.physics.entity_pose(car));
    let (_, velocity) = fell.expect("it lets go");
    assert!(velocity.length() > 100., "{velocity}");
    assert!(shot && r.scene.states[id].killed);
}
