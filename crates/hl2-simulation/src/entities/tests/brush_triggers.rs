//! What the brush triggers do: trigger_push, trigger_teleport, trigger_gravity, trigger_remove,
//! trigger_weapon_strip and trigger_waterydeath, and the dust brushes.
use super::*;
use crate::entities::brush_triggers::{PlayerPush, WATERY_DEATH_SOUNDS};
use crate::object_orders::Order;
use crate::sounds::PatchOp;

const TICK: f32 = 0.015;
const FAR: Vec3 = Vec3::new(200., 0., 0.);

fn box_world(entities: Vec<Entity>) -> World {
    World {
        entities,
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            brushes: vec![modkit_core::Brush {
                planes: [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z]
                    .into_iter()
                    .map(|normal| modkit_core::Plane {
                        normal,
                        distance: 32.,
                    })
                    .collect(),
                contents: 1,
            }],
            mins: Vec3::splat(-32.),
            maxs: Vec3::splat(32.),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn trigger_teleport_handles_angles_preserve_flag_landmark_filter_and_props() {
    let world = box_world(vec![
        entity(
            "trigger_teleport",
            "tp",
            &[("model", "*1"), ("spawnflags", "1"), ("target", "dest")],
        ),
        entity(
            "info_teleport_destination",
            "dest",
            &[("origin", "100 200 300"), ("angles", "10 45 0")],
        ),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(
        scene.trains.teleport,
        Some(crate::trains::Teleport {
            feet: Vec3::new(100., 200., 300.),
            angles: Some(Vec3::new(10., 45., 0.)),
        })
    );

    // SF_TELEPORT_PRESERVE_ANGLES (0x20) keeps angles as None.
    let preserve_world = box_world(vec![
        entity(
            "trigger_teleport",
            "tp",
            &[("model", "*1"), ("spawnflags", "33"), ("target", "dest")],
        ),
        entity(
            "info_teleport_destination",
            "dest",
            &[("origin", "100 200 300"), ("angles", "10 45 0")],
        ),
    ]);
    let mut preserve_scene = Scene::new(&preserve_world);
    preserve_scene.tick(&preserve_world, Vec3::ZERO, 0.015);
    assert_eq!(
        preserve_scene.trains.teleport,
        Some(crate::trains::Teleport {
            feet: Vec3::new(100., 200., 300.),
            angles: None,
        })
    );

    // Landmark preserves relative offset and player angles.
    let landmark_world = box_world(vec![
        entity(
            "trigger_teleport",
            "tp",
            &[
                ("model", "*1"),
                ("spawnflags", "1"),
                ("target", "dest"),
                ("landmark", "lm"),
            ],
        ),
        entity(
            "info_teleport_destination",
            "dest",
            &[("origin", "100 200 300"), ("angles", "10 45 0")],
        ),
        entity("info_landmark", "lm", &[("origin", "10 0 0")]),
    ]);
    let mut lm_scene = Scene::new(&landmark_world);
    lm_scene.tick(&landmark_world, Vec3::new(12., 5., 0.), 0.015);
    assert_eq!(
        lm_scene.trains.teleport,
        Some(crate::trains::Teleport {
            feet: Vec3::new(102., 205., 300.),
            angles: None,
        })
    );

    // Filter rejects player and allows matching physics prop, updating both origin and body queue.
    let filtered_world = box_world(vec![
        entity(
            "trigger_teleport",
            "tp",
            &[
                ("model", "*1"),
                ("spawnflags", "9"), // clients (1) | physics objects (8)
                ("filtername", "only_box"),
                ("target", "dest"),
            ],
        ),
        entity(
            "filter_activator_name",
            "only_box",
            &[("filtername", "box")],
        ),
        entity("prop_physics", "box", &[("origin", "1 2 3")]),
        entity(
            "info_teleport_destination",
            "dest",
            &[("origin", "50 60 70"), ("angles", "0 90 0")],
        ),
    ]);
    let mut f_scene = Scene::new(&filtered_world);
    f_scene.tick(&filtered_world, Vec3::ZERO, 0.015);
    assert_eq!(f_scene.trains.teleport, None);
    assert_eq!(f_scene.states[2].origin, Vec3::new(50., 60., 70.));
    assert_eq!(
        f_scene.trains.object_orders,
        vec![(
            2,
            crate::object_orders::Order::Move {
                origin: Vec3::new(50., 60., 70.),
                rotation: Some(crate::physics::angles(Vec3::new(0., 90., 0.))),
            }
        )]
    );
}

#[test]
fn trigger_gravity_scales_the_player_and_zero_is_one() {
    let grav_world = box_world(vec![
        entity(
            "trigger_gravity",
            "low",
            &[("model", "*1"), ("spawnflags", "1"), ("gravity", "0.25")],
        ),
        entity(
            "trigger_gravity",
            "reset",
            &[("model", "*1"), ("spawnflags", "1"), ("gravity", "0")],
        ),
    ]);
    let mut grav_scene = Scene::new(&grav_world);
    grav_scene.states[1].enabled = false;
    grav_scene.tick(&grav_world, Vec3::ZERO, 0.015);
    assert_eq!(grav_scene.trains.player_gravity, Some(0.25));

    grav_scene.states[0].enabled = false;
    grav_scene.states[1].enabled = true;
    grav_scene.tick(&grav_world, Vec3::ZERO, 0.015);
    assert_eq!(grav_scene.trains.player_gravity, Some(1.0));
}

#[test]
fn frozen_dust_uses_brush_volume_and_view_depth() {
    let world = box_world(vec![entity(
        "func_dustmotes",
        "dust",
        &[
            ("model", "*1"),
            ("Frozen", "1"),
            ("SpawnRate", "5"),
            ("DistMax", "500"),
            ("SizeMin", "10"),
            ("SizeMax", "10"),
            ("Alpha", "200"),
            ("Color", "100 50 20"),
        ],
    )]);
    let mut scene = Scene::new(&world);
    for _ in 0..2 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let mut out = Vec::new();
    scene.dust.quads(
        -Vec3::X * 200.,
        -Vec3::Y,
        Vec3::Z,
        &mut out,
        &mut Vec::new(),
    );
    assert_eq!(out.len(), 5);
    for q in out {
        let center = (q.positions[0] + q.positions[2]) * 0.5;
        assert!(center.abs().max_element() <= 32.);
        assert_eq!(&q.color[..3], &[100, 50, 20]);
        assert!((100..140).contains(&q.color[3]));
    }
}

#[test]
fn dust_cloud_start_disabled_turn_on_and_drain() {
    let world = box_world(vec![entity(
        "func_dustcloud",
        "cloud",
        &[
            ("model", "*1"),
            ("StartDisabled", "1"),
            ("SpawnRate", "20"),
            ("LifetimeMin", "1"),
            ("LifetimeMax", "1"),
            ("DistMax", "500"),
            ("SizeMin", "10"),
            ("SizeMax", "10"),
            ("Color", "100 100 100"),
            ("Alpha", "240"),
        ],
    )]);
    let mut scene = Scene::new(&world);
    let count = |scene: &Scene| {
        let mut out = Vec::new();
        scene.dust.quads(
            -Vec3::X * 200.,
            -Vec3::Y,
            Vec3::Z,
            &mut out,
            &mut Vec::new(),
        );
        out.len()
    };
    let advance = |scene: &mut Scene, n| {
        for _ in 0..n {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
    };
    advance(&mut scene, 20);
    assert_eq!(count(&scene), 0);
    scene.send(0, "TurnOn", "");
    advance(&mut scene, 30);
    assert!(count(&scene) > 0);
    scene.send(0, "TurnOff", "");
    advance(&mut scene, 5);
    assert!(count(&scene) > 0);
    advance(&mut scene, 70);
    assert_eq!(count(&scene), 0);
}

#[test]
fn trigger_weapon_strip_strips_weapons_blocks_pickup_until_exit_and_honors_kill_weapons() {
    let world = box_world(vec![
        entity(
            "trigger_weapon_strip",
            "strip_keep",
            &[
                ("model", "*1"),
                ("spawnflags", "1"),
                ("KillWeapons", "No"),
                ("filtername", "only_player"),
                ("OnStartTouch", "relay,Trigger,,1000,-1"),
            ],
        ),
        entity(
            "filter_activator_name",
            "only_player",
            &[("filtername", "!player")],
        ),
        entity(
            "trigger_weapon_strip",
            "strip_kill",
            &[
                ("model", "*1"),
                ("spawnflags", "1"),
                ("StartDisabled", "1"),
                ("KillWeapons", "Yes"),
            ],
        ),
        entity("logic_relay", "relay", &[]),
    ]);
    let mut scene = Scene::new(&world);

    // Entering `strip_keep` requests weapon strip and holds prevent_weapon_pickup until exit.
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(std::mem::take(&mut scene.strip_weapons));
    assert!(scene.prevent_weapon_pickup());
    assert!(scene
        .queue
        .iter()
        .any(|p| p.target == "relay" && p.activator == crate::entities::PLAYER));

    // Staying inside does not keep re-stripping every tick.
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(!scene.strip_weapons);
    assert!(scene.prevent_weapon_pickup());

    // Disabling clears the touch and re-allows pickups (input delivers at end of tick 1,
    // trigger updates on tick 2).
    scene.send(0, "Disable", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(!scene.prevent_weapon_pickup());

    // Re-enabling re-triggers strip, and leaving clears prevent_weapon_pickup.
    scene.send(0, "Enable", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(std::mem::take(&mut scene.strip_weapons));
    assert!(scene.prevent_weapon_pickup());
    scene.tick(&world, Vec3::new(200., 0., 0.), 0.015);
    assert!(!scene.prevent_weapon_pickup());

    // remove_entity while touching clears prevent_weapon_pickup cleanly.
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(std::mem::take(&mut scene.strip_weapons));
    assert!(scene.prevent_weapon_pickup());
    scene.send(0, "Kill", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(!scene.prevent_weapon_pickup());

    // KillWeapons = "Yes" strips weapons without blocking pickups while inside.
    scene.send(2, "Enable", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.strip_weapons);
    assert!(!scene.prevent_weapon_pickup());
}

fn trigger(class: &str, keys: &[(&str, &str)]) -> Entity {
    let keys: Vec<_> = [("model", "*1")].iter().chain(keys).copied().collect();
    entity(class, "trigger", &keys)
}

#[test]
fn a_push_carries_the_player_along_its_direction_while_he_is_inside() {
    let keys = [
        ("spawnflags", "257"), // the player, also on a ladder
        ("speed", "250"),
        ("pushdir", "0 90 0"),
    ];
    let world = box_world(vec![trigger("trigger_push", &keys)]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    let push = scene.trains.player_push;
    assert!(push.base.distance(Vec3::Y * 250.) < 1e-3 && push.ladder);
    assert_eq!(push.impulse, Vec3::ZERO);
    // It turns with the trigger.
    scene.states[0].rotation = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.trains.player_push.base.distance(-Vec3::X * 250.) < 1e-3);
    scene.tick(&world, FAR, TICK);
    assert_eq!(scene.trains.player_push, PlayerPush::default());
}

#[test]
fn a_push_that_works_once_gives_its_speed_and_is_gone() {
    let keys = [
        ("spawnflags", "129"),
        ("speed", "0"), // means 100
        ("pushdir", "-90 0 0"),
    ];
    let world = box_world(vec![trigger("trigger_push", &keys)]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.trains.player_push.impulse.distance(Vec3::Z * 100.) < 1e-3);
    assert!(scene.states[0].killed);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert_eq!(scene.trains.player_push, PlayerPush::default());
}

#[test]
fn a_push_moves_objects_only_while_they_move() {
    let world = box_world(vec![
        trigger("trigger_push", &[("spawnflags", "8"), ("speed", "150")]),
        entity("prop_physics", "crate", &[("origin", "0 0 0")]),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, FAR, TICK);
    let push = Order::Push {
        velocity: Vec3::X * 150.,
        once: false,
    };
    assert_eq!(std::mem::take(&mut scene.trains.object_orders), [(1, push)]);
    scene.tick(&world, FAR, TICK);
    assert!(scene.trains.object_orders.is_empty(), "it lies still");
    scene.states[1].origin.x += 1.;
    scene.tick(&world, FAR, TICK);
    assert_eq!(scene.trains.object_orders, [(1, push)]);
}

#[test]
fn trigger_remove_takes_what_passes_its_filters() {
    let world = box_world(vec![
        trigger("trigger_remove", &[("spawnflags", "9")]),
        entity("prop_physics", "debris", &[("origin", "0 0 0")]),
        entity("npc_citizen", "man", &[("origin", "0 0 0")]),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.states[1].killed);
    assert!(!scene.states[2].killed, "no characters with these flags");
}

fn leeches(others: Vec<Entity>) -> World {
    let mut entities = vec![trigger("trigger_waterydeath", &[("spawnflags", "15")])];
    entities.extend(others);
    box_world(entities)
}

/// What the player at the origin is bitten for in so many ticks.
fn bites(world: &World, scene: &mut Scene, ticks: usize) -> Vec<f32> {
    let mut bites = Vec::new();
    for _ in 0..ticks {
        scene.tick(world, Vec3::ZERO, TICK);
        bites.extend(scene.player_damage.drain(..).map(|info| info.amount));
    }
    bites
}

#[test]
fn leeches_bite_harder_and_harder_until_he_is_out() {
    let world = leeches(vec![entity("prop_dynamic", "decor", &[])]);
    let mut scene = Scene::new(&world);
    let heard = |scene: &Scene, op: PatchOp| {
        let plays = |name| (scene.sounds.iter()).any(|s| s.name == name && s.patch == Some(op));
        WATERY_DEATH_SOUNDS.into_iter().all(plays)
    };
    let (volume, pitch, seconds) = (1., 100., 0.5);
    assert!(bites(&world, &mut scene, 1).is_empty(), "he is warned");
    assert!(heard(&scene, PatchOp::Play { volume, pitch }));
    let first = bites(&world, &mut scene, 200);
    assert_eq!(first, [2., 4., 6., 8., 10., 12., 14., 15., 15.]);
    assert!(scene.entity_damage.is_empty(), "furniture is not eaten");
    scene.tick(&world, FAR, TICK);
    assert!(heard(&scene, PatchOp::FadeOut { seconds }));
    assert_eq!(bites(&world, &mut scene, 25), [2.], "from the start again");
    // The skill does not scale it (`DamageInfo::self_generic`).
    scene.skill.level = 1;
    assert_eq!(bites(&world, &mut scene, 21), [4.]);
    scene.sounds.clear();
    scene.player_dead = true;
    assert!(bites(&world, &mut scene, 30).is_empty());
    assert!(heard(&scene, PatchOp::FadeOut { seconds }));
}

#[test]
fn somebody_else_in_the_water_makes_the_leeches_hungrier() {
    let world = leeches(vec![entity(
        "npc_metropolice",
        "cop",
        &[("origin", "0 0 0")],
    )]);
    let mut scene = Scene::new(&world);
    // m_flPainValue is one for all, and others get the most at once.
    assert_eq!(bites(&world, &mut scene, 65), [2., 15., 15.]);
    let cop = std::mem::take(&mut scene.entity_damage);
    let target = crate::projectiles::DamageTarget::Entity(1);
    assert!(cop.len() == 3 && cop.iter().all(|b| b.amount == 15. && b.target == target));
}
