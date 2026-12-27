use super::*;

#[test]
fn removing_a_prop_removes_its_monitor_and_nested_attachments() {
    let named = |class: &str, name: &str, parent: &str| Entity {
        properties: vec![
            ("classname".into(), class.into()),
            ("targetname".into(), name.into()),
            ("parentname".into(), parent.into()),
        ],
    };
    let world = World {
        entities: vec![
            named("func_brush", "overlay", "screen"),
            named("func_monitor", "screen", "tv"),
            named("prop_physics", "tv", ""),
            named("func_monitor", "other_screen", ""),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.states[2].origin = Vec3::new(20., 30., 40.);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[1].origin, scene.states[2].origin);
    assert_eq!(scene.states[0].origin, scene.states[2].origin);
    scene.send(2, "Kill", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.states[..3].iter().all(|s| s.killed && !s.visible));
    assert!(!scene.states[3].killed);
}
#[test]
fn sequences_finish_at_the_last_visible_cycle_like_studio_frame_advance() {
    let clip = |frames: usize, fps: f32, looping: bool| modkit_core::animation::Clip {
        events: Vec::new(),
        fps,
        looping,
        frames: vec![Vec::new(); frames],
        layer: modkit_core::animation::ClipLayer {
            fade_out: 0.2,
            ..Default::default()
        },
    };
    // shootSMG1s (5 frames at 30 fps, 0.133 s): finished at the first advance.
    assert!((sequence_finish(&clip(5, 30., false)) - 0.001).abs() < 1e-6);
    // reload (66 frames at 30 fps, 2.167 s): 0.2 s before the end.
    assert!((sequence_finish(&clip(66, 30., false)) - (65. / 30. - 0.2)).abs() < 1e-5);
    // Looping sequences finish when they wrap.
    assert!((sequence_finish(&clip(66, 30., true)) - 65. / 30.).abs() < 1e-5);
}
#[test]
fn runtime_entities_append_after_map_entities() {
    // Synthetic: one map entity, then a spawned cop.
    let mut world = World {
        entities: vec![Entity {
            properties: vec![("classname".into(), "info_target".into())],
        }],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let id = scene.spawn_entity(
        &mut world,
        Entity {
            properties: vec![
                ("classname".into(), "npc_metropolice".into()),
                ("origin".into(), "10 20 30".into()),
            ],
        },
    );
    assert_eq!(id, 1);
    assert_eq!(scene.states.len(), 2);
    assert_eq!(scene.states[id].origin, Vec3::new(10., 20., 30.));
    assert!(scene.states[id].visible);
    assert_eq!(scene.states[id].animation, "idle_baton");
    assert_eq!(scene.entity(&world, id).unwrap().class(), "npc_metropolice");
    assert_eq!(scene.entity(&world, 0).unwrap().class(), "info_target");
    assert!(scene.entity(&world, 2).is_none());
    // Runtime loops (I/O queue, heads, look targets, physics poses) tolerate the
    // spawned id: tick a while with the player nearby and an input sent to it.
    let mut physics = crate::physics::Physics::new(&world);
    scene.send(id, "Kill", "");
    for _ in 0..40 {
        scene.tick(&world, Vec3::new(40., 20., 30.), 0.015);
        for (index, state) in scene.states.iter().enumerate() {
            physics.set_entity(index, state.origin, state.rotation, state.collides());
        }
    }
    assert!(scene.states[id].killed);
}
#[test]
fn render_mode_and_zero_alpha_hide_entities_across_enable_and_toggle() {
    let ent = |class: &str, props: &[(&str, &str)]| Entity {
        properties: std::iter::once(("classname", class))
            .chain(props.iter().copied())
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
    };
    let world = World {
        entities: vec![
            ent(
                "func_illusionary",
                &[("rendermode", "1"), ("renderamt", "0"), ("renderfx", "0")],
            ),
            ent("func_illusionary", &[("rendermode", "6")]),
            ent("func_illusionary", &[("rendermode", "10")]),
            ent(
                "func_illusionary",
                &[("rendermode", "0"), ("renderamt", "0")],
            ),
            ent(
                "func_illusionary",
                &[("rendermode", "1"), ("renderamt", "128")],
            ),
            ent(
                "func_illusionary",
                &[("rendermode", "1"), ("renderamt", "0"), ("renderfx", "2")],
            ),
            ent(
                "func_brush",
                &[("rendermode", "10"), ("StartDisabled", "1")],
            ),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    assert!(!scene.states[0].visible);
    assert!(!scene.states[1].visible);
    assert!(!scene.states[2].visible);
    assert!(scene.states[3].visible);
    assert!(scene.states[4].visible);
    assert!(scene.states[5].visible);
    assert!(!scene.states[6].visible);

    scene.send(6, "Enable", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.states[6].enabled && !scene.states[6].visible);

    scene.send(6, "Toggle", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(!scene.states[6].enabled && !scene.states[6].visible);

    scene.send(6, "Toggle", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!(scene.states[6].enabled && !scene.states[6].visible);
}

/// CLogicRelay::Think: OnSpawn once, 0.01 s after the relay comes to be.
#[test]
fn a_relay_fires_on_spawn_when_it_comes_to_be() {
    let marks = |output: &str| ("OnSpawn", format!("{output},Kill,,0,-1"));
    let relay = |name: &str, mark: &str, more: &[(&str, &str)]| {
        let (key, value) = marks(mark);
        let mut keys = vec![(key, value.as_str())];
        keys.extend(more);
        entity("logic_relay", name, &keys)
    };
    let world = World {
        entities: vec![
            entity("info_target", "a", &[]),
            entity("info_target", "b", &[]),
            entity("info_target", "c", &[]),
            relay("placed", "a", &[("StartDisabled", "1")]),
            relay("once", "b", &[("spawnflags", "1")]),
            relay("stored", "c", &[]),
            entity("point_template", "maker", &[("Template01", "stored")]),
            entity("logic_relay", "plain", &[("spawnflags", "1")]),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    scene.send(3, "CancelPending", "");
    for _ in 0..3 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    let gone = |scene: &Scene| scene.states.iter().map(|s| s.killed).collect::<Vec<_>>();
    // A disabled relay fires too; one that fires once is removed; a template's waits.
    assert_eq!(
        gone(&scene),
        [true, true, false, false, true, true, false, false]
    );
    scene.send(6, "ForceSpawn", "");
    for _ in 0..3 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert!(scene.states[2].killed && !scene.states[5].killed);
}

#[test]
fn point_template_force_spawn_restores_parentname() {
    let world = World {
        entities: vec![
            entity(
                "point_template",
                "maker",
                &[
                    ("Template01", "sibling_parent"),
                    ("Template02", "sibling_child"),
                ],
            ),
            entity("func_brush", "sibling_parent", &[("origin", "10 0 0")]),
            entity(
                "info_target",
                "sibling_child",
                &[("origin", "20 5 0"), ("parentname", "sibling_parent")],
            ),
            entity("func_brush", "live_parent", &[("origin", "0 100 0")]),
            entity(
                "point_template",
                "maker2",
                &[("Template01", "attached_to_live")],
            ),
            entity(
                "info_target",
                "attached_to_live",
                &[("origin", "0 110 0"), ("parentname", "live_parent")],
            ),
        ],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    assert!(scene.states[2].parent.is_none());
    assert!(scene.states[5].parent.is_none());
    scene.send(0, "ForceSpawn", "");
    scene.send(4, "ForceSpawn", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[2].parent.as_ref().map(|p| p.entity), Some(1));
    assert_eq!(scene.states[5].parent.as_ref().map(|p| p.entity), Some(3));
    scene.states[1].origin = Vec3::new(110., 0., 0.);
    scene.states[3].origin = Vec3::new(0., 200., 0.);
    scene.tick(&world, Vec3::ZERO, 0.015);
    assert!((scene.states[2].origin - Vec3::new(120., 5., 0.)).length() < 1e-4);
    assert!((scene.states[5].origin - Vec3::new(0., 210., 0.)).length() < 1e-4);
}
