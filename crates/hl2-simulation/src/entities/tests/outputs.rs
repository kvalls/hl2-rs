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
