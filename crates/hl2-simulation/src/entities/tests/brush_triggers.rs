//! Brush trigger behaviors: trigger_push, trigger_teleport, trigger_gravity, trigger_remove.
use super::*;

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
fn trigger_push_pushes_player_rotates_dir_respects_ladder_and_push_once() {
    let world = box_world(vec![entity(
        "trigger_push",
        "wind",
        &[
            ("model", "*1"),
            ("spawnflags", "257"), // clients (1) | affect ladder (0x100)
            ("speed", "250"),
            ("pushdir", "0 90 0"),
        ],
    )]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!((scene.trains.player_push_base - Vec3::new(0., 250., 0.)).length() < 1e-3);
    assert!(scene.trains.player_push_ladder);
    assert_eq!(scene.trains.player_push_impulse, Vec3::ZERO);

    // Rotating the brush by +90 deg Z rotates pushdir +Y to -X.
    scene.states[0].rotation = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!((scene.trains.player_push_base - Vec3::new(-250., 0., 0.)).length() < 1e-3);

    // Leaving clears per-tick push.
    scene.tick(&world, Vec3::new(200., 0., 0.), 0.015);
    assert_eq!(scene.trains.player_push_base, Vec3::ZERO);
    assert!(!scene.trains.player_push_ladder);

    // Default speed = 100 when omitted or 0, and SF_TRIG_PUSH_ONCE (0x80) impulses + removes self.
    let once_world = box_world(vec![
        entity(
            "trigger_push",
            "launcher",
            &[
                ("model", "*1"),
                ("spawnflags", "129"), // clients (1) | once (0x80)
                ("speed", "0"),
                ("pushdir", "-90 0 0"), // straight up (+Z)
            ],
        ),
        entity(
            "trigger_push",
            "prop_fan",
            &[
                ("model", "*1"),
                ("spawnflags", "8"), // physics objects
                ("speed", "150"),
                ("pushdir", "0 0 0"),
            ],
        ),
        entity("prop_physics", "crate", &[("origin", "0 0 0")]),
    ]);
    let mut once_scene = Scene::new(&once_world);
    once_scene.tick(&once_world, Vec3::ZERO, 0.015);
    assert!((once_scene.trains.player_push_impulse - Vec3::new(0., 0., 100.)).length() < 1e-3);
    assert!(once_scene.states[0].killed);
    assert_eq!(
        once_scene.trains.body_impulses,
        vec![crate::trains::BodyPush {
            id: 2,
            velocity: Vec3::new(150., 0., 0.),
            impulse: false,
        }]
    );
    // Removed push-once trigger no longer impulses on the following tick.
    once_scene.tick(&once_world, Vec3::ZERO, 0.015);
    assert_eq!(once_scene.trains.player_push_impulse, Vec3::ZERO);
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
fn trigger_gravity_and_trigger_remove_follow_sdk_rules() {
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

    // trigger_remove kills touching props and fires OnRemove while leaving the player untouched.
    let remove_world = box_world(vec![
        entity(
            "trigger_remove",
            "cleanup",
            &[
                ("model", "*1"),
                ("spawnflags", "65"), // clients (1) | everything (0x40)
                ("OnRemove", "relay,Trigger,,1000,-1"),
            ],
        ),
        entity("prop_physics", "debris", &[("origin", "0 0 0")]),
        entity("logic_relay", "relay", &[]),
    ]);
    let mut remove_scene = Scene::new(&remove_world);
    remove_scene.tick(&remove_world, Vec3::ZERO, 0.015);
    assert!(!remove_scene.player_dead);
    assert!(remove_scene.states[1].killed);
    assert!(remove_scene
        .queue
        .iter()
        .any(|p| p.target == "relay" && p.activator == 1));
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

#[test]
fn trigger_waterydeath_escalates_self_damage_bites_npcs_and_controls_leech_loops() {
    use crate::player_damage::DMG_GENERIC;
    use crate::sounds::PatchOp;

    let world = box_world(vec![
        entity(
            "trigger_waterydeath",
            "leeches",
            &[("model", "*1"), ("spawnflags", "15")],
        ),
        entity("npc_metropolice", "cop", &[("origin", "0 0 0")]),
        entity("prop_dynamic", "decor", &[("origin", "0 0 0")]),
    ]);
    let mut scene = Scene::new(&world);

    // Entry starts both leech loops without dealing an immediate bite.
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.player_damage.is_empty());
    for cue in crate::entities::WATERY_DEATH_SOUNDS {
        assert!(scene.sounds.iter().any(|s| {
            s.name == cue
                && s.patch
                    == Some(PatchOp::Play {
                        volume: 1.,
                        pitch: 100.,
                    })
        }));
    }

    // Bites fire every 0.3 s, escalating 2 -> 4 -> 6 -> 8 -> 10 -> 12 -> 14 -> 15 -> 15
    // using unscaled self-DMG_GENERIC, while living NPCs take 15 and non-damageable props none.
    let mut bites = Vec::new();
    let mut npc_bites = 0;
    for _ in 0..180 {
        scene.sounds.clear();
        scene.player_damage.clear();
        scene.entity_damage.clear();
        scene.tick(&world, Vec3::ZERO, 0.015);
        for d in &scene.player_damage {
            assert_eq!(d.kind, DMG_GENERIC);
            assert!(d.no_skill_scale);
            bites.push(d.amount);
        }
        assert!(scene.entity_damage.iter().all(|d| {
            d.target == crate::projectiles::DamageTarget::Entity(1) && d.amount == 15.
        }));
        npc_bites += scene.entity_damage.len();
    }
    assert_eq!(bites, vec![2., 4., 6., 8., 10., 12., 14., 15., 15.]);
    assert_eq!(npc_bites, 9);

    // Leaving fades out both looping sounds and resets pain on re-entry.
    scene.sounds.clear();
    scene.tick(&world, Vec3::new(200., 0., 0.), 0.015);
    for cue in crate::entities::WATERY_DEATH_SOUNDS {
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == cue && s.patch == Some(PatchOp::FadeOut { seconds: 0.5 })));
    }
    scene.sounds.clear();
    scene.player_damage.clear();
    for _ in 0..21 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert_eq!(
        scene
            .player_damage
            .iter()
            .map(|d| d.amount)
            .collect::<Vec<_>>(),
        vec![2.]
    );

    // Player death stops the loops cleanly.
    scene.sounds.clear();
    scene.player_dead = true;
    scene.tick(&world, Vec3::ZERO, 0.015);
    for cue in crate::entities::WATERY_DEATH_SOUNDS {
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == cue && s.patch == Some(PatchOp::FadeOut { seconds: 0.5 })));
    }
}
