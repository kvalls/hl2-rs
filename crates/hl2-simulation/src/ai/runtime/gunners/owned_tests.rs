//! The emplacement gun of d1_canals_01a: its cop walks to it, takes it and fires at the player.

use super::*;
use crate::npc::Controller;
use source_assets::vpk::Vfs;

struct Field {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
    player: PlayerState,
}

impl Field {
    fn load(map: &str) -> Self {
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&root).unwrap();
        let bytes = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
        let mut world = bsp.world(map).unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        let scene = Scene::new(&world);
        let controller = crate::actors::prepare_npcs(&mut world, &vfs, map, 0, &scene);
        let mut ai = AiRuntime::new(&world, Some(&vfs));
        ai.enabled = true;
        let mut physics = Physics::new(&world);
        physics.tick(0.015);
        Self {
            scene,
            physics,
            controller,
            ai,
            player: PlayerState {
                feet: Vec3::splat(-9000.),
                facing: Vec3::X,
                ..PlayerState::default()
            },
            world,
        }
    }

    fn run(&mut self, seconds: f64) -> Vec<crate::npc_weapons::NpcShot> {
        let mut body = modkit_core::movement::Player::new(self.player.eye());
        for _ in 0..(seconds / 0.015).round() as usize {
            let Self { world, scene, .. } = self;
            let physics = &mut self.physics;
            scene.tick(world, self.player.feet, 0.015);
            for (id, state) in scene.states.iter().enumerate() {
                physics.set_entity(id, state.origin, state.rotation, state.collides());
            }
            physics.refresh_entity_queries();
            let operator = Operator {
                feet: self.player.feet,
                eye: self.player.eye(),
                ..Operator::default()
            };
            func_tank::tick(world, scene, physics, operator);
            let controller = &mut self.controller;
            self.ai
                .tick(world, scene, controller, physics, &[], self.player);
            body.feet = self.player.feet;
            crate::actors::tick_npcs(controller, scene, world, physics, &body, false);
            physics.tick(0.015);
        }
        std::mem::take(&mut self.scene.tanks.out.shots)
    }

    fn named(&self, name: &str) -> usize {
        named(&self.world, name).unwrap()
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_room3_cop_mans_the_emplacement_gun_and_fires_at_the_player() {
    let mut f = Field::load("d1_canals_01a");
    let (gun, model, cop) = (
        f.named("turret_2"),
        f.named("turret_2_model"),
        f.named("room3_cop"),
    );
    f.run(0.1);
    // The gun looks along -X and its barrel ends well in front of it.
    let tank = &f.scene.tanks.all[&gun];
    assert!((turn(tank.center_yaw, 180.)).abs() < 1., "{tank:?}");
    assert_eq!(tank.parent(), Some(model));
    assert!((10. ..60.).contains(&tank.mount.barrel.x), "{tank:?}");
    assert!(!f.scene.states[gun].visible);
    // One second after the map's start it calls the cop.
    let mut taken = None;
    for second in 0..20 {
        f.run(1.);
        let crew = &f.scene.tanks.all[&gun].crew;
        println!(
            "{second}: {:?} manned {} cop {} {:?}",
            crew.gunner,
            crew.manned,
            f.scene.states[cop].origin,
            f.ai.actors[&cop].npc.schedule
        );
        if crew.manned {
            taken = Some(second);
            break;
        }
    }
    assert!(taken.is_some(), "nobody took the gun");
    let place = f.scene.states[f.named("turret_2_standhere")].origin;
    let off = f.scene.states[cop].origin - place;
    assert!(off.truncate().abs().max_element() <= 16., "{off}");
    f.run(2.);
    assert_eq!(f.scene.states[cop].animation.to_lowercase(), "man_gun");
    assert_eq!(f.scene.states[model].default_animation, "idle");
    // The massacre: a bullseye runs along the gallery, and the gun follows it with its fire.
    let bullseye = f.named("massacre_machinegun_bullseye");
    f.scene
        .send_named("massacre_initiate_relay", "Trigger", "", 0.);
    let mut near = Vec::new();
    for step in 0..60 {
        for shot in f.run(0.1) {
            let to = f.scene.states[bullseye].origin - shot.origin;
            near.push(shot.directions[0].dot(to.normalize()));
        }
        if step % 5 == 0 {
            let npc = &f.ai.actors[&cop].npc;
            println!(
                "{step}: bullseye {:?} killed {} enemy {:?} {:?} {:?} gun {:?} shots {}",
                f.scene.states[bullseye].origin,
                f.scene.states[bullseye].killed,
                npc.enemy,
                npc.schedule,
                npc.conditions.names(),
                f.scene.states[gun].rotation * Vec3::X,
                near.len()
            );
        }
    }
    println!("{near:?}");
    assert!(near.len() > 8, "{} shots", near.len());
    // In front of the gun, where it sees his eyes: it fires at him.
    let from = f.scene.tanks.all[&gun]
        .barrel(&f.world, &f.scene, gun)
        .w_axis
        .truncate();
    let ahead = Vec3::new(-1., 0., 0.);
    let free = f.physics.impact_ray(from, ahead, 2000.);
    let free: f32 = free.map_or(2000., |hit| from.distance(hit.position));
    println!("free ahead of the barrel: {free}");
    f.player.feet = from + ahead * (free * 0.6).min(700.) - Vec3::Z * 64.;
    f.player.on_ground = true;
    let shots = f.run(5.);
    assert!(shots.len() > 10, "{} shots", shots.len());
    let last = shots.last().unwrap();
    assert_eq!(last.attacker, cop);
    let to = (f.player.eye() - last.origin).normalize();
    assert!(last.directions[0].dot(to) > 0.99, "{last:?}");
    assert!(!f.scene.tanks.out.flashes.is_empty());
}
