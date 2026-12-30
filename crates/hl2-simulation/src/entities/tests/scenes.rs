//! Scene playback: speech, actors, sections and sequences.
use super::*;

pub(super) fn choreography(events: &[(EventType, f32, &str)]) -> Arc<ChoreoScene> {
    let mut data = b"bvcd\x04".to_vec();
    data.extend(0u32.to_le_bytes());
    data.push(events.len() as u8);
    let mut strings = vec!["event".into(), "".into()];
    for (kind, start, parameter) in events {
        data.push(*kind as u8);
        data.extend(0i16.to_le_bytes());
        data.extend(start.to_le_bytes());
        data.extend((-1f32).to_le_bytes());
        data.extend((strings.len() as i16).to_le_bytes());
        strings.push((*parameter).into());
        data.extend(1i16.to_le_bytes());
        data.extend(1i16.to_le_bytes());
        data.extend([0, 8]);
        data.extend(0f32.to_le_bytes());
        data.extend([0, 0, 0, 0]);
        if *kind == EventType::Gesture {
            data.extend((-1f32).to_le_bytes());
        }
        data.extend([0, 0]);
        if *kind == EventType::Loop {
            data.push(255);
        }
        if *kind == EventType::Speak {
            data.push(0);
            data.extend(1i16.to_le_bytes());
            data.push(0);
        }
    }
    data.extend([0, 0, 0]);
    Arc::new(ChoreoScene::parse(&data, &strings).unwrap())
}
/// CChoreoEvent::LOOP (d1_trainstation_01's cit_pacing.vcd): the scene jumps back to the
/// loop's time and plays its events again, forever with a count of -1, else that many times.
#[test]
fn a_loop_event_replays_the_scene_from_its_time() {
    for (count, fired) in [(-1i8, 4.), (2, 3.)] {
        let world = World {
            entities: vec![
                entity(
                    "logic_choreographed_scene",
                    "scene",
                    &[("OnTrigger1", "count,Add,1,0,-1")],
                ),
                entity("math_counter", "count", &[]),
            ],
            ..Default::default()
        };
        let mut data = Arc::unwrap_or_clone(choreography(&[
            (EventType::FireTrigger, 0.2, "1"),
            (EventType::Loop, 0.5, "0.1"),
        ]));
        data.events[1].loop_count = Some(count);
        let mut scene = Scene::new(&world);
        scene.install_choreography(0, Arc::new(data));
        scene.send(0, "Start", "");
        for _ in 0..120 {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        assert_eq!(scene.states[1].value, fired, "loop count {count}");
        assert!(!scene
            .diagnostics
            .unsupported
            .contains_key("logic_choreographed_scene.control:Loop"));
    }
}
#[test]
fn scene_speech_captions_reach_the_player_through_a_microphone_speaker() {
    // ep1_background02: Kleiner speaks 6000 units away; a microphone beside him replays
    // the line at a speaker next to the player.
    let run = |microphone_disabled: &str| {
        let world = World {
            entities: vec![
                entity("logic_choreographed_scene", "scene", &[]),
                entity("npc_kleiner", "kleiner", &[("origin", "6000 0 0")]),
                entity(
                    "env_microphone",
                    "mic",
                    &[
                        ("origin", "6000 40 0"),
                        ("MaxRange", "100"),
                        ("ListenFilter", "kleiner_only"),
                        ("speaker_dsp_preset", "56"),
                        ("spawnflags", "80"),
                        ("SpeakerName", "speaker"),
                        ("StartDisabled", microphone_disabled),
                    ],
                ),
                entity(
                    "filter_activator_class",
                    "kleiner_only",
                    &[("filterclass", "npc_kleiner")],
                ),
                entity("info_target", "speaker", &[("origin", "20 0 0")]),
            ],
            ..Default::default()
        };
        let mut data =
            Arc::unwrap_or_clone(choreography(&[(EventType::Speak, 0., "EP_01.KL_Line")]));
        data.actors.push(source_assets::scenes::Actor {
            name: "kleiner".into(),
            channels: Vec::new(),
        });
        data.events[0].actor = Some(0);
        data.events[0].end = Some(3.5);
        let mut scene = Scene::new(&world);
        scene.install_choreography(0, Arc::new(data));
        scene.send(0, "Start", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        scene.tick(&world, Vec3::ZERO, 0.1);
        // The line sounds at Kleiner, and through the microphone beside him at its speaker.
        let origin = scene.sounds[0].origin.expect("a place");
        assert_eq!(origin, Vec3::new(6000., 0., 64.));
        let at = |actor, origin, level| scene.speakers(&world, Some(actor), origin, level);
        assert!(at(1, origin, 0.).is_empty(), "not a sound without distance");
        assert!(at(1, origin + Vec3::X * 101., 75.).is_empty());
        assert!(at(0, origin, 75.).is_empty(), "its filter wants Kleiner");
        let routes = at(1, origin, 75.);
        assert_eq!(routes.len(), usize::from(microphone_disabled == "0"));
        for route in &routes {
            assert!(route.swallow);
            assert_eq!(route.preset, 56);
            assert_eq!(route.origin, Vec3::X * 20.);
        }
        drop(routes);
        scene
    };
    let scene = run("0");
    assert_eq!(scene.sounds, vec!["EP_01.KL_Line"]);
    assert!(
        !scene.sounds[0].caption,
        "the scene captions the line itself"
    );
    assert_eq!(scene.captions.len(), 1);
    let caption = &scene.captions[0];
    assert_eq!(caption.token, "ep_01.kl_line");
    assert_eq!(caption.duration, 3.5);
    assert!(!caption.from_player);
    assert_eq!(caption.actor.as_ref().and_then(|a| a.entity), Some(1));
    let scene = run("1");
    assert_eq!(scene.sounds.len(), 1);
    assert!(scene.captions.is_empty(), "beyond scene_maxcaptionradius");
    assert_eq!(scene.diagnostics.attenuated_captions, 1);
}
/// A started scene of `events` (kind, end, flags; all from 0 s) with a citizen facing +X and a mark
/// 90 degrees to its left; it runs for 10 s.
fn facing_scene(events: &[(EventType, f32, u8)]) -> (World, Scene) {
    let world = World {
        entities: vec![
            entity("logic_choreographed_scene", "scene", &[]),
            entity("npc_citizen", "actor", &[]),
            entity("info_target", "mark", &[("origin", "0 100 0")]),
        ],
        ..Default::default()
    };
    let mut all: Vec<_> = events.iter().map(|e| (e.0, 0., "mark")).collect();
    all.push((EventType::FireTrigger, 10., "1"));
    let mut data = Arc::unwrap_or_clone(choreography(&all));
    data.actors.push(source_assets::scenes::Actor {
        name: "actor".into(),
        channels: Vec::new(),
    });
    for (event, (_, end, flags)) in data.events.iter_mut().zip(events) {
        event.actor = Some(0);
        event.end = Some(*end);
        event.flags |= flags;
    }
    let mut scene = Scene::new(&world);
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.);
    (world, scene)
}
/// Runs a scene for `seconds` in 10 ms steps and returns the actor's yaw.
fn face_for(world: &World, scene: &mut Scene, seconds: f32) -> f32 {
    for _ in 0..(seconds * 100.).round() as usize {
        scene.tick(world, Vec3::ZERO, 0.01);
    }
    let f = scene.states[1].rotation * Vec3::X;
    f.y.atan2(f.x).to_degrees()
}
const LOCK_BODY: u8 = 2;
#[test]
fn a_face_leads_with_the_torso_and_then_turns_the_feet() {
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., 0)]);
    // Half way up its half second ramp: 45 of 90 degrees, all in the spine and torso.
    let yaw = face_for(&world, &mut scene, 0.25);
    assert!(yaw.abs() < 1., "{yaw}");
    let twist = scene.scene_actors.twists[&1];
    assert!(twist.spine > 5. && twist.body > 0., "{twist:?}");
    // Then the feet take over, at up to 45 degrees per 0.1 s, and the torso straightens.
    let yaw = face_for(&world, &mut scene, 0.75);
    assert!((yaw - 90.).abs() < 0.1, "{yaw}");
    assert!(scene
        .scene_actors
        .twists
        .get(&1)
        .is_none_or(|t| t.spine.abs() < 1.));
    face_for(&world, &mut scene, 3.);
    assert!(scene.scene_actors.twists.is_empty());
    assert!(!scene
        .diagnostics
        .unsupported
        .contains_key("logic_choreographed_scene.actor-event:Face"));
    assert_eq!(angle_diff(10., 350.), 20.);
    assert_eq!(clamp_yaw(5., 358., 10.), 3.);
}
#[test]
fn a_face_that_locks_the_body_or_meets_a_busy_npc_only_twists_it() {
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., LOCK_BODY)]);
    assert!(face_for(&world, &mut scene, 1.).abs() < 1e-3);
    let twist = scene.scene_actors.twists[&1];
    assert!(
        (twist.spine - 30.).abs() < 0.1 && (twist.body - 30.).abs() < 0.1,
        "{twist:?}"
    );
    assert!(!scene.ai_scripted(1), "the NPC keeps its own AI");
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., 0)]);
    face_for(&world, &mut scene, 0.01);
    assert!(scene.ai_scripted(1));
    scene.refuse_scene(1, true);
    assert!(!scene.scene_locked(1));
    assert!(face_for(&world, &mut scene, 1.).abs() < 1e-3);
    assert!(scene.scene_actors.twists[&1].spine > 29.);
}
#[test]
fn a_face_turns_the_body_of_a_walking_npc_by_its_intensity() {
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., 0)]);
    let key = crate::npc::GoalKey {
        scene: crate::npc::AI_SCENE,
        event: 0,
        actor: 1,
    };
    scene.ai_register_move(key);
    let walk = |scene: &mut Scene, seconds: f32| {
        let mut yaw = 0.;
        for _ in 0..(seconds * 100.).round() as usize {
            scene.apply_movement(key, Vec3::ZERO, 0., Some(("Walk", 0.1)), false);
            yaw = face_for(&world, scene, 0.01);
        }
        yaw
    };
    // Along +X past a target at +Y: half way up the ramp the body faces between the two.
    let yaw = walk(&mut scene, 0.25);
    assert!((30. ..60.).contains(&yaw), "{yaw}");
    let yaw = walk(&mut scene, 0.75);
    assert!((yaw - 90.).abs() < 0.1, "{yaw}");
    // A pause stops the scene's clock, not the turn (a section waiting for this very walk).
    scene.send(0, "Pause", "");
    let yaw = walk(&mut scene, 3.);
    assert!((yaw - 90.).abs() < 0.1, "{yaw}");
    scene.send(0, "Resume", "");
    // The event ends at 2 s and its target 0.2 s later: the body turns back to the path.
    let yaw = walk(&mut scene, 1.7);
    assert!(yaw.abs() < 0.1, "{yaw}");
}
#[test]
fn a_scene_holds_an_npc_only_while_its_turns_moves_and_sequences_last() {
    // Looking, gesturing and speaking go over whatever the NPC's AI does.
    let quiet = [EventType::LookAt, EventType::Gesture, EventType::Speak];
    let (world, mut scene) = facing_scene(&quiet.map(|kind| (kind, 5., 0)));
    face_for(&world, &mut scene, 1.);
    assert!(!scene.ai_scripted(1));
    // A turn holds it to two seconds past its end, and all through a pause.
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., 0)]);
    face_for(&world, &mut scene, 1.);
    scene.send(0, "Pause", "");
    face_for(&world, &mut scene, 5.);
    assert!(scene.ai_scripted(1));
    scene.send(0, "Resume", "");
    face_for(&world, &mut scene, 2.9);
    assert!(scene.ai_scripted(1));
    face_for(&world, &mut scene, 0.2);
    assert!(!scene.ai_scripted(1));
    // A canceled scene lets go of it at once.
    let (world, mut scene) = facing_scene(&[(EventType::Face, 2., 0)]);
    face_for(&world, &mut scene, 1.);
    scene.send(0, "Cancel", "");
    face_for(&world, &mut scene, 0.1);
    assert!(scene.ai_scripted(1));
    face_for(&world, &mut scene, 0.2);
    assert!(!scene.ai_scripted(1));
}
#[test]
fn lookat_binds_target_alias_once_and_reports_missing_target_for_npcs_and_cyclers() {
    use crate::attention::Target;
    let mut world = World {
        entities: vec![
            entity("logic_choreographed_scene", "scene", &[("target1", "MARK")]),
            entity("npc_citizen", "actor", &[]),
            entity("cycler_actor", "cycler", &[]),
            entity("info_target", "mark", &[]),
        ],
        ..Default::default()
    };
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::LookAt, 0., "!TaRgEt1"),
        (EventType::LookAt, 0., "!player"),
        (EventType::LookAt, 0.1, "absent"),
    ]));
    for name in ["actor", "cycler"] {
        data.actors.push(source_assets::scenes::Actor {
            name: name.into(),
            channels: Vec::new(),
        });
    }
    for (id, e) in data.events.iter_mut().enumerate() {
        e.actor = Some(if id == 1 { 1 } else { 0 });
        e.end = Some(1.);
    }
    let mut scene = Scene::new(&world);
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.05);
    assert_eq!(scene.look_targets.report()[&1][0].target, Target::Entity(3));
    // Retail RTTI: CFlextalkActor <- CGenericActor <- CAI_BaseActor, whose LOOKAT adds
    // a look target like any NPC's.
    assert_eq!(scene.look_targets.report()[&2][0].target, Target::Player);
    // Renaming a surviving entity does not re-resolve an already-started event.
    world.entities[3].properties = vec![
        ("classname".into(), "info_target".into()),
        ("targetname".into(), "renamed".into()),
    ];
    scene.tick(&world, Vec3::ZERO, 0.1);
    assert_eq!(scene.look_targets.report()[&1][0].target, Target::Entity(3));
    assert_eq!(
        scene.diagnostics.unsupported["logic_choreographed_scene.LOOKAT:missing-target"],
        1
    );
}
#[test]
fn cycler_actor_named_and_target_aliases_deliver_real_actor_events() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[("target1", "gman"), ("OnTrigger1", "gate,Add,1,0,-1")],
            ),
            // A same-name non-actor must not shadow the flex-capable actor.
            entity("logic_relay", "gman", &[]),
            entity("cycler_actor", "gman", &[]),
            entity("math_counter", "gate", &[]),
            entity("cycler_actor_extra", "unproved_class", &[]),
            entity("npc_citizen", "existing_npc", &[]),
            entity("prop_dynamic", "existing_prop", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    assert_eq!(scene.scene_actor(&world, 0, "GmAn", usize::MAX), Some(2));
    assert_eq!(
        scene.scene_actor(&world, 0, "!TaRgEt1", usize::MAX),
        Some(2)
    );
    assert_eq!(
        scene.scene_actor(&world, 0, "unproved_class", usize::MAX),
        None
    );
    assert_eq!(
        scene.scene_actor(&world, 0, "existing_npc", usize::MAX),
        Some(5)
    );
    assert_eq!(
        scene.scene_actor(&world, 0, "existing_prop", usize::MAX),
        Some(6)
    );
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::Speak, 0., "OriginalTest.ActorLine"),
        (EventType::FireTrigger, 0.1, "1"),
        (EventType::StopPoint, 5., "noaction"),
    ]));
    for name in ["GmAn", "!TaRgEt1"] {
        data.actors.push(source_assets::scenes::Actor {
            name: name.into(),
            channels: Vec::new(),
        });
    }
    data.events[0].actor = Some(0);
    data.events[1].actor = Some(1);
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.2);
    assert_eq!(scene.sounds, vec!["OriginalTest.ActorLine"]);
    assert_eq!(scene.states[3].value, 1.);
    assert_eq!(scene.diagnostics.scene_events_started, 2);
    assert!(!scene
        .diagnostics
        .unsupported
        .contains_key("logic_choreographed_scene.missing-actor"));
    assert!(scene
        .animation_states(&world)
        .iter()
        .any(|s| s.entity == 2 && s.targetname == "gman"));
    scene.states[2].killed = true;
    assert_eq!(scene.scene_actor(&world, 0, "!target1", usize::MAX), None);
    assert!(!scene.animation_states(&world).iter().any(|s| s.entity == 2));
}
#[test]
#[ignore = "requires an installed owned HL2 copy; actor I/O, not intro camera/face/AI parity"]
fn owned_gman_intro_resolves_cycler_actor_and_starts_authored_speech() {
    let game = source_assets::install::discover().unwrap();
    let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
    let world = bsp.world("d1_trainstation_01").unwrap();
    let vfs = Vfs::mount(&game).unwrap();
    let mut scene = Scene::new(&world);
    scene.queue.clear();
    scene.load_choreography(&world, &vfs).unwrap();
    let id = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("scene2_lcs_intro"))
        .unwrap();
    let actor = world
        .entities
        .iter()
        .position(|e| e.get("targetname") == Some("gman"))
        .unwrap();
    assert_eq!(world.entities[actor].class(), "cycler_actor");
    assert_eq!(
        world.entities[actor].get("model"),
        Some("models/gman_high.mdl")
    );
    assert_eq!(
        scene.scene_actor(&world, id, "!target1", usize::MAX),
        Some(actor)
    );
    scene.send(id, "Start", "");
    for _ in 0..1201 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert_eq!(scene.diagnostics.scene_events_started, 17);
    assert!(!scene
        .diagnostics
        .unsupported
        .contains_key("logic_choreographed_scene.missing-actor"));
    assert!(scene.sounds.iter().any(|s| s == "Trainride.gman_riseshine"));
    assert!(scene.sounds.iter().any(|s| s == "Trainride.gman_02"));
}
#[test]
fn scene_stop_point_completes_once_without_cutting_off_tail() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[
                    ("OnStart", "started,Add,1,0,-1"),
                    ("OnCompletion", "finished,Add,1,0,-1"),
                    ("OnTrigger1", "tail,Add,1,0,-1"),
                ],
            ),
            entity("math_counter", "started", &[]),
            entity("math_counter", "finished", &[]),
            entity("math_counter", "tail", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.install_choreography(
        0,
        choreography(&[
            (EventType::StopPoint, 0.2, "noaction"),
            (EventType::FireTrigger, 0.5, "1"),
        ]),
    );
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.25);
    assert_eq!(scene.states[1].value, 1.);
    assert_eq!(scene.states[2].value, 1.);
    assert_eq!(scene.states[3].value, 0.);
    assert!(scene.choreography[&0].playback.is_some());
    scene.tick(&world, Vec3::ZERO, 0.5);
    assert_eq!(scene.states[2].value, 1.);
    assert_eq!(scene.states[3].value, 1.);
    assert_eq!(scene.diagnostics.scene_completions, 1);
    assert!(scene.choreography[&0].playback.is_none());
}
#[test]
fn scene_input_pause_resume_and_cancel_do_not_invent_completion() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[
                    ("OnCompletion", "count,Add,100,0,-1"),
                    ("OnCanceled", "count,Add,10,0,-1"),
                    ("OnTrigger1", "count,Add,1,0,-1"),
                ],
            ),
            entity("math_counter", "count", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.install_choreography(
        0,
        choreography(&[
            (EventType::FireTrigger, 1., "1"),
            (EventType::StopPoint, 2., "noaction"),
        ]),
    );
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(0, "Pause", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let before = scene.choreography[&0].playback.as_ref().unwrap().elapsed;
    scene.tick(&world, Vec3::ZERO, 4.);
    assert_eq!(
        scene.choreography[&0].playback.as_ref().unwrap().elapsed,
        before
    );
    assert_eq!(scene.states[1].value, 0.);
    scene.send(0, "Resume", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 1.1);
    assert_eq!(scene.states[1].value, 1.);
    scene.send(0, "Cancel", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 4.);
    assert_eq!(scene.states[1].value, 11.);
    assert_eq!(scene.diagnostics.scene_completions, 0);
}
#[test]
fn scene_actor_conditions_hold_section_until_explicit_resume() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[
                    ("target1", "actor"),
                    ("OnTrigger1", "door,Unlock,,0,-1"),
                    ("OnTrigger1", "door,Open,,0.1,-1"),
                ],
            ),
            entity("npc_citizen", "actor", &[]),
            entity("prop_door_rotating", "door", &[("locked", "1")]),
        ],
        ..Default::default()
    };
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::MoveTo, 0., "mark"),
        (EventType::Section, 0.1, "noaction"),
        (EventType::FireTrigger, 0.2, "1"),
    ]));
    data.events[0].actor = Some(0);
    data.events[0].flags |= 1;
    data.actors.push(source_assets::scenes::Actor {
        name: "!target1".into(),
        channels: Vec::new(),
    });
    let mut scene = Scene::new(&world);
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 2.);
    assert!(scene.states[2].locked);
    assert_eq!(scene.states[2].target, 0.);
    scene.tick(&world, Vec3::ZERO, 2.);
    assert!(scene.states[2].locked);
    assert!(scene
        .diagnostics
        .unsupported
        .contains_key("logic_choreographed_scene.SECTION:actor-resume-condition"));
    scene.send(0, "Resume", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.11);
    assert!(!scene.states[2].locked);
    assert_eq!(scene.states[2].target, 0.);
    scene.tick(&world, Vec3::ZERO, 0.11);
    assert_eq!(scene.states[2].target, 1.);
}
/// CBaseFlex::ProcessSequenceSceneEvent (d1_trainstation_03's cit_raidrunner_1): the walk that a
/// scene waits for goes on under the scene's sequence, which shows once the actor has arrived.
#[test]
fn a_walk_goes_on_under_its_own_scenes_sequence() {
    let world = performer(vec![
        entity(
            "logic_choreographed_scene",
            "scene",
            &[("target1", "actor"), ("OnTrigger1", "count,Add,1,0,-1")],
        ),
        entity("npc_citizen", "actor", &[("DefaultAnim", "idle")]),
        entity("info_target", "mark", &[("origin", "100 0 0")]),
        entity("math_counter", "count", &[]),
    ]);
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::MoveTo, 0., "mark"),
        (EventType::Sequence, 0.05, "Performance"),
        (EventType::Section, 0.1, "noaction"),
        (EventType::FireTrigger, 0.2, "1"),
    ]));
    data.actors.push(source_assets::scenes::Actor {
        name: "!target1".into(),
        channels: Vec::new(),
    });
    data.events[0].parameters[1] = "run".into();
    data.events[0].flags |= 1;
    for event in &mut data.events[..2] {
        event.actor = Some(0);
        event.end = Some(1.);
    }
    let mut scene = Scene::new(&world);
    scene.queue.clear();
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let key = crate::npc::GoalKey {
        scene: 0,
        event: 0,
        actor: 1,
    };
    let walked = |scene: &mut Scene, x: f32, clip: Option<(&str, f32)>| {
        scene.apply_movement(key, Vec3::new(x, 0., 0.), 0., clip, clip.is_none());
    };
    walked(&mut scene, 10., Some(("run_all", 0.1)));
    scene.tick(&world, Vec3::ZERO, 0.2);
    walked(&mut scene, 40., Some(("run_all", 0.3)));
    let shown = |scene: &Scene| (scene.states[1].origin.x, scene.states[1].animation.clone());
    assert_eq!(shown(&scene), (40., "run_all".into()));
    assert_eq!(scene.states[3].value, 0., "the scene waits for the walk");
    assert_eq!(
        scene.posing_scene(1),
        None,
        "its animation does not hold him"
    );
    walked(&mut scene, 100., None);
    assert_eq!(shown(&scene), (100., "performance".into()));
    assert_eq!(scene.posing_scene(1), Some(0));
    scene.tick(&world, Vec3::ZERO, 0.2);
    assert_eq!(scene.states[3].value, 1.);
    scene.tick(&world, Vec3::ZERO, 1.);
    assert_eq!(shown(&scene), (100., "idle".into()));
}
#[test]
fn movement_arrival_resolves_section_and_cancel_restores_body_animation() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[("target1", "actor"), ("OnTrigger1", "count,Add,1,0,-1")],
            ),
            entity("npc_barney", "actor", &[("DefaultAnim", "idle")]),
            entity("info_target", "mark", &[("origin", "100 0 0")]),
            entity("math_counter", "count", &[]),
        ],
        ..Default::default()
    };
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::MoveTo, 0., "mark"),
        (EventType::Section, 0.1, "noaction"),
        (EventType::FireTrigger, 0.2, "1"),
    ]));
    data.events[0].actor = Some(0);
    data.events[0].parameters[1] = "run".into();
    data.events[0].flags |= 1;
    data.events[0].end = Some(1.);
    data.actors.push(source_assets::scenes::Actor {
        name: "!target1".into(),
        channels: Vec::new(),
    });
    let mut scene = Scene::new(&world);
    scene.queue.clear();
    scene.install_choreography(0, Arc::new(data));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.2);
    let key = crate::npc::GoalKey {
        scene: 0,
        event: 0,
        actor: 1,
    };
    assert!(scene.movement_commands.iter().any(|command| matches!(command, SceneMoveCommand::Start {key: k, request} if *k == key && request.target_entity == 2 && request.target_feet == Vec3::new(100.,0.,0.))));
    let frozen = scene.choreography[&0].playback.as_ref().unwrap().elapsed;
    scene.apply_movement(
        key,
        Vec3::new(20., 0., 0.),
        0.,
        Some(("run_all", 0.3)),
        false,
    );
    scene.tick(&world, Vec3::ZERO, 1.);
    assert_eq!(
        scene.choreography[&0].playback.as_ref().unwrap().elapsed,
        frozen
    );
    assert_eq!(scene.states[3].value, 0.);
    assert_eq!(scene.animation_time(1), 0.3);
    scene.apply_movement(
        key,
        Vec3::new(40., 0., 0.),
        0.,
        Some(("run_all", 0.4)),
        false,
    );
    assert_eq!(scene.animation_time(1), 0.4);
    scene.states[1].scripted_by = Some(99);
    scene.apply_movement(key, Vec3::new(100., 0., 0.), 0., None, true);
    assert!(!scene.movement_ready[&key].arrived);
    assert_eq!(scene.states[1].origin.x, 40.);
    scene.states[1].scripted_by = None;
    scene.states[1].animation = "idle".into();
    scene.apply_movement(key, Vec3::new(100., 0., 0.), 0., None, true);
    scene.tick(&world, Vec3::ZERO, 0.2);
    assert_eq!(scene.states[3].value, 1.);
    scene.tick(&world, Vec3::ZERO, 1.);
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.apply_movement(
        key,
        Vec3::new(20., 0., 0.),
        0.,
        Some(("run_all", 0.1)),
        false,
    );
    scene.send(0, "Cancel", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[1].animation, "idle");
    assert!(!scene.movement_ready.contains_key(&key));
    assert!(scene
        .movement_commands
        .iter()
        .any(|c| matches!(c, SceneMoveCommand::Cancel(k) if *k == key)));
    scene.apply_movement(key, Vec3::new(100., 0., 0.), 0., None, true);
    assert_eq!(scene.states[1].origin.x, 20.);
    // The scene goes on before the arrival once the rest of the walk fits into the event's own
    // rest, 0.9 s from the section (d1_trainstation_01's security_pen_01, natively).
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.2);
    for (time_left, count) in [(None, 1.), (Some(0.), 1.), (Some(1.2), 1.), (Some(0.8), 2.)] {
        let walk = crate::npc::Progress {
            arrived: false,
            time_left,
        };
        scene.apply_movement(
            key,
            Vec3::new(50., 0., 0.),
            0.,
            Some(("run_all", 0.1)),
            walk,
        );
        scene.tick(&world, Vec3::ZERO, 0.2);
        assert_eq!(scene.states[3].value, count, "{time_left:?}");
    }
}
/// A world whose entity 1 has a model with the sequence "performance", a second long.
fn performer(entities: Vec<Entity>) -> World {
    use modkit_core::{
        animation::{Clip, Rig},
        ModelInstance,
    };
    World {
        entities,
        model_instances: vec![ModelInstance {
            background: false,
            model: "actor.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 2,
            body: 0,
            scale: 1.,
            kind: "npc_citizen".into(),
            solid: false,
            solid_mode: None,
            entity: Some(1),
            look: String::new(),
        }],
        rigs: BTreeMap::from([(
            "actor.mdl#2".into(),
            Rig {
                clips: BTreeMap::from([(
                    "performance".into(),
                    Clip {
                        layer: Default::default(),
                        fps: 30.,
                        looping: false,
                        frames: vec![vec![]; 31],
                        events: Vec::new(),
                    },
                )]),
                ..Default::default()
            },
        )]),
        ..Default::default()
    }
}

#[test]
fn scene_sequence_uses_installed_clip_scene_clock_and_restores_baseline() {
    let world = performer(vec![
        entity(
            "logic_choreographed_scene",
            "scene",
            &[("target1", "actor")],
        ),
        entity("npc_citizen", "actor", &[("DefaultAnim", "idle")]),
    ]);
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::Sequence, 0., "Performance"),
        (EventType::Gesture, 0.25, "wave"),
        (EventType::StopPoint, 3., "noaction"),
    ]));
    data.actors.push(source_assets::scenes::Actor {
        name: "!target1".into(),
        channels: Vec::new(),
    });
    for event in &mut data.events[..2] {
        event.actor = Some(0);
        event.end = Some(2.);
    }
    let mut scene = Scene::new(&world);
    scene.install_choreography(0, Arc::new(data));
    assert_eq!(
        scene.required_animation_clips(&world),
        BTreeMap::from([(
            "actor.mdl#2".into(),
            BTreeSet::from(["performance".into(), "wave".into()])
        ),])
    );
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.4);
    // A gesture without layer support must not replace the actual body sequence.
    assert_eq!(scene.states[1].animation, "performance");
    assert!((scene.animation_time(1) - 0.4).abs() < 1e-6);
    scene.send(0, "Pause", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let frozen = scene.animation_time(1);
    scene.tick(&world, Vec3::ZERO, 5.);
    assert_eq!(scene.states[1].animation, "performance");
    assert_eq!(scene.animation_time(1), frozen);
    let clocks = scene.choreography_states(&world);
    assert_eq!(clocks[0].pause_reason, Some("input"));
    assert!(clocks[0].active && clocks[0].pause);
    let samples = scene.animation_states(&world);
    assert_eq!(samples[0].scene_owner, Some(0));
    assert_eq!(samples[0].sample_time, frozen);
    assert!(samples[0].clip_loaded);
    scene.send(0, "Resume", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.5);
    assert!((scene.animation_time(1) - frozen - 0.5).abs() < 1e-6);
    scene.tick(&world, Vec3::ZERO, 1.1);
    assert_eq!(scene.states[1].animation, "idle");
    assert!(scene.choreography[&0].playback.is_some());
    // Cancel restores the baseline too, rather than leaving the NPC in a scene pose.
    scene.send(0, "Cancel", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.25);
    assert_eq!(scene.states[1].animation, "performance");
    scene.send(0, "Cancel", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[1].animation, "idle");
    let clocks = scene.choreography_states(&world);
    assert!(!clocks[0].active);
    assert!(clocks[0].elapsed.is_none());
    assert!(scene.animation_states(&world)[0].scene_owner.is_none());
    let mut missing =
        Arc::unwrap_or_clone(choreography(&[(EventType::Sequence, 0., "missing_clip")]));
    missing.actors.push(source_assets::scenes::Actor {
        name: "actor".into(),
        channels: Vec::new(),
    });
    missing.events[0].actor = Some(0);
    missing.events[0].end = Some(1.);
    scene.install_choreography(0, Arc::new(missing));
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.1);
    assert_eq!(scene.states[1].animation, "idle");
    assert!(scene
        .diagnostics
        .unsupported
        .contains_key("npc_citizen.animation:missing_clip"));
}

#[test]
fn a_scripted_move_plants_its_actor_two_ai_thinks_after_arriving() {
    // Native d1_trainstation_01 (npc_task_text, point_proximity_sensor positions): the
    // vortigaunt reaches ss_VortSweep2's mark at 105.96 s; TASK_PLANT_ON_SCRIPT and
    // OnBeginSequence follow at 106.17 s.
    let script = [("m_iszEntity", "walker"), ("m_fMoveTo", "1")];
    let w = World {
        entities: vec![
            entity("scripted_sequence", "ss", &script),
            entity("npc_citizen", "walker", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&w);
    scene.queue.clear();
    scene.send(0, "BeginSequence", "");
    scene.tick(&w, Vec3::ZERO, 0.015);
    let key = scene.states[0].script_move.expect("walks to the mark");
    scene.apply_movement(key, Vec3::ZERO, 0., None, true);
    let mut ticks = 0;
    while scene.states[0].script_move.is_some() {
        scene.tick(&w, Vec3::ZERO, 0.015);
        ticks += 1;
        assert!(ticks < 100, "never planted");
    }
    // The arrival tick, two thinks of seven 15 ms ticks, and the tick order.
    assert!((15..=16).contains(&ticks), "{ticks}");
}

#[test]
fn a_scene_finds_an_actor_created_after_its_start_and_skips_a_dead_one() {
    let world = World {
        entities: vec![
            entity(
                "logic_choreographed_scene",
                "scene",
                &[
                    ("OnTrigger1", "first,Trigger,,1000,-1"),
                    ("OnTrigger2", "second,Trigger,,1000,-1"),
                    ("OnTrigger3", "third,Trigger,,1000,-1"),
                ],
            ),
            entity("npc_alyx", "alyx", &[]),
        ],
        ..World::default()
    };
    let mut scene = Scene::new(&world);
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::FireTrigger, 0.1, "1"),
        (EventType::FireTrigger, 0.2, "2"),
        (EventType::FireTrigger, 0.3, "3"),
        (EventType::StopPoint, 5., "noaction"),
    ]));
    data.actors.push(source_assets::scenes::Actor {
        name: "Alyx".into(),
        channels: Vec::new(),
    });
    for event in &mut data.events[..3] {
        event.actor = Some(0);
    }
    scene.install_choreography(0, Arc::new(data));
    // Not there yet when the scene starts and at its first event.
    scene.states[1].killed = true;
    scene.send(0, "Start", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    scene.tick(&world, Vec3::ZERO, 0.12);
    scene.states[1].killed = false;
    scene.tick(&world, Vec3::ZERO, 0.1);
    scene.states[1].killed = true;
    scene.tick(&world, Vec3::ZERO, 0.1);
    let fired: Vec<_> = scene
        .queue
        .iter()
        .filter(|p| p.caller == 0)
        .map(|p| (p.target.as_str(), p.activator))
        .collect();
    assert_eq!(fired, [("second", 1)]);
}

#[test]
fn a_scene_move_may_name_a_sequence_as_its_style() {
    let world = World {
        entities: vec![
            entity("logic_choreographed_scene", "scene", &[]),
            entity("npc_alyx", "alyx", &[]),
            entity("info_target", "mark", &[("origin", "100 0 0")]),
        ],
        ..World::default()
    };
    let mut scene = Scene::new(&world);
    let mut data = Arc::unwrap_or_clone(choreography(&[
        (EventType::MoveTo, 0.1, "mark"),
        (EventType::StopPoint, 5., "noaction"),
    ]));
    data.actors.push(source_assets::scenes::Actor {
        name: "Alyx".into(),
        channels: Vec::new(),
    });
    data.events[0].actor = Some(0);
    data.events[0].parameters[1] = "Walk_all_moderate".into();
    scene.install_choreography(0, Arc::new(data));
    // Its root motion is loaded with the map, for the actors the name can stand for.
    let loaded = scene.scene_move_sequences(&world, 1);
    assert_eq!(loaded, ["Walk_all_moderate".to_owned()].into());
    assert!(scene.scene_move_sequences(&world, 2).is_empty());
    scene.send(0, "Start", "");
    for _ in 0..10 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let style = crate::npc::MoveStyle::custom("walk_all_moderate");
    assert!(matches!(
        &scene.movement_commands[..],
        [SceneMoveCommand::Start { request, .. }] if request.style == style
    ));
}
