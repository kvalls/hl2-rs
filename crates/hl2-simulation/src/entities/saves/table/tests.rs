use super::super::tests::counters;
use super::{EntitySnapshot, Link, Parent, Quat, Scene, Vec3, World};
use crate::globals::GlobalState;

fn sample() -> (World, Scene) {
    let world = counters(["one", "two"]);
    let mut scene = Scene::new(&world);
    scene.states[0].value = 7.;
    scene.states[0].origin = Vec3::new(1., 2., 3.);
    scene.globals.set_state("door", GlobalState::On);
    scene.send_delayed(0, "Add", "5", 0.125);
    (world, scene)
}

fn link(parent: u32) -> Link {
    Link {
        entity: parent,
        attachment: None,
        origin: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    }
}

#[test]
fn runtime_children_resolve_their_parents_by_creation_slot() {
    let (mut original, mut before) = sample();
    let mut template = original.entities[0].clone();
    template.properties.extend([
        ("OnHitMax".into(), "one,Add,2,0,-1".into()),
        ("OnHitMax".into(), "two,Add,4,0,-1".into()),
    ]);
    let [first, second, deleted] = ["A", "B", "C"].map(|marker| {
        let mut entity = template.clone();
        entity.properties.push(("marker".into(), marker.into()));
        before.spawn_entity(&mut original, entity)
    });
    before.states[first].origin = Vec3::new(100., 200., 300.);
    before.states[second].parent = Some(Parent::from_local(first, None, Vec3::X, Quat::IDENTITY));
    before.states[second].value = 9.;
    before.send_delayed(second, "Add", "3", 0.125);
    before.queue[0].caller = deleted;
    before.states[deleted].killed = true;
    let saved = EntitySnapshot::capture(&original, &before, "testgame", 100, 2).unwrap();
    let data = serde_json::to_vec(&saved).unwrap();
    let block: EntitySnapshot = serde_json::from_slice(&data).unwrap();
    assert_eq!(block.clock(), (100, before.time));

    let mut world = counters(["one", "two"]);
    let mut after = Scene::new(&world);
    let definitions: Vec<_> = block
        .runtime_entities(&world, "testgame")
        .unwrap()
        .cloned()
        .collect();
    assert_eq!(definitions.len(), 3);
    let mut slots = [0, 1, 0, 0, 0];
    for (i, definition) in definitions.into_iter().enumerate() {
        assert_eq!(definition.properties, original.entities[i + 2].properties);
        slots[i + 2] = after.spawn_entity(&mut world, definition);
    }
    assert_eq!(slots, [0, 1, 2, 3, 4]);
    after.time = 10.;
    assert!(block
        .restore_into(&world, &mut after, "testgame", &[0, 1, 4, 2, 3])
        .is_err());
    assert!(after.queue.is_empty());
    assert!(!after.states[slots[deleted]].killed);
    block
        .restore_into(&world, &mut after, "testgame", &slots)
        .unwrap();
    assert!(after.states[slots[deleted]].killed);
    assert_eq!(after.queue[0].caller, slots[deleted]);
    let child = slots[second];
    let parent = slots[first];
    assert_eq!(after.states[child].parent.as_ref().unwrap().entity, parent);
    after.follow_parent(&world, child);
    assert_eq!(
        after.states[child].origin,
        before.states[first].origin + Vec3::X
    );
    assert_eq!(after.states[0].origin, before.states[0].origin);
    assert!(after.globals.is_on("DOOR"));
    after.time += 0.125;
    after.deliver_due(&world, Vec3::ZERO);
    assert_eq!(after.states[0].value, 12.);
    assert_eq!(after.states[child].value, 12.);
    assert_eq!(after.states[parent].value, 0.);
}

#[test]
fn a_deleted_namesake_cannot_move_ahead_of_a_pending_parent() {
    let (mut original, mut before) = sample();
    let pair = counters(["pair", "pair"]);
    for parent in pair.entities {
        before.spawn_entity(&mut original, parent);
    }
    before.states[3].killed = true;
    before.send_delayed(1, "SetParent", "pair", 0.125);
    let block = EntitySnapshot::capture(&original, &before, "testgame", 1, 2).unwrap();
    let mut after = Scene::new(&original);
    assert!(block
        .restore_into(&original, &mut after, "testgame", &[0, 1, 3, 2])
        .is_err());
    assert!(after.queue.is_empty());
    assert!(!after.states[2].killed);
    block
        .restore_into(&original, &mut after, "testgame", &[0, 1, 2, 3])
        .unwrap();
    after.time += 0.125;
    after.deliver_due(&original, Vec3::ZERO);
    assert_eq!(after.states[1].parent.as_ref().unwrap().entity, 2);
    assert!(after.states[3].killed);
}

#[test]
fn restoring_a_group_preserves_the_last_writer_of_a_named_input() {
    let (mut original, mut before) = sample();
    for value in [1, 2] {
        let relay = modkit_core::Entity {
            properties: vec![
                ("classname".into(), "logic_relay".into()),
                ("targetname".into(), "group".into()),
                ("OnTrigger".into(), format!("two,SetValue,{value},0,-1")),
            ],
        };
        before.spawn_entity(&mut original, relay);
    }
    assert!(before.send_named("group", "Trigger", "", 0.125));
    let saved = EntitySnapshot::capture(&original, &before, "testgame", 1, 2).unwrap();
    for order in [[1, 0], [0, 1]] {
        let mut world = counters(["one", "two"]);
        let mut after = Scene::new(&world);
        let definitions: Vec<_> = saved
            .runtime_entities(&world, "testgame")
            .unwrap()
            .cloned()
            .collect();
        let mut slots = [0, 1, 0, 0];
        for i in order {
            slots[i + 2] = after.spawn_entity(&mut world, definitions[i].clone());
        }
        let result = saved.restore_into(&world, &mut after, "testgame", &slots);
        if order == [1, 0] {
            assert!(result.is_err());
            assert!(after.queue.is_empty());
        } else {
            result.unwrap();
            after.time += 0.125;
            after.deliver_due(&world, Vec3::ZERO);
            assert_eq!(after.states[1].value, 2.);
        }
    }
}

#[test]
fn malformed_globals_do_not_replace_the_candidates_state() {
    let (world, before) = sample();
    let block = EntitySnapshot::capture(&world, &before, "testgame", 1, 2).unwrap();
    for bad in ["DOOR", ""] {
        let mut data = serde_json::to_value(&block).unwrap();
        let names = data["globals"]["table"].as_object_mut().unwrap();
        let entry = names.remove("door").unwrap();
        names.insert(bad.into(), entry);
        let invalid: EntitySnapshot = serde_json::from_value(data).unwrap();
        let mut after = Scene::new(&world);
        after.globals.set_state("gate", GlobalState::On);
        assert!(invalid
            .restore_into(&world, &mut after, "testgame", &[0, 1])
            .is_err());
        assert!(after.globals.is_on("gate"));
        assert!(after.queue.is_empty());
    }
}

#[test]
fn incompatible_creation_records_and_bad_parent_graphs_fail_before_staging() {
    let (world, before) = sample();
    let mut block = EntitySnapshot::capture(&world, &before, "testgame", 1, 2).unwrap();
    assert!(block.runtime_entities(&world, "another").is_err());
    let different = counters(["one", "different"]);
    assert!(block.runtime_entities(&different, "testgame").is_err());
    block.entities[0].parent = Some(link(1));
    for id in [0, 1, 2] {
        block.entities[1].parent = Some(link(id));
        assert!(block.runtime_entities(&world, "testgame").is_err());
    }
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_station_trigger_keeps_one_delayed_autosave_after_restore() {
    use super::super::triggers::{Autosave, Request};
    let path = source_assets::install::discover()
        .unwrap()
        .join("hl2/maps/d1_trainstation_06.bsp");
    let entities = source_assets::bsp::read_entities(&path).unwrap();
    let find = |id| {
        entities
            .iter()
            .find(|e| e.get("hammerid") == Some(id))
            .unwrap()
            .clone()
    };
    // Isolate the installed trigger and destination. The trigger stops the
    // siren immediately and requests a save later on the same output.
    let world = World {
        name: "d1_trainstation_06".into(),
        entities: vec![find("621216"), find("683404")],
        ..Default::default()
    };
    let mut before = Scene::new(&world);
    before.fire(0, "OnTrigger", usize::MAX);
    before.time = 0.045;
    before.deliver_due(&world, Vec3::ZERO);
    assert_eq!(before.queue.len(), 1);
    let saved = EntitySnapshot::capture(&world, &before, "hl2", 3, 2).unwrap();
    let data = serde_json::to_vec(&saved).unwrap();
    let block: EntitySnapshot = serde_json::from_slice(&data).unwrap();
    let mut after = Scene::new(&world);
    after.time = 20.;
    block
        .restore_into(&world, &mut after, "hl2", &[0, 1])
        .unwrap();
    after.fire(0, "OnTrigger", usize::MAX);
    assert_eq!(after.queue.len(), 1);
    let pending = &after.queue[0];
    assert_eq!((pending.caller, pending.activator), (0, usize::MAX));
    assert!(pending.input.eq_ignore_ascii_case("Save"));
    assert!((pending.due - 20.055).abs() < 1e-6);
    assert_eq!(after.targets(&world, pending), [1]);
    // Exercise the decision separately. Live Save input dispatch needs a writer.
    let autosave = Autosave::from_entity(&world.entities[1]).unwrap();
    assert_eq!(
        autosave.save(),
        Request::Save {
            new_level_unit: false
        }
    );
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_restored_autos_repeat_only_surviving_spawn_actions() {
    let maps = source_assets::install::discover().unwrap().join("hl2/maps");
    for (name, removed) in [("d1_town_02", false), ("d1_town_02a", true)] {
        let entities =
            source_assets::bsp::read_entities(&maps.join(format!("{name}.bsp"))).unwrap();
        let auto = entities
            .into_iter()
            .find(|e| e.get("hammerid") == Some("2026776"))
            .unwrap();
        let world = World {
            name: name.into(),
            entities: vec![auto],
            ..Default::default()
        };
        let mut before = Scene::new(&world);
        before.think_logic_autos_now(&world);
        assert_eq!(before.queue.len(), if removed { 2 } else { 5 });
        before.time = 1.;
        before.deliver_due(&world, Vec3::ZERO);
        assert!(before.queue.is_empty());
        let saved = EntitySnapshot::capture(&world, &before, "hl2", 67, 1).unwrap();
        let mut after = Scene::new(&world);
        saved.restore_into(&world, &mut after, "hl2", &[0]).unwrap();
        assert_eq!(after.states[0].killed, removed);
        after.think_logic_autos_now(&world);
        if removed {
            assert!(after.queue.is_empty());
        } else {
            let mut fired: Vec<_> = after.queue.iter().map(|p| p.input.to_lowercase()).collect();
            fired.sort_unstable();
            assert_eq!(fired, ["turnoff", "turnon"]);
        }
    }
}

#[test]
fn invalid_offsets_or_pending_inputs_leave_queue_globals_and_poses_alone() {
    let (world, before) = sample();
    let mut block = EntitySnapshot::capture(&world, &before, "testgame", 1, 2).unwrap();
    let mut after = Scene::new(&world);
    after.send(1, "SetValue", "86");
    let unchanged = |scene: &Scene| {
        assert_eq!(scene.queue.len(), 1);
        assert_eq!(scene.queue[0].parameter, "86");
        assert_eq!(scene.states[0].origin, Vec3::ZERO);
        assert_eq!(scene.states[0].value, 0.);
        assert!(!scene.globals.is_on("door"));
    };
    let mut bad = link(0);
    bad.rotation = Quat::from_xyzw(0., 0., 0., 0.);
    block.entities[1].parent = Some(bad);
    assert!(block
        .restore_into(&world, &mut after, "testgame", &[0, 1])
        .is_err());
    unchanged(&after);
    block.entities[1].parent = None;
    block.io.inputs[0].activator = super::super::Participant::Entity(2);
    assert!(block
        .restore_into(&world, &mut after, "testgame", &[0, 1])
        .is_err());
    unchanged(&after);
}
