use super::super::super::attack_helicopter::ROTORS;
use super::*;
use crate::npc::Controller;
use modkit_core::Entity;

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: pairs.iter().map(own).collect(),
    }
}

fn track(name: &str, target: &str, origin: &str, on_pass: &str) -> Entity {
    entity(&[
        ("classname", "path_track"),
        ("targetname", name),
        ("target", target),
        ("origin", origin),
        ("OnPass", on_pass),
    ])
}

struct Rig {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
    player: PlayerState,
    /// The sounds of the whole run.
    heard: Vec<SoundRequest>,
}

impl Rig {
    fn new(world: World) -> Self {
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

    fn run(&mut self, seconds: f64, mut each: impl FnMut(&Self)) {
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
        }
    }

    fn named(&self, name: &str) -> usize {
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
        silent = silent.or(h.silent.then_some(now));
        gone = gone.or(r.scene.states[id].killed.then_some(now));
    });
    let (silent, gone) = (silent.expect("silent"), gone.expect("gone"));
    assert!((gone - silent - 3.).abs() < 0.05, "{silent} {gone}");
    let destroyed = |s: &SoundRequest| s.name == ROTORS && s.patch == Some(PatchOp::Destroy);
    assert!(r.heard.iter().any(destroyed));
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_first_fly_by_leaves_its_maker_and_follows_its_track() {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_canals_01.bsp")).unwrap();
    let world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world("d1_canals_01")
        .unwrap();
    let mut r = Rig::new(world);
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
