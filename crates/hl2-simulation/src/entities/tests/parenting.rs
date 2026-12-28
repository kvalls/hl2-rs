use super::*;

#[test]
fn props_parent_to_entities_and_follow_animated_attachments() {
    use modkit_core::{
        animation::{Attachment, Bone, Pose, Rig},
        ModelInstance,
    };
    let w = World {
        entities: vec![
            entity("npc_barney", "barney", &[("origin", "100 0 0")]),
            entity(
                "prop_dynamic",
                "helmet",
                &[("origin", "100 0 50"), ("parentname", "barney")],
            ),
            entity(
                "prop_dynamic",
                "plate",
                &[("origin", "0 0 0"), ("StartDisabled", "1")],
            ),
        ],
        model_instances: vec![ModelInstance {
            background: false,
            model: "barney.mdl".into(),
            origin: Vec3::new(100., 0., 0.),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_barney".into(),
            solid: false,
            solid_mode: None,
            entity: Some(0),
            ..Default::default()
        }],
        rigs: BTreeMap::from([(
            "barney.mdl#0".into(),
            Rig {
                bones: vec![Bone {
                    name: "root".into(),
                    parent: None,
                    bind: Pose {
                        position: Vec3::ZERO,
                        rotation: Quat::IDENTITY,
                    },
                    inverse_bind: Mat4::IDENTITY,
                }],
                attachments: vec![Attachment {
                    name: "helmet_attachment".into(),
                    bone: 0,
                    local: Mat4::from_translation(Vec3::new(2., 0., 64.)),
                }],
                ..Default::default()
            },
        )]),
        ..Default::default()
    };
    let mut scene = Scene::new(&w);
    // Map-spawn parentname keeps the authored world offset; StartDisabled hides props.
    assert_eq!(scene.states[1].parent.as_ref().map(|p| p.entity), Some(0));
    assert!(!scene.states[2].visible);
    scene.states[0].origin = Vec3::new(110., 0., 0.);
    scene.tick(&w, Vec3::ZERO, 0.015);
    assert!(scene.states[1]
        .origin
        .abs_diff_eq(Vec3::new(110., 0., 50.), 1e-4));
    // SetParent then SetParentAttachment snaps onto the attachment (logic_barney_init).
    scene.send(2, "SetParent", "barney");
    scene.send(2, "SetParentAttachment", "helmet_attachment");
    scene.tick(&w, Vec3::ZERO, 0.015);
    let parent = scene.states[2].parent.clone().unwrap();
    assert_eq!(parent.attachment.as_deref(), Some("helmet_attachment"));
    assert!(scene.states[2]
        .origin
        .abs_diff_eq(Vec3::new(112., 0., 64.), 1e-4));
    // A host that draws him elsewhere, his head raised, finds the helmet on that skeleton.
    let rig = &w.rigs["barney.mdl#0"];
    let raised = [Mat4::from_translation(Vec3::new(0., 0., 5.))];
    let root = (Vec3::new(100., 7., 0.), Quat::IDENTITY);
    let (at, _) = scene.hung_pose(2, (rig, 1.), root, &raised).unwrap();
    assert!(at.abs_diff_eq(Vec3::new(102., 7., 69.), 1e-4), "{at}");
    assert!(scene.hung_pose(1, (rig, 1.), root, &raised).is_none());
    // He walks after the scene's tick: the helmet is on his head in the same tick.
    let key = crate::npc::GoalKey {
        scene: 0,
        event: 0,
        actor: 0,
    };
    scene.movement_ready.insert(key, Default::default());
    scene.apply_movement(key, Vec3::new(120., 0., 0.), 0., None, false);
    scene.follow_walkers(&w);
    assert!(scene.states[2]
        .origin
        .abs_diff_eq(Vec3::new(122., 0., 64.), 1e-4));
    scene.apply_movement(key, Vec3::new(110., 0., 0.), 0., None, false);
    scene.follow_walkers(&w);
    // The child follows the parent's rotation and position.
    scene.states[0].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    scene.tick(&w, Vec3::ZERO, 0.015);
    assert!(scene.states[2]
        .origin
        .abs_diff_eq(Vec3::new(110., 2., 64.), 1e-4));
    assert!(scene.states[2]
        .rotation
        .abs_diff_eq(scene.states[0].rotation, 1e-5));
    // TurnOn/TurnOff toggle drawing; ClearParent keeps the last world pose.
    scene.send(2, "TurnOn", "");
    scene.send(2, "ClearParent", "");
    scene.tick(&w, Vec3::ZERO, 0.015);
    assert!(scene.states[2].visible && scene.states[2].parent.is_none());
    scene.states[0].origin = Vec3::ZERO;
    scene.tick(&w, Vec3::ZERO, 0.015);
    assert!(scene.states[2]
        .origin
        .abs_diff_eq(Vec3::new(110., 2., 64.), 1e-4));
    // An unknown attachment is reported and leaves the parent unchanged.
    scene.send(1, "SetParentAttachment", "missing");
    scene.tick(&w, Vec3::ZERO, 0.015);
    assert_eq!(scene.states[1].parent.as_ref().unwrap().attachment, None);
    assert!(scene
        .diagnostics
        .unsupported
        .keys()
        .any(|k| k.contains("missing-attachment")));
}

#[test]
fn what_hangs_on_a_door_that_starts_open_opens_with_it() {
    // d1_trainstation_01's razor_train_gate_2 and its fence, both placed closed in the map.
    let entity = |class: &str, more: &[(&str, &str)]| Entity {
        properties: ([("classname", class)].iter().chain(more))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    };
    let gate = |flags| {
        let gate = [
            ("targetname", "gate"),
            ("origin", "100 0 0"),
            ("movedir", "0 180 0"),
            ("lip", "-50"),
            ("spawnflags", flags),
        ];
        let fence = [("origin", "120 0 0"), ("parentname", "gate")];
        World {
            entities: vec![entity("func_door", &gate), entity("prop_dynamic", &fence)],
            ..Default::default()
        }
    };
    let world = gate("1");
    let mut scene = Scene::new(&world);
    let travel = scene.states[0].origin.x - 100.;
    assert!(travel < -40., "{travel}");
    assert!((scene.states[1].origin.x - 120. - travel).abs() < 0.01);
    // Closed, the fence is where the map has it.
    scene.states[0].origin = scene.states[0].base_origin;
    scene.follow_parents(&world);
    assert!((scene.states[1].origin.x - 120.).abs() < 0.01);
    let shut = Scene::new(&gate("0"));
    assert_eq!(shut.states[1].origin.x, 120.);
}

/// CDynamicProp shows itself on Enable as on TurnOn: the lightning of ep1_background02, which a
/// timer switches on and, 2 s later, off.
#[test]
fn a_timer_shows_and_hides_a_dynamic_prop() {
    for class in ["prop_dynamic", "prop_dynamic_override"] {
        let world = World {
            entities: vec![
                entity(class, "arcs", &[("StartDisabled", "1")]),
                entity(
                    "logic_timer",
                    "loop",
                    &[
                        ("RefireTime", "3"),
                        ("OnTimer", "arcs,Enable,,0,-1"),
                        ("OnTimer", "arcs,Disable,,2,-1"),
                    ],
                ),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let mut shown_at = |seconds: f64| {
            while scene.time < seconds {
                scene.tick(&world, Vec3::ZERO, 0.015);
            }
            scene.states[0].visible
        };
        assert!(!shown_at(2.9), "{class} starts hidden");
        assert!(shown_at(3.1), "{class} is shown by the timer");
        assert!(shown_at(4.9), "{class} stays");
        assert!(!shown_at(5.1), "{class} is hidden again");
        assert!(shown_at(6.1), "{class} comes back");
    }
}
