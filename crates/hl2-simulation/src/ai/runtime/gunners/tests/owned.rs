//! The emplacement gun of d1_canals_01a: its cop walks to it, follows the massacre's bullseye with
//! its fire and shoots at the player; the player takes it. The other maps' guns hang right.

use super::super::*;
use crate::npc::Controller;
use crate::npc_weapons::NpcShot;
use crate::player_use::UseView;
use source_assets::vpk::Vfs;

struct Map {
    world: World,
    scene: Scene,
    physics: Physics,
    controller: Controller,
    ai: AiRuntime,
    player: PlayerState,
    attack: bool,
}

fn vfs() -> Vfs {
    let root = source_assets::install::discover().unwrap();
    Vfs::mount(&root).unwrap()
}

impl Map {
    fn load(map: &str) -> Self {
        let vfs = vfs();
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
                on_ground: true,
                ..PlayerState::default()
            },
            attack: false,
            world,
        }
    }

    /// The bullets of that time.
    fn run(&mut self, seconds: f64) -> Vec<NpcShot> {
        let mut body = modkit_core::movement::Player::new(self.player.eye());
        for _ in 0..(seconds / 0.015).round() as usize {
            let Self { world, scene, .. } = self;
            let physics = &mut self.physics;
            scene.tick(world, self.player.feet, 0.015);
            for (id, state) in scene.states.iter().enumerate() {
                physics.set_entity(id, state.origin, state.rotation, state.collides());
            }
            crate::posed_colliders::pose(world, scene, physics);
            physics.refresh_entity_queries();
            let operator = Operator {
                feet: self.player.feet,
                eye: self.player.eye(),
                direction: self.player.facing,
                dead: false,
                attack: self.attack,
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

    fn tank(&self, id: usize) -> &FuncTank {
        &self.scene.tanks.all[&id]
    }

    fn barrel(&self, id: usize) -> Vec3 {
        let barrel = self.tank(id).barrel(&self.world, &self.scene, id);
        barrel.w_axis.truncate()
    }

    /// Runs until `done`, at most that long.
    fn until(&mut self, seconds: u32, done: impl Fn(&Self) -> bool) -> bool {
        (0..seconds * 4).any(|_| {
            self.run(0.25);
            done(self)
        })
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_canals_cop_fires_the_emplacement_gun_at_the_massacre_and_at_the_player() {
    let mut m = Map::load("d1_canals_01a");
    let (gun, model) = (m.named("turret_2"), m.named("turret_2_model"));
    let cop = m.named("room3_cop");
    m.run(0.1);
    // The gun looks along -X; the model shows it, and its barrel ends in front of it.
    let tank = m.tank(gun);
    assert!(turn(tank.center_yaw, 180.).abs() < 1., "{tank:?}");
    assert_eq!(tank.parent(), Some(model));
    assert!((10. ..60.).contains(&tank.mount.barrel.x), "{tank:?}");
    assert!(!m.scene.states[gun].visible);
    // One second after the map's start it calls the cop, who walks to its place and takes it.
    assert!(m.until(8, |m| m.tank(gun).crew.manned));
    assert_eq!(m.tank(gun).crew.npc(), Some(cop));
    let place = m.scene.states[m.named("turret_2_standhere")].origin;
    let off = m.scene.states[cop].origin - place;
    assert!(off.truncate().abs().max_element() <= 16., "{off}");
    m.run(2.);
    assert_eq!(m.scene.states[cop].animation.to_lowercase(), "man_gun");
    assert_eq!(m.scene.states[model].default_animation, "idle");
    assert_eq!(m.ai.weapon_world_model(cop), None);
    // The massacre: a bullseye runs along the gallery, and the gun follows it with its fire.
    let bullseye = m.named("massacre_machinegun_bullseye");
    m.scene
        .send_named("massacre_initiate_relay", "Trigger", "", 0.);
    let mut aim = Vec::new();
    while m.scene.time < 20. {
        for shot in m.run(0.1) {
            let to = m.scene.states[bullseye].origin - shot.origin;
            aim.push(shot.directions[0].dot(to.normalize()));
        }
    }
    assert!((10..=30).contains(&aim.len()), "{aim:?}");
    let near = aim.iter().filter(|dot| **dot > 0.998).count();
    assert!(near * 10 >= aim.len() * 7, "{aim:?}");
    assert!(m.scene.states[bullseye].killed);
    // The cops hate the player from then on: he stands in the gun's way.
    let from = m.barrel(gun);
    let free = m.physics.impact_ray(from, -Vec3::X, 2000.);
    let free: f32 = free.map_or(2000., |hit| from.distance(hit.position));
    m.player.feet = from - Vec3::X * (free * 0.6).min(700.) - Vec3::Z * 64.;
    let shots = m.run(5.);
    assert!(shots.len() > 20, "{} shots", shots.len());
    let last = shots.last().unwrap();
    assert_eq!(last.attacker, cop);
    let to = (m.player.eye() - last.origin).normalize();
    assert!(last.directions[0].dot(to) > 0.99, "{last:?}");
    let flash = m.scene.tanks.out.flashes.last().unwrap();
    assert_eq!(*flash, (model, "COMBINE muzzle".to_owned()));
    // The map calls him off once the player is behind him.
    m.player.feet = Vec3::splat(-9000.);
    assert!(m.scene.tank_input(&m.world, gun, "forcenpcoff", ""));
    m.run(1.);
    assert!(!m.ai.actors[&cop].class.gunner().unwrap().mounted);
    assert_ne!(m.scene.states[cop].animation.to_lowercase(), "man_gun");
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_player_takes_the_canals_gun_with_use_and_hits_what_it_points_near() {
    let mut m = Map::load("d1_canals_01a");
    let gun = m.named("turret_2");
    let cop = m.named("room3_cop");
    // Whoever is on his way turns back when the player takes it first.
    m.run(1.3);
    assert_eq!(m.tank(gun).crew.npc(), Some(cop));
    let place = m.scene.states[m.named("turret_2_standhere")].origin;
    m.player.feet = Vec3::new(place.x + 4., place.y, 33.);
    let look = m.scene.states[gun].origin - m.player.eye();
    m.player.facing = look.normalize();
    m.run(0.03);
    let view = UseView::new(m.player.eye(), m.player.facing, m.player.feet, false);
    let found = m.scene.find_use(&m.world, &m.physics, &view);
    assert_eq!(found.map(|found| found.entity), Some(gun));
    m.scene.use_entity_at(&m.world, gun, m.player.feet);
    assert_eq!(m.scene.tanks.player_gun(), Some(gun));
    m.run(0.1);
    assert_eq!(m.ai.actors[&cop].class.gunner().unwrap().tank, None);
    // The map turns its damage down for him; a cop beside the barrel's line is hit in the middle.
    let target = m.named("room3_cop2");
    let ahead = m.barrel(gun) - Vec3::X * 300.;
    m.scene.states[target].origin = ahead - Vec3::Z * 40.;
    m.player.facing = (ahead - m.player.eye()).normalize();
    m.attack = true;
    let shots = m.run(1.);
    assert!((15..=18).contains(&shots.len()), "{} shots", shots.len());
    let last = shots.last().unwrap();
    assert_eq!((last.attacker, last.damage), (PLAYER, 10.));
    let middle = m.scene.states[target].origin + Vec3::Z * 36.;
    let to = (middle - last.origin).normalize();
    assert!(last.directions[0].dot(to) > 0.998, "{last:?} {middle}");
    // He walks off: the gun is free, and its damage what it was.
    m.player.feet += Vec3::X * 1000.;
    m.run(0.1);
    assert_eq!(m.scene.tanks.player_gun(), None);
    assert_eq!(m.tank(gun).damage, 20.);
}

/// Every emplacement gun of the campaign takes its model's attachments and points where the model
/// does; the prison's cameras turn after what they watch.
#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_guns_hang_on_their_models() {
    let vfs = vfs();
    let (mut guns, mut held) = (0, Vec::new());
    for map in [
        "d1_canals_01a",
        "d1_canals_07",
        "d2_coast_01",
        "d2_coast_11",
        "d2_coast_12",
        "d2_prison_01",
        "d2_prison_04",
        "d3_c17_06a",
    ] {
        let bytes = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
        let mut world = bsp.world(map).unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.tick(&world, Vec3::splat(-9000.), 0.015);
        func_tank::tick(&world, &mut scene, &physics, Operator::default());
        for (id, tank) in &scene.tanks.all {
            // A point_template holds some back.
            let Some(model) = tank.parent() else {
                assert!(scene.template_pending(*id), "{map} {id}");
                held.push(map);
                continue;
            };
            let ahead = scene.states[model].rotation * Vec3::X;
            let forward = scene.states[*id].rotation * Vec3::X;
            assert!(forward.dot(ahead) > 0.98, "{map} {id}: {forward} {ahead}");
            assert!(tank.mount.barrel.x > 10., "{map} {id}: {tank:?}");
            let place = tank.man_point(&world, &scene);
            let away = place.distance(scene.states[*id].origin);
            assert!((20. ..120.).contains(&away), "{map} {id}: {away}");
            guns += 1;
        }
    }
    assert_eq!((guns, held), (26, vec!["d1_canals_07"]));
}
