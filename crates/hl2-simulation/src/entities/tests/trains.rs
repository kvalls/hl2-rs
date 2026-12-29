//! func_tracktrain on path_track, and point_teleport.
use super::*;

fn line_world() -> World {
    World {
        entities: vec![
            entity("path_track", "a", &[("origin", "0 0 0"), ("target", "b")]),
            entity(
                "path_track",
                "b",
                &[
                    ("origin", "1000 0 0"),
                    ("target", "c"),
                    ("OnPass", "marker,Kill,,0,-1"),
                ],
            ),
            entity("path_track", "c", &[("origin", "1000 1000 0")]),
            entity("info_target", "marker", &[]),
            entity(
                "func_tracktrain",
                "train",
                &[
                    ("origin", "500 500 0"),
                    ("target", "a"),
                    ("startspeed", "100"),
                    ("wheels", "50"),
                    ("spawnflags", "2"),
                    ("MoveSound", "Trainyard.train_move"),
                    ("StopSound", "Trainyard.train_stop"),
                ],
            ),
            entity(
                "point_teleport",
                "tp",
                &[
                    ("origin", "5 6 7"),
                    ("angles", "0 15 0"),
                    ("target", "!player"),
                ],
            ),
        ],
        ..Default::default()
    }
}

#[test]
fn a_train_starts_on_its_first_path_track_and_follows_the_path_at_its_speed() {
    let world = line_world();
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    // Find: the train goes to its first node and faces along the path.
    assert!(
        scene.states[4].origin.distance(Vec3::ZERO) < 0.01,
        "{}",
        scene.states[4].origin
    );
    assert!(scene.trains.pushes.is_empty());
    // SetSpeed is a fraction of startspeed: 100 units a second along +X.
    scene.send(4, "SetSpeed", "1");
    for _ in 0..100 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let x = scene.states[4].origin.x;
    assert!((140. ..=160.).contains(&x), "{x}");
    let push = scene.trains.pushes[0];
    assert_eq!((push.entity, push.time), (4, scene.time));
    assert!(!scene.states[3].killed, "b is not passed yet");
    // Reaching b passes it (OnPass) and the train turns toward c (+Y).
    for _ in 0..700 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert!(scene.states[3].killed, "OnPass of b fired");
    let forward = scene.states[4].rotation * Vec3::X;
    assert!(forward.y > 0.9, "{forward}");
    assert!(scene.states[4].origin.y > 10., "{}", scene.states[4].origin);
    // The end of the path stops it at the last node.
    for _ in 0..1000 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert!(
        scene.states[4].origin.distance(Vec3::new(1000., 1000., 0.)) < 1.,
        "{}",
        scene.states[4].origin
    );
    assert_eq!(scene.trains.trains[&4].speed, 0.);
    // SoundUpdate / SoundStop: the move loop at pitch 60 + 140 x 100 / 1000, then the stop
    // sound and the loop destroyed at the dead end.
    use crate::sounds::PatchOp;
    let patches: Vec<_> = scene.sounds.iter().filter_map(|s| s.patch).collect();
    assert_eq!(
        patches.first(),
        Some(&PatchOp::Play {
            volume: 1.,
            pitch: 74.
        })
    );
    assert!(patches.contains(&PatchOp::Destroy));
    assert!(scene.sounds.iter().all(|s| s.channel.is_none()));
    assert!(scene
        .sounds
        .iter()
        .any(|s| s.name == "Trainyard.train_stop"));
    // Stop and a rider: a point on the train moves and turns with it.
    let push = crate::trains::Push {
        entity: 4,
        time: 0.,
        from: (Vec3::ZERO, Quat::IDENTITY),
        to: (
            Vec3::new(10., 0., 0.),
            Quat::from_rotation_z(90f32.to_radians()),
        ),
    };
    let (point, yaw) = push.carry(Vec3::new(1., 0., 0.));
    assert!(point.distance(Vec3::new(10., 1., 0.)) < 1e-4, "{point}");
    assert!((yaw - 90.).abs() < 1e-3, "{yaw}");
}

#[test]
fn raw_train_patches_use_static_and_their_start_and_stop_use_item() {
    let mut world = line_world();
    let props = &mut world.entities[4].properties;
    props.retain(|(key, _)| !matches!(key.as_str(), "MoveSound" | "StopSound"));
    props.extend([
        ("MoveSound".into(), "train/moving.Wav".into()),
        ("StartSound".into(), "train/start.wav".into()),
        ("StopSound".into(), "train/end.MP3".into()),
    ]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(4, "SetSpeed", "1");
    for _ in 0..30 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    scene.send(4, "Stop", "");
    for _ in 0..10 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let heard: Vec<_> = scene
        .sounds
        .iter()
        .map(|s| (s.name.as_str(), s.channel))
        .collect();
    assert_eq!(
        heard,
        [
            ("train/start.wav", Some(3)),
            ("train/moving.Wav", Some(6)),
            ("train/moving.Wav", Some(6)),
            ("train/end.MP3", Some(3)),
        ]
    );
    assert_eq!(scene.sounds[2].patch, Some(crate::sounds::PatchOp::Destroy));
}

#[test]
fn a_train_skips_the_way_to_a_teleporting_node() {
    // 100 units to b, whose next node is a teleport 1000 units on.
    let mut world = line_world();
    let c = |key: &str, value: &str| (key.to_string(), value.to_string());
    let b = &mut world.entities[1].properties;
    b.retain(|(k, _)| k != "OnPass" && k != "origin");
    b.push(c("origin", "100 0 0"));
    world.entities[2].properties.extend([
        c("spawnflags", "16"),
        c("OnTeleport", "marker,Kill,,0,-1"),
        c("target", "d"),
    ]);
    let end = entity("path_track", "d", &[("origin", "1000 3000 0")]);
    world.entities.push(end);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(4, "SetSpeed", "1");
    let mut before = scene.states[4].origin;
    let mut leaps = Vec::new();
    for _ in 0..200 {
        scene.tick(&world, Vec3::ZERO, 0.015);
        let at = scene.states[4].origin;
        if at.distance(before) > 50. {
            leaps.push((before, at));
        }
        before = at;
    }
    let [(from, to)] = leaps[..] else {
        panic!("{leaps:?}");
    };
    assert!((85. ..101.).contains(&from.x), "{from}");
    assert!(to.distance(Vec3::new(1000., 1000., 0.)) < 10., "{to}");
    // It goes on toward d at its speed, facing along the path.
    assert!((1050. ..1250.).contains(&before.y), "{before}");
    assert!((scene.states[4].rotation * Vec3::X).y > 0.9);
    assert!(scene.states[3].killed, "OnTeleport of c fired");
}

#[test]
fn point_teleport_moves_the_player_to_its_origin_and_angles() {
    let world = line_world();
    let mut scene = Scene::new(&world);
    scene.send(5, "Teleport", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let teleport = scene.trains.teleport.expect("player teleport");
    assert_eq!(teleport.feet, Vec3::new(5., 6., 7.));
    assert_eq!(teleport.angles, Some(Vec3::new(0., 15., 0.)));
}

#[test]
fn env_message_shows_its_titles_message_once() {
    // d1_trainstation_01's text_chapter (spawnflags 1: SF_MESSAGE_ONCE).
    let world = World {
        entities: vec![entity(
            "env_message",
            "text_chapter",
            &[("message", "CHAPTER1_TITLE"), ("spawnflags", "1")],
        )],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.send(0, "ShowMessage", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.sounds.is_empty());
    assert_eq!(scene.intro.messages.len(), 1);
    assert_eq!(
        scene.intro.messages[0].0,
        crate::script_intro::HudText::Title("CHAPTER1_TITLE".into())
    );
    assert!(scene.states[0].killed);
}

#[test]
fn env_message_uses_body_for_raw_waves_and_fires_output_even_when_removed() {
    let wave = "buttons/button3.wav";
    for (radius, level, volume, gain, cue, channel) in [
        ("0", 50., "0", 1., wave, Some(4)),
        ("1", 66., "5", 0.5, wave, Some(4)),
        ("2", 75., "10", 1., wave, Some(4)),
        ("3", 0., "-1", 1., wave, Some(4)),
        ("0", 50., "0", 1., "Test.Button", None),
    ] {
        let world = World {
            entities: vec![
                entity(
                    "env_message",
                    "text",
                    &[
                        ("messagesound", cue),
                        ("messageattenuation", radius),
                        ("messagevolume", volume),
                        ("origin", "10 20 30"),
                        ("spawnflags", "1"),
                        ("OnShowMessage", "marker,Kill,,0,-1"),
                    ],
                ),
                entity("info_target", "marker", &[]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        scene.send(0, "ShowMessage", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert!(scene.states[0].killed && scene.states[1].killed);
        assert_eq!(scene.sounds.len(), 1);
        let sound = &scene.sounds[0];
        assert_eq!(sound.name, cue);
        assert_eq!(sound.origin, Some(Vec3::new(10., 20., 30.)));
        assert_eq!(sound.channel, channel);
        assert_eq!(sound.soundlevel, Some(level));
        assert_eq!(sound.volume, Some(gain));
    }
}

#[test]
fn env_hudhint_sends_its_message_and_hides_it_with_an_empty_one() {
    // d1_trainstation_01's hudhint_movement (timer_hudhintmovement fires ShowHudHint).
    let world = World {
        entities: vec![entity(
            "env_hudhint",
            "hudhint_movement",
            &[("message", "Valve_Hint_Movement")],
        )],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.send(0, "ShowHudHint", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let (message, at) = scene.intro.key_hint.clone().unwrap();
    assert_eq!(message, "Valve_Hint_Movement");
    scene.send(0, "HideHudHint", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let (message, hidden_at) = scene.intro.key_hint.clone().unwrap();
    assert!(message.is_empty() && hidden_at > at);
}

#[test]
fn game_text_replaces_the_message_on_its_channel() {
    // d1_trainstation_01's turret_hurt_1_text keys.
    let keys = [
        ("message", "turrets killed you"),
        ("x", "-1"),
        ("y", "-1"),
        ("effect", "0"),
        ("color", "100 100 100"),
        ("color2", "240 110 0"),
        ("fadein", "1.5"),
        ("fadeout", "0.5"),
        ("holdtime", "1.2"),
        ("fxtime", "0.25"),
        ("channel", "1"),
    ];
    let world = World {
        entities: vec![
            entity("game_text", "a", &keys),
            entity("game_text", "b", &keys),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.send(0, "Display", "");
    scene.send(1, "Display", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.intro.messages.len(), 1, "one per channel");
    let crate::script_intro::HudText::Text { message, channel } = &scene.intro.messages[0].0 else {
        panic!("game_text");
    };
    assert_eq!((*channel, message.text.as_str()), (1, "turrets killed you"));
    assert_eq!(
        (message.color, message.holdtime),
        ([100, 100, 100, 255], 1.2)
    );
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_intro_light_trains_carry_their_dynamic_lights() {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
    let world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world("d1_trainstation_01")
        .unwrap();
    let mut scene = Scene::new(&world);
    let named = |n: &str| crate::entities::named(&world, n).unwrap();
    let (light, train) = (
        named("light_tracktrain2"),
        named("dynamic_light_tracktrain2"),
    );
    let lit = |scene: &Scene| {
        scene
            .dynamic_lights
            .model_lights(|id| Some(scene.states[id].origin), 1.)
            .len()
    };
    for _ in 0..1000 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    // 15 s: scene2_flash_mode_2 turned the two train lights on and light_start off.
    assert_eq!(lit(&scene), 2);
    for _ in 1000..1800 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    // 27 s: StartForward and SetSpeed 0.2 at 22.4 s moved the train 91 units at 20 units a
    // second, from dynamic_light_path3 past path4 to path5; the light keeps its spawn offset.
    let (origin, carrier) = (scene.states[light].origin, scene.states[train].origin);
    assert!((origin - carrier - Vec3::new(-16., -6., -14.)).length() < 0.01);
    assert!((carrier - Vec3::new(-14538., -13880., -1200.)).length() < 4.);
}

#[test]
fn path_track_with_teleport_flag_teleports_train_immediately() {
    let world = World {
        entities: vec![
            entity("path_track", "p1", &[("origin", "0 0 0"), ("target", "p2")]),
            entity(
                "path_track",
                "p2",
                &[("origin", "100 0 0"), ("target", "p3")],
            ),
            entity(
                "path_track",
                "p3",
                &[
                    ("origin", "5000 0 0"),
                    ("target", "p4"),
                    ("spawnflags", "16"),
                    ("OnTeleport", "flag,Kill,,0,-1"),
                ],
            ),
            entity("path_track", "p4", &[("origin", "5000 1000 0")]),
            entity("info_target", "flag", &[]),
            entity(
                "func_tracktrain",
                "train",
                &[
                    ("origin", "0 0 0"),
                    ("target", "p1"),
                    ("startspeed", "500"),
                    ("wheels", "50"),
                    ("spawnflags", "2"),
                ],
            ),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(5, "SetSpeed", "1");
    // 100 units at 500 u/s takes ~0.2 s (14 ticks); well under 1 s it must cross p2 -> teleport to p3.
    for _ in 0..25 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert!(
        scene.states[4].killed,
        "OnTeleport should fire on p3 when train reaches p2"
    );
    assert!(
        scene.states[5].origin.x > 4950.,
        "train must teleport across 4900-u gap to p3 (x >= 4950), got {:?}",
        scene.states[5].origin
    );
    assert!(
        scene.states[5].origin.y > 0.,
        "train must turn and continue along p3->p4, got {:?}",
        scene.states[5].origin
    );
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_canals_01_freight_train_lighting_origins_enter_sunlight() {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_canals_01.bsp")).unwrap();
    let world = source_assets::bsp::Bsp::parse(&data)
        .unwrap()
        .world("d1_canals_01")
        .unwrap();
    let mut scene = Scene::new(&world);
    let named = |n: &str| crate::entities::named(&world, n).unwrap();
    let train1 = named("looping_traincar1");
    let train2 = named("train_dummy_02");
    scene.send(train1, "StartForward", "");
    scene.send(train2, "StartForward", "");
    // Tick for ~25 seconds (at 500 u/s, looping_traincar1 teleports from y=14912 to 7992
    // after ~0.74 s and reaches y < -2000 inside the sunlit canal in ~21 s).
    for _ in 0..1500 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let y1 = scene.states[train1].origin.y;
    let y2 = scene.states[train2].origin.y;
    assert!(
        y1 < -1500.,
        "looping_traincar1 expected in sunlit canal, y={y1}"
    );
    assert!(
        (y1 - y2).abs() < 8000.,
        "train_dummy_02 should advance with looping_traincar1: y1={y1}, y2={y2}"
    );
    let lighting = world.lighting.as_ref().unwrap();
    let mut any_sunlit = false;
    let mut details = Vec::new();
    for i in 1..=11 {
        let name = format!("dummy_target_b_{i:02}");
        if let Some(tid) = crate::entities::named(&world, &name) {
            let p = scene.states[tid].origin;
            let state = lighting.state_at(p);
            let max_amb = state
                .ambient
                .iter()
                .map(|c| c.max_element())
                .fold(0f32, f32::max);
            let max_dir = state
                .lights
                .iter()
                .map(|l| l.color().max_element())
                .fold(0f32, f32::max);
            if max_amb > 0.01 || max_dir > 0.01 {
                any_sunlit = true;
            }
            details.push((name, p, lighting.leaf_at(p), max_amb, max_dir));
        }
    }
    assert!(
        any_sunlit,
        "expected sunlit dummy_target_b_* at y1={y1}, y2={y2}; states: {details:?}"
    );
}

/// A moved and turned door opens along its turned travel from the new place, one moved
/// while open closes to the matching spot, a parented brush follows from its new offset,
/// and an entity that drives its own pose is refused.
#[test]
fn a_placed_brush_entity_travels_and_follows_from_its_new_pose() {
    let world = World {
        entities: vec![
            entity("func_door", "", &[("movedir", "0 0 0"), ("speed", "100")]),
            entity(
                "func_brush",
                "",
                &[("origin", "0 0 50"), ("parentname", "lift")],
            ),
            entity("info_target", "lift", &[]),
            entity("func_rotating", "", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.setup_parent_for(&world, 1);
    let near = |a: Vec3, b: Vec3| assert!((a - b).length() < 0.01, "{a} {b}");
    let quarter = Quat::from_rotation_z(90_f32.to_radians());

    scene.states[0].translation = Vec3::X * 40.;
    let at = Vec3::new(10., 20., 30.);
    scene
        .place_entity(&world, 0, Some(at), Some(quarter))
        .unwrap();
    near(scene.states[0].origin, at);
    let s = &mut scene.states[0];
    (s.target, s.rate) = (1., 100.);
    scene.advance_mover(&world, 0, 0.015);
    near(scene.states[0].origin, at + Vec3::Y * 40.);
    // Moved while open: the closed pose is its travel behind.
    scene
        .place_entity(&world, 0, Some(Vec3::ZERO), None)
        .unwrap();
    scene.states[0].target = 0.;
    scene.advance_mover(&world, 0, 0.015);
    near(scene.states[0].origin, Vec3::Y * -40.);

    scene
        .place_entity(&world, 1, Some(Vec3::X * 5.), None)
        .unwrap();
    scene.states[2].origin += Vec3::Z * 7.;
    scene.follow_parents(&world);
    near(scene.states[1].origin, Vec3::new(5., 0., 7.));

    let refused = scene.place_entity(&world, 3, Some(Vec3::ZERO), None);
    assert!(refused.unwrap_err().contains("func_rotating"));
}

/// Playback reads no files: what a train may play is loaded with the map.
#[test]
fn the_sounds_of_trains_are_loaded_with_the_map() {
    let world = line_world();
    let wanted = Scene::new(&world).required_sound_requests(&world);
    let names: Vec<_> = wanted.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Trainyard.train_move", "Trainyard.train_stop"]);
}
