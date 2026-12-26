//! Outputs that carry a value (COutputInt, COutputFloat).
use super::*;

/// A valued output (the queue goal's OnQueueMoved with its new count) hands the value to the
/// connections that have no parameter of their own; an authored parameter is kept.
#[test]
fn a_valued_output_passes_its_value_to_connections_without_a_parameter() {
    let world = World {
        entities: vec![
            entity(
                "ai_goal_actbusy_queue",
                "queue",
                &[
                    ("OnQueueMoved", "counter,SetValue,,0,-1"),
                    ("OnQueueMoved", "relay,Trigger,authored,0,-1"),
                ],
            ),
            entity("math_counter", "counter", &[]),
            entity("logic_relay", "relay", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.queue.clear();
    scene.fire_value(0, "OnQueueMoved", 3., 0);
    let mut sent: Vec<_> = scene
        .queue
        .iter()
        .map(|p| (p.target.clone(), p.parameter.clone()))
        .collect();
    sent.sort();
    assert_eq!(
        sent,
        [
            ("counter".to_owned(), "3".to_owned()),
            ("relay".to_owned(), "authored".to_owned())
        ]
    );
}

/// CLogicRelay::InputTrigger: d1_trainstation_02's `logic_breen_startbreencast` is triggered
/// by a trigger and a logic_auto within the same moment, and starts the broadcast once.
#[test]
fn a_relay_waits_for_its_last_output_before_it_fires_again() {
    let output = [
        ("OnTrigger", "counter,Add,1,0,-1"),
        ("OnTrigger", "counter,Add,10,2,-1"),
    ];
    let fast = [output[0], output[1], ("spawnflags", "2")];
    let world = World {
        entities: vec![
            entity("logic_relay", "relay", &output),
            entity("logic_relay", "fast", &fast),
            entity("math_counter", "counter", &[]),
        ],
        ..Default::default()
    };
    let counted = |relay: &str, wait: usize| {
        let mut scene = Scene::new(&world);
        for ticks in [3, wait, 200] {
            scene.send_named(relay, "Trigger", "", 0.);
            for _ in 0..ticks {
                scene.tick(&world, Vec3::ZERO, 0.015);
            }
        }
        scene.states[2].value
    };
    assert_eq!(counted("relay", 3), 11.);
    assert_eq!(counted("relay", 150), 22.);
    assert_eq!(counted("fast", 3), 33.);
}

/// CDynamicProp: an ordered animation tells when it begins and when it is over, and the prop
/// then goes back to its default animation; one that loops never ends.
#[test]
fn a_prop_returns_to_its_default_animation() {
    use modkit_core::animation::{Clip, Rig};
    let clip = |frames: usize, looping: bool| Clip {
        layer: Default::default(),
        events: Vec::new(),
        fps: 30.,
        looping,
        frames: vec![vec![]; frames],
    };
    let instance = modkit_core::ModelInstance {
        background: false,
        model: "gate.mdl".into(),
        origin: Vec3::ZERO,
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "prop_dynamic".into(),
        solid: false,
        solid_mode: None,
        entity: Some(0),
        ..Default::default()
    };
    let clips = [
        ("idle", clip(31, true)),
        ("open", clip(31, false)),
        ("spin", clip(31, true)),
    ];
    let rig = Rig {
        clips: clips.map(|(name, clip)| (name.into(), clip)).into(),
        ..Default::default()
    };
    let world = World {
        entities: vec![
            entity(
                "prop_dynamic",
                "gate",
                &[
                    ("DefaultAnim", "idle"),
                    ("OnAnimationBegun", "count,Add,1,0,-1"),
                    ("OnAnimationDone", "count,Add,100,0,-1"),
                ],
            ),
            entity("math_counter", "count", &[]),
        ],
        model_instances: vec![instance],
        rigs: BTreeMap::from([("gate.mdl#0".into(), rig)]),
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut play = |name: &str, seconds: f32| {
        scene.send(0, "SetAnimation", name);
        for _ in 0..(seconds / 0.015) as usize {
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        (scene.states[0].animation.clone(), scene.states[1].value)
    };
    assert_eq!(play("open", 1.), ("open".into(), 1.));
    // It ended at the first think that saw its last frame, 1.155 s after its start.
    assert_eq!(play("open", 1.3), ("idle".into(), 103.));
    assert_eq!(play("spin", 3.), ("spin".into(), 104.));
}

/// Kleiner's lab goes on when a logic_compare finds that nobody took the suit yet; a counter
/// asked for its value hands it to one (d2_coast_01's jump).
#[test]
fn a_compare_tells_how_its_value_stands_and_a_branch_toggles() {
    let world = World {
        entities: vec![
            entity(
                "logic_compare",
                "compare",
                &[
                    ("InitialValue", "0"),
                    ("CompareValue", "1"),
                    ("OnEqualTo", "count,Add,1,0,-1"),
                    ("OnNotEqualTo", "count,Add,10,0,-1"),
                    ("OnGreaterThan", "count,Add,100,0,-1"),
                    ("OnLessThan", "count,Add,1000,0,-1"),
                ],
            ),
            entity("math_counter", "count", &[]),
            entity(
                "math_counter",
                "asked",
                &[
                    ("startvalue", "7"),
                    ("OnGetValue", "compare,SetValueCompare,,0,-1"),
                ],
            ),
            entity(
                "logic_branch",
                "branch",
                &[
                    ("InitialValue", "1"),
                    ("OnTrue", "count,Add,1,0,-1"),
                    ("OnFalse", "count,Add,5,0,-1"),
                ],
            ),
        ],
        ..Default::default()
    };
    let counted = |sent: &[(&str, &str, &str)]| {
        let mut scene = Scene::new(&world);
        for (target, input, value) in sent {
            assert!(scene.send_named(target, input, value, 0.));
            scene.tick(&world, Vec3::ZERO, 0.015);
        }
        scene.tick(&world, Vec3::ZERO, 0.015);
        scene.states[1].value
    };
    assert_eq!(counted(&[("compare", "Compare", "")]), 1010.);
    assert_eq!(counted(&[("compare", "SetValueCompare", "1")]), 1.);
    let raised = [
        ("compare", "SetCompareValue", "0"),
        ("compare", "Compare", ""),
    ];
    assert_eq!(counted(&raised), 1.);
    assert_eq!(counted(&[("asked", "GetValue", "")]), 110.);
    assert_eq!(counted(&[("branch", "Test", "")]), 1.);
    assert_eq!(counted(&[("branch", "ToggleTest", "")]), 5.);
}

#[test]
fn user_outputs_a_removed_family_and_the_math_entities() {
    let world = World {
        entities: vec![
            entity(
                "func_tracktrain",
                "train",
                &[("OnUser1", "value,Add,3,0,-1")],
            ),
            entity("info_target", "rider", &[("parentname", "train")]),
            entity("info_target", "grandchild", &[("parentname", "rider")]),
            entity(
                "math_counter",
                "value",
                &[("OutValue", "remap,InValue,,0,-1")],
            ),
            entity(
                "math_remap",
                "remap",
                &[
                    ("in1", "0"),
                    ("in2", "10"),
                    ("out1", "100"),
                    ("out2", "200"),
                    ("spawnflags", "2"),
                    ("OutValue", "result,SetValue,,0,-1"),
                ],
            ),
            entity("math_counter", "result", &[]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let mut send = |target: &str, input: &str, value: &str| {
        assert!(scene.send_named(target, input, value, 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        scene.tick(&world, Vec3::ZERO, 0.015);
        let removed = [0, 1, 2].map(|id| scene.states[id].killed);
        (scene.states[5].value, removed)
    };
    assert_eq!(send("train", "FireUser1", ""), (130., [false; 3]));
    assert_eq!(send("value", "Multiply", "2").0, 160.);
    assert_eq!(send("value", "Divide", "4").0, 115.);
    assert_eq!(send("value", "Add", "50").0, 200., "clamped");
    assert_eq!(send("train", "KillHierarchy", "").1, [true; 3]);
}

/// CBaseAnimating's SetBodyGroup writes m_nBody itself; the host draws the prop with that body.
#[test]
fn a_prop_takes_the_body_it_is_sent() {
    let sent = [("OnTrigger", "bars,SetBodyGroup,1,0,-1")];
    let world = World {
        entities: vec![
            entity("prop_dynamic", "bars", &[]),
            entity("logic_relay", "broken", &sent),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    assert_eq!(scene.bodies.get(&0), None);
    scene.send_named("broken", "Trigger", "", 0.);
    for _ in 0..3 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert_eq!(scene.bodies.get(&0), Some(&1));
}
