use super::{InputSnapshot, Participant, Target};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::{Entity, World};

fn counters(names: [&str; 2]) -> World {
    let entities = names
        .into_iter()
        .map(|name| Entity {
            properties: vec![
                ("classname".into(), "math_counter".into()),
                ("targetname".into(), name.into()),
            ],
        })
        .collect();
    World {
        name: "test".into(),
        entities,
        ..Default::default()
    }
}

#[test]
fn inputs_round_trip_with_swapped_entities_and_a_different_clock() {
    let mut before = Scene::new(&counters(["one", "two"]));
    before.time = 15.;
    before.send_delayed(0, "SetValue", "8", 0.25);
    before.queue[0].activator = 1;
    before.queue[0].opener = Some(Vec3::new(0., 4., 7.));
    assert!(before.send_named("one", "Add", "2", 0.25));
    before.send(1, "SetValue", "4");
    before.time += 0.125;

    let saved = InputSnapshot::capture(&before, "testgame", 1008).unwrap();
    let bytes = serde_json::to_vec(&saved).unwrap();
    let restored: InputSnapshot = serde_json::from_slice(&bytes).unwrap();
    assert_eq!((restored.tick, restored.time), (1008, 15.125));

    let world = counters(["two", "one"]);
    let mut after = Scene::new(&world);
    after.time = 23.;
    after.send(0, "SetValue", "99");
    restored
        .restore_into(&mut after, "testgame", &[1, 0])
        .unwrap();
    assert_eq!(after.queue.len(), 3);
    let first = &after.queue[0];
    assert_eq!(first.target, "#1");
    assert_eq!((first.caller, first.activator), (1, 0));
    assert_eq!(first.opener, Some(Vec3::new(0., 4., 7.)));
    assert_eq!(after.queue[1].target, "one");
    assert_eq!(after.queue[1].caller, usize::MAX);
    assert_eq!(after.queue[2].due, 22.875);

    after.deliver_due(&world, Vec3::ZERO);
    assert_eq!((after.states[0].value, after.states[1].value), (4., 0.));
    after.time += 0.125;
    after.send(1, "Add", "3");
    assert_eq!(after.queue.last().unwrap().sequence, 4);
    after.deliver_due(&world, Vec3::ZERO);
    assert_eq!((after.states[0].value, after.states[1].value), (4., 13.));
    assert!(after.queue.is_empty());
}

#[test]
fn bad_input_blocks_leave_the_destination_queue_untouched() {
    let world = counters(["one", "two"]);
    let mut before = Scene::new(&world);
    before.send(0, "Add", "1");
    before.send(1, "Add", "2");
    let capture = || InputSnapshot::capture(&before, "a", 9).unwrap();
    let mut after = Scene::new(&world);
    after.send(1, "Add", "8");
    let mut reject = |block: InputSnapshot, slots: &[usize]| {
        assert!(block.restore_into(&mut after, "a", slots).is_err());
        assert_eq!((after.queue.len(), after.sequence), (1, 1));
        assert_eq!(after.queue[0].parameter, "8");
    };
    reject(capture(), &[0]);
    reject(capture(), &[0, 0]);
    reject(capture(), &[0, 2]);
    for corrupt in [
        (|s: &mut InputSnapshot| s.version += 1) as fn(&mut InputSnapshot),
        |s| s.game = "b".into(),
        |s| s.map = "other".into(),
        |s| s.time = f64::NAN,
        |s| s.sequence = u64::MAX,
        |s| s.inputs[1].sequence = 1,
        |s| s.inputs[1].sequence = 3,
        |s| s.inputs[1].delay = f64::INFINITY,
        |s| s.inputs[1].caller = Participant::Entity(2),
        |s| s.inputs[1].activator = Participant::Entity(2),
        |s| s.inputs[1].target = Target::Named("#1".into()),
        |s| s.inputs[1].target = Target::Direct(Participant::Entity(2)),
        |s| s.inputs[1].opener = Some(Vec3::NAN),
    ] {
        let mut block = capture();
        corrupt(&mut block);
        reject(block, &[0, 1]);
    }
}

#[test]
fn direct_player_and_symbolic_targets_remain_distinct() {
    let mut scene = Scene::new(&counters(["one", "two"]));
    scene.send(usize::MAX, "Enable", "");
    assert!(scene.send_named("!activator", "Enable", "", 0.));
    let block = InputSnapshot::capture(&scene, "a", 0).unwrap();
    assert!(matches!(
        block.inputs[0].target,
        Target::Direct(Participant::Player)
    ));
    block.restore_into(&mut scene, "a", &[1, 0]).unwrap();
    assert_eq!(scene.queue[0].target, format!("#{}", usize::MAX));
    assert_eq!(scene.queue[1].target, "!activator");
}

#[test]
fn an_unmapped_runtime_participant_prevents_capture() {
    let mut scene = Scene::new(&counters(["one", "two"]));
    scene.send(2, "Kill", "");
    assert!(InputSnapshot::capture(&scene, "a", 1).is_err());
}
