//! What a scripted_sequence's actor does from the walk to the mark up to the post idle.
use super::*;
use modkit_core::{
    animation::{Clip, ClipLayer, MovementRecord, Rig, RootMotion},
    ModelInstance,
};

/// Clips of 30 frames a second: `action` (1 s, 0.2 s fade-out) turns its actor by 90 degrees and
/// carries it 30 units ahead, `post` (0.5 s) and `idle` stand.
fn world(script: &[(&str, &str)]) -> World {
    let clip = |frames: usize, looping: bool| Clip {
        layer: Default::default(),
        events: Vec::new(),
        fps: 30.,
        looping,
        frames: vec![vec![]; frames],
    };
    let mut action = clip(31, false);
    action.layer = ClipLayer {
        fade_out: 0.2,
        root_motion: Some(RootMotion {
            fps: 30.,
            frame_count: 31,
            records: vec![MovementRecord {
                end_frame: 30,
                motion_flags: 0xc0,
                v0: 30.,
                v1: 30.,
                end_yaw_degrees: 90.,
                direction: Vec3::X,
                cumulative_position: Vec3::X * 30.,
            }],
        }),
        ..Default::default()
    };
    let clips = [
        ("action", action),
        ("post", clip(16, false)),
        ("idle", clip(31, true)),
        ("walk", clip(31, true)),
    ];
    let mut properties = vec![
        ("m_iszEntity", "actor"),
        ("angles", "0 40 0"),
        ("OnEndSequence", "ended,Add,1,0,-1"),
        ("OnPostIdleEndSequence", "posts,Add,1,0,-1"),
    ];
    properties.extend_from_slice(script);
    World {
        entities: vec![
            entity("scripted_sequence", "script", &properties),
            entity("npc_citizen", "actor", &[("DefaultAnim", "idle")]),
            entity("math_counter", "ended", &[]),
            entity("math_counter", "posts", &[]),
        ],
        model_instances: vec![ModelInstance {
            background: false,
            model: "actor.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_citizen".into(),
            solid: true,
            solid_mode: None,
            entity: Some(1),
            ..Default::default()
        }],
        rigs: BTreeMap::from([(
            "actor.mdl#0".into(),
            Rig {
                clips: clips.map(|(name, clip)| (name.to_owned(), clip)).into(),
                ..Default::default()
            },
        )]),
        ..Default::default()
    }
}
fn yaw(scene: &Scene) -> f32 {
    crate::ai::host::yaw_of(scene, 1)
}
fn run(world: &World, scene: &mut Scene, seconds: f32) {
    for _ in 0..(seconds / 0.015).round() as usize {
        scene.tick(world, Vec3::ZERO, 0.015);
    }
}

/// d1_trainstation_01's Luggage_Drop: the citizen turns and steps with the sequence, which ends
/// at the first think (every 7 ticks) after it starts to fade out.
#[test]
fn an_action_carries_its_actor_and_ends_at_its_fade_out() {
    let w = world(&[("m_iszPlay", "action"), ("m_fMoveTo", "4")]);
    let mut s = Scene::new(&w);
    s.send(0, "BeginSequence", "");
    run(&w, &mut s, 0.51);
    assert_eq!(s.states[1].animation, "action");
    assert!((yaw(&s) - 85.).abs() < 3., "{}", yaw(&s));
    assert!(s.states[1].origin.length() > 12., "{}", s.states[1].origin);
    assert_eq!(s.states[2].value, 0.);
    run(&w, &mut s, 0.36);
    assert_eq!(s.states[2].value, 1.);
    assert!((yaw(&s) - 115.6).abs() < 3., "{}", yaw(&s));
}

#[test]
fn a_looping_post_idle_keeps_its_actor() {
    let post = [("m_iszPostIdle", "post"), ("m_fMoveTo", "4")];
    let looping: Vec<_> = post.into_iter().chain([("spawnflags", "256")]).collect();
    for (properties, held) in [(post.to_vec(), false), (looping, true)] {
        let w = world(&properties);
        let mut s = Scene::new(&w);
        s.send(0, "BeginSequence", "");
        run(&w, &mut s, 0.4);
        assert_eq!(s.states[1].script_post_idle, Some(0));
        // It is the script's as long as the post idle lasts.
        assert!(s.ai_scripted(1));
        run(&w, &mut s, 1.4);
        assert_eq!(s.states[1].script_post_idle.is_some(), held);
        assert_eq!(s.ai_scripted(1), held);
        assert_eq!(s.states[3].value, if held { 3. } else { 1. });
    }
}

/// A script's actor that is hurt goes back to its AI, in its action as in its post idle, unless
/// the script has SF_SCRIPT_NOINTERRUPT.
#[test]
fn being_hurt_frees_the_actor_of_a_script_that_allows_it() {
    for (play, flags, freed) in [
        ("action", "0", true),
        ("action", "32", false),
        ("", "256", true),
        ("", "288", false),
    ] {
        let w = world(&[
            ("m_iszPlay", play),
            ("m_iszPostIdle", "post"),
            ("m_fMoveTo", "4"),
            ("spawnflags", flags),
        ]);
        let mut s = Scene::new(&w);
        s.send(0, "BeginSequence", "");
        run(&w, &mut s, 0.4);
        assert!(s.ai_scripted(1));
        s.hurt_in_script(&w, 1);
        assert_eq!(!s.ai_scripted(1), freed, "{play} {flags}");
    }
}

/// The walk's sequence outlasts the arrival by a think and gives way to the idle for another;
/// a custom move keeps it. Both reach the mark's angles without turning back on the way.
#[test]
fn the_walk_to_the_mark_ends_in_two_thinks() {
    for (move_to, before_the_action) in [("1", "idle"), ("3", "walk")] {
        let w = world(&[("m_iszPlay", "action"), ("m_fMoveTo", move_to)]);
        let mut s = Scene::new(&w);
        s.send(0, "BeginSequence", "");
        run(&w, &mut s, 0.03);
        let key = s.states[0].script_move.expect("a walk to the mark");
        let step = |animation, progress: bool| crate::npc::MotorStep {
            feet: Vec3::ZERO,
            yaw_degrees: 0.,
            animation,
            progress: progress.into(),
            yaw_speed: 150.,
            facing: Some(40.),
            stride: None,
        };
        s.ai_set_yaw(1, 30.);
        s.apply_motor_step(key, &step(Some(("walk", 0.1)), false));
        s.apply_motor_step(key, &step(None, true));
        assert!((yaw(&s) - 34.5).abs() < 0.1, "turned back to {}", yaw(&s));
        run(&w, &mut s, 0.09);
        assert_eq!(s.states[1].animation, "walk");
        run(&w, &mut s, 0.03);
        assert_eq!(s.states[1].animation, before_the_action);
        run(&w, &mut s, 0.09);
        assert!((yaw(&s) - 40.).abs() < 1., "{}", yaw(&s));
        run(&w, &mut s, 0.03);
        assert_eq!(s.states[1].animation, "action");
    }
}

/// Barney's run of d1_trainstation_01's security_04 ends after its scene: only a walk that is to
/// stop at a distance from its target ends with it, and a canceled scene takes every walk along.
#[test]
fn a_walk_outlasts_the_end_of_its_scene() {
    use source_assets::scenes::{Actor, EventType};
    let mut w = world(&[]);
    w.entities[0] = entity("logic_choreographed_scene", "scene", &[]);
    w.entities.push(entity("info_target", "mark", &[]));
    for (distance, cancel, goes_on) in [(0., false, true), (40., false, false), (0., true, false)] {
        let mut data = std::sync::Arc::unwrap_or_clone(super::scenes::choreography(&[(
            EventType::MoveTo,
            0.1,
            "mark",
        )]));
        data.actors.push(Actor {
            name: "actor".into(),
            channels: Vec::new(),
        });
        data.events[0].actor = Some(0);
        data.events[0].end = Some(0.5);
        data.events[0].distance = distance;
        data.events[0].parameters[1] = "run".into();
        let mut s = Scene::new(&w);
        s.install_choreography(0, std::sync::Arc::new(data));
        s.send(0, "Start", "");
        run(&w, &mut s, 0.3);
        let key = *s.movement_ready.keys().next().expect("a walk");
        let step = |s: &mut Scene, arrived: bool| {
            let animation = (!arrived).then_some(("walk", 0.1));
            s.apply_movement(key, Vec3::X * 20., 0., animation, arrived);
        };
        step(&mut s, false);
        if cancel {
            s.send(0, "Cancel", "");
        }
        // Past the scene's last lock on its actors.
        run(&w, &mut s, 0.5);
        assert!(s.choreography[&0].playback.is_none());
        assert_eq!(s.movement_ready.contains_key(&key), goes_on, "{distance}");
        assert_eq!(s.ai_scripted(1), goes_on);
        let walk = if goes_on { "walk" } else { "idle" };
        assert_eq!(s.states[1].animation, walk);
        // At its mark the walk is over.
        step(&mut s, true);
        assert!(s.movement_ready.is_empty(), "{:?}", s.movement_ready);
        assert!(!s.ai_scripted(1), "{distance}");
        assert_eq!(s.states[1].animation, "idle");
    }
}

/// d1_trainstation_05: the script asks for "barney", who is named "Barney", and another one for
/// Lamarr, a generic_actor.
#[test]
fn a_script_finds_its_actor_whatever_the_case_and_class() {
    let mut world = world(&[("m_iszPlay", "action"), ("m_iszEntity", "Actor")]);
    world.entities[1] = entity("generic_actor", "aCTOR", &[("DefaultAnim", "idle")]);
    let mut scene = Scene::new(&world);
    scene.send(0, "BeginSequence", "");
    run(&world, &mut scene, 0.1);
    assert_eq!(scene.states[1].animation, "action");
}

/// Alyx's roll away from the van in ep1_citadel_00: the scene that orders it shows its own copy of
/// the animation on her meanwhile.
#[test]
fn a_script_does_not_wait_for_a_scenes_sequence() {
    let mut world = world(&[("m_iszPlay", "action"), ("m_fMoveTo", "1")]);
    let keys = [("target1", "actor")];
    let scene = entity("logic_choreographed_scene", "scene", &keys);
    world.entities.push(scene);
    let mut scene = Scene::new(&world);
    let mut data = Arc::unwrap_or_clone(scenes::choreography(&[(EventType::Sequence, 0., "post")]));
    data.actors.push(source_assets::scenes::Actor {
        name: "!target1".into(),
        channels: Vec::new(),
    });
    (data.events[0].actor, data.events[0].end) = (Some(0), Some(5.));
    scene.install_choreography(4, Arc::new(data));
    scene.send(4, "Start", "");
    run(&world, &mut scene, 0.1);
    assert_eq!(scene.body_sequence_owner(1), Some(4));
    scene.send(0, "BeginSequence", "");
    run(&world, &mut scene, 0.05);
    // Free to walk to the mark: the walk is refused to an actor whom a sequence holds.
    assert_eq!(scene.body_sequence_owner(1), None);
}

/// Dog's bones and the player's way through furniture, by input; other classes do not know them.
#[test]
fn followers_and_player_collision_follow_their_inputs() {
    let classes = ["npc_dog", "npc_furniture", "npc_citizen"];
    let entities = classes.map(|class| entity(class, class, &[])).to_vec();
    let world = World {
        entities,
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut after = |inputs: [&str; 2]| {
        for id in 0..classes.len() {
            for input in inputs {
                scene.send(id, input, "");
            }
        }
        run(&world, &mut scene, 0.05);
        let flags = |s: &State| (s.bones_off, s.player_goes_through);
        [0, 1, 2].map(|id| flags(&scene.states[id]))
    };
    let off = after(["TurnBoneFollowersOff", "DisablePlayerCollision"]);
    assert_eq!(off, [(true, false), (false, true), (false, false)]);
    let on = after(["TurnBoneFollowersOn", "EnablePlayerCollision"]);
    assert_eq!(on, [(false, false); 3]);
}
