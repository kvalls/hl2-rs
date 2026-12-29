//! An APC's gunner on a flat street, and the owned one that shoots up d1_canals_01a's gun room.

use super::*;
use crate::gameplay::Inventory;
use crate::npc::Controller;
use crate::player_damage::DMG_BLAST;
use crate::projectiles::{Attacker, Damage, DamageTarget, Projectiles};
use crate::vehicles::driven::tests::owned::Map;
use crate::vehicles::driven::tests::{Street, CAR, DRIVER};
use glam::Quat;
use modkit_core::animation::{Attachment, Bone, Pose, PoseParameter, Rig};
use modkit_core::movement::TICK;

/// Its attachments look ahead and its gun turns by a half circle.
fn rig() -> Rig {
    let ahead = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let place = |name: &str, at: Vec3| Attachment {
        name: name.into(),
        bone: 0,
        local: Mat4::from_rotation_translation(ahead, at),
    };
    let turns = |name: &str, start: f32, end: f32| PoseParameter {
        name: name.into(),
        start,
        end,
        looping: 0.,
    };
    Rig {
        bones: vec![Bone {
            name: "root".into(),
            parent: None,
            bind: Pose {
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
            },
            inverse_bind: Mat4::IDENTITY,
        }],
        attachments: vec![
            place("cannon_muzzle", Vec3::new(0., -10., 60.)),
            place("muzzle", Vec3::new(0., 30., 50.)),
            place("gun_base", Vec3::new(0., 0., 50.)),
            place("gun_def", Vec3::new(0., 0., 50.)),
        ],
        pose_parameters: vec![turns(apc::YAW, -180., 180.), turns(apc::PITCH, -40., 20.)],
        ..Rig::default()
    }
}

/// What runs around an APC.
struct Battle {
    controller: Controller,
    ai: AiRuntime,
    projectiles: Projectiles,
    inventory: Inventory,
    player: PlayerState,
}

impl Battle {
    fn new(world: &World, feet: Vec3) -> Self {
        let mut ai = AiRuntime::new(world, None);
        ai.enabled = true;
        Self {
            controller: Controller::new(None, Default::default()),
            ai,
            projectiles: Projectiles::default(),
            inventory: Inventory::default(),
            player: PlayerState {
                feet,
                ..PlayerState::default()
            },
        }
    }

    fn step(&mut self, world: &World, scene: &mut Scene, physics: &mut Physics) {
        let (controller, player) = (&mut self.controller, self.player);
        (self.ai).tick(world, scene, controller, physics, &[], player);
        let flying = &mut self.projectiles;
        let damage = flying.tick(world, scene, physics, player.feet, false, TICK);
        (self.inventory).apply_projectile_damage(damage, world, scene, physics);
    }

    fn rounds(&self) -> usize {
        self.ai.shots.len()
    }

    fn rockets(&self) -> usize {
        let homing = |p: &&crate::projectiles::Projectile| p.guidance.is_some();
        self.projectiles.active.iter().filter(homing).count()
    }
}

/// The street with a gunner in its car, and the player `distance` ahead.
fn street(distance: f32) -> (Street, Battle) {
    let mut street = Street::new();
    let key = street.world.model_instances[0].asset_key();
    street.world.rigs.insert(key, rig());
    let driver = &mut street.world.entities[DRIVER].properties;
    let class = driver.iter_mut().find(|(key, _)| key == "classname");
    class.unwrap().1 = apc::DRIVER_CLASS.into();
    let battle = Battle::new(&street.world, Vec3::Y * distance);
    (street, battle)
}

fn fight((street, battle): &mut (Street, Battle), seconds: f32) {
    for _ in 0..(seconds / TICK) as usize {
        street.run(TICK * 1.01);
        battle.step(&street.world, &mut street.scene, &mut street.physics);
    }
}

fn blast_on(id: usize, amount: f32) -> Damage {
    Damage {
        target: DamageTarget::Entity(id),
        amount,
        kind: DMG_BLAST,
        dissolve: false,
        direction: Vec3::X,
        origin: Vec3::new(-100., 0., 40.),
        attacker: Attacker::Player,
    }
}

#[test]
fn it_shoots_bursts_at_who_is_near() {
    let mut near = street(800.);
    fight(&mut near, 4.);
    let (street, battle) = &near;
    // Ten in a burst, two seconds of rest, and the second one has begun.
    assert!((11..=20).contains(&battle.rounds()), "{}", battle.rounds());
    let shot = &battle.ai.shots[0];
    assert_eq!((shot.attacker, shot.ammo_type.as_str()), (CAR, "AR2"));
    assert!(shot.directions[0].dot(Vec3::Y) > 0.98, "{shot:?}");
    assert_eq!(battle.rockets(), 0);
    assert!(street.scene.vehicles.cars.is_awake(DRIVER));
    let heard = |name: &str| street.scene.sounds.iter().any(|s| s.name == name);
    assert!(heard(apc::FIRE_GUN) && !heard(apc::FIRE_ROCKET));
}

#[test]
fn its_rockets_find_who_is_far() {
    let mut far = street(3000.);
    fight(&mut far, 9.);
    let (street, battle) = &far;
    assert_eq!(battle.rounds(), 0);
    let hurt = &street.scene.player_damage;
    assert!(!hurt.is_empty(), "{} fly", battle.rockets());
    assert!(hurt
        .iter()
        .all(|d| d.amount <= 15. && d.kind & DMG_BLAST != 0));
}

#[test]
fn blasts_break_it_and_the_last_one_leaves_a_wreck() {
    let mut spared = street(9000.);
    fight(&mut spared, 0.5);
    let bodies = |s: &Scene, key: &str| s.prop_breaks.iter().filter(|b| b.model_key == key).count();
    for (lost, quarters) in [(200., 1), (200., 2), (200., 3)] {
        let (street, battle) = &mut spared;
        let (world, scene) = (&street.world, &mut street.scene);
        let hits = vec![blast_on(CAR, lost)];
        (battle.inventory).apply_projectile_damage(hits, world, scene, &mut street.physics);
        fight(&mut spared, 0.3);
        let (street, _) = &spared;
        let puffs = spared.1.projectiles.effects.iter();
        assert!(puffs.filter(|e| e.kind == EffectKind::CarSmoke).count() >= quarters);
        let thrown: usize = (apc::CHUNKS.iter())
            .map(|key| bodies(&street.scene, key))
            .sum();
        assert_eq!(thrown, quarters);
    }
    let (street, battle) = &mut spared;
    let (world, scene) = (&street.world, &mut street.scene);
    let hits = vec![blast_on(CAR, 200.)];
    (battle.inventory).apply_projectile_damage(hits, world, scene, &mut street.physics);
    fight(&mut spared, 0.5);
    assert!(spared.0.scene.fires.burning(CAR));
    // Its last rockets leave before it falls apart.
    fight(&mut spared, 9.);
    let (street, _) = &spared;
    let key = street.world.model_instances[0].asset_key();
    assert_eq!(bodies(&street.scene, &key), 1);
    assert!(street.scene.states[CAR].killed && street.scene.states[DRIVER].killed);
}

#[test]
#[ignore = "requires an installed owned HL2 copy; the first APC of d1_canals_01a fires"]
fn owned_apc_shoots_up_the_gun_room_of_the_canals() {
    let mut map = Map::new("d1_canals_01a");
    let mut battle = Battle::new(&map.world, Vec3::new(864., 5000., -59.));
    let (car, bullseye) = (map.named("apc_1"), map.named("apc_1_turret_bullseye_1"));
    map.scene.send_named("apc_1_template", "ForceSpawn", "", 0.);
    map.scene
        .send_named("apc_driver_1", "StartForward", "", 1.2);
    let mut fell = None;
    let mut rockets = std::collections::BTreeSet::new();
    for tick in 0..(45. / TICK) as usize {
        map.step();
        battle.step(&map.world, &mut map.scene, &mut map.physics);
        let flying = battle.projectiles.active.iter();
        rockets.extend(flying.filter(|p| p.guidance.is_some()).map(|p| p.id));
        if tick % 200 == 0 {
            let at = map.physics.entity_pose(car).unwrap().0;
            let state = &map.scene.states[bullseye];
            println!(
                "{:.1} s: at {at:.0}, {} rounds, {} rockets, bullseye {:?}",
                map.scene.time,
                battle.rounds(),
                rockets.len(),
                (state.visible, state.killed)
            );
        }
        if map.scene.states[bullseye].killed {
            fell = Some(map.scene.time);
            break;
        }
    }
    println!(
        "the bullseye fell at {fell:?} after {} rockets",
        rockets.len()
    );
    assert!(fell.is_some() && (3..=6).contains(&rockets.len()));
    // Its OnDeath: the emplacement gun and its shield go, and the APC hates the player.
    for _ in 0..40 {
        map.step();
        battle.step(&map.world, &mut map.scene, &mut map.physics);
    }
    let gone = |name: &str| map.scene.states[map.named(name)].killed;
    assert!(gone("turret_2") && gone("machinegun_barrier_brush"));
    let pair = (map.named("apc_driver_1"), PLAYER);
    let hates = battle.ai.relationship_overrides.get(&pair);
    assert_eq!(hates, Some(&crate::ai::relationships::Disposition::HT));
}

/// The second car of the street outside takes its whole way, as retail's does in 17.4 s: with the
/// wheels' weight at the middle of its body it tipped over in the last bend.
#[test]
#[ignore = "requires an installed owned HL2 copy; the second APC of d1_trainstation_04"]
fn owned_apc_stays_on_its_wheels_through_the_last_bend() {
    let mut map = Map::new("d1_trainstation_04");
    let (car, end) = (map.named("apc2"), map.named("apc2_path_10"));
    let end = map.world.entities[end].origin();
    let start = "apc2_relay_start_apc2_moving";
    map.scene.send_named(start, "Trigger", "", 1.);
    let (mut upright, mut nearest) = (1.0f32, (f32::INFINITY, 0.));
    for tick in 0..(24. / TICK) as usize {
        map.step();
        let (at, rotation) = map.physics.entity_pose(car).unwrap();
        upright = upright.min((rotation * Vec3::Z).z);
        let distance = at.truncate().distance(end.truncate());
        if distance < nearest.0 {
            nearest = (distance, map.scene.time);
        }
        if tick % 66 == 0 {
            println!("{:.1} s: at {at:.0}, upright {upright:.2}", map.scene.time);
        }
    }
    println!("nearest to the end {nearest:?}");
    assert!(upright > 0.8 && nearest.0 < 200., "{upright} {nearest:?}");
}
