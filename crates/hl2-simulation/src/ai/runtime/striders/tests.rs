use super::super::helicopters::tests::{entity, Rig};
use super::*;
use crate::ai::strider::{posture::MAX_HEIGHT, CLASS};
use modkit_core::animation::{Clip, ClipEvent, ClipLayer, Rig as Skeleton, Sequence};
use modkit_core::{Brush, ModelInstance};

fn corner(name: &str, target: &str, origin: &str, passed: &str) -> modkit_core::Entity {
    entity(&[
        ("classname", "path_corner"),
        ("targetname", name),
        ("target", target),
        ("origin", origin),
        ("OnPass", passed),
    ])
}

/// d1_trainstation_02's strider, on a shorter way: its script names the first corner, the last
/// one removes it.
fn street() -> World {
    World {
        entities: vec![
            entity(&[
                ("classname", CLASS),
                ("targetname", "strider"),
                ("origin", "0 0 300"),
            ]),
            corner("p1", "p2", "50 0 453", ""),
            corner("p2", "p3", "500 0 453", ""),
            corner("p3", "", "500 600 453", "strider,Kill,,0,-1"),
            entity(&[
                ("classname", "aiscripted_schedule"),
                ("targetname", "walk"),
                ("m_iszEntity", "strider"),
                ("schedule", "4"),
                ("goalent", "p1"),
            ]),
        ],
        brushes: vec![Brush::cuboid(
            Vec3::new(-900., -900., -100.),
            Vec3::new(1900., 1900., 0.),
            1,
        )],
        ..Default::default()
    }
}

/// It walks at its height over the ground, not at the corners' height.
#[test]
fn a_script_sends_it_down_the_street_and_the_last_corner_takes_it_away() {
    let mut r = Rig::new(street());
    let id = r.named("strider");
    r.run(1., |_| {});
    let at = r.scene.states[id].origin;
    assert!((at - Vec3::Z * MAX_HEIGHT).length() < 1., "{at}");
    r.scene.send(r.named("walk"), "StartSchedule", "");
    r.run(5., |_| {});
    let at = r.scene.states[id].origin;
    // A second to pick up speed, then four at 101 units.
    assert!((at.x - 455.).abs() < 25. && at.y.abs() < 1., "{at}");
    assert!((at.z - MAX_HEIGHT).abs() < 1., "{at}");
    r.run(4., |_| {});
    let turned = r.scene.states[id].rotation * Vec3::X;
    assert!(turned.y > 0.99, "{turned}");
    r.run(4., |_| {});
    assert!(r.scene.states[id].killed);
}

fn with_flyer() -> Rig {
    let mut world = street();
    world.entities.push(entity(&[
        ("classname", "npc_cscanner"),
        ("targetname", "zippy"),
        ("origin", "250 0 490"),
    ]));
    Rig::new(world)
}

#[test]
fn a_corpse_neither_blocks_the_path_nor_keeps_walking() {
    let mut r = with_flyer();
    let (id, other) = (r.named("strider"), r.named("zippy"));
    r.scene.send(r.named("walk"), "StartSchedule", "");
    for _ in 0..150 {
        r.run(0.015, |_| {});
        if r.scene.states[id].origin.x > 0. {
            break;
        }
    }
    let at = r.scene.states[id].origin;
    assert!(at.x > 0.);
    let stage = Stage {
        world: &r.world,
        physics: &r.physics,
        player: r.player,
    };
    r.scene.states[other].origin = at + Vec3::X * 50.;
    let clear = |scene: &Scene| stage.clear(scene, &r.ai.actors, (at, at + Vec3::X));
    assert!(clear(&r.scene).is_finite());
    r.scene.states[other].corpse = true;
    assert_eq!(clear(&r.scene), f32::INFINITY);

    r.scene.states[id].corpse = true;
    let before = r.scene.parts.striders.walkers[&id].next_think;
    r.run(0.4, |_| {});
    assert_eq!(r.scene.states[id].origin, at);
    assert_eq!(r.scene.parts.striders.walkers[&id].next_think, before);
}

/// d1_trainstation_02's other scanner crosses its way now and then.
#[test]
fn it_stands_before_a_flyer_in_its_way_and_goes_on_later() {
    let mut r = with_flyer();
    let (id, other) = (r.named("strider"), r.named("zippy"));
    r.scene.send(r.named("walk"), "StartSchedule", "");
    let mut after = |seconds: f64, y: f32| {
        for _ in 0..(seconds / 0.015) as usize {
            r.scene.states[other].origin = Vec3::new(250., y, MAX_HEIGHT);
            r.run(0.015, |_| {});
        }
        r.scene.states[id].origin.x
    };
    // Its box and the scanner's touch 46 units off.
    let stands = after(4.5, 0.);
    assert!((stands - 204.).abs() < 2., "{stands}");
    // It looks for its way a second after it was stopped.
    assert_eq!(after(0.3, 300.), stands);
    let on = after(2., 300.);
    assert!(on > stands + 40., "{on}");
}

/// What follows it, like its escort scanner, keeps 64 units over its eyes: level with its body.
#[test]
fn its_eyes_hang_under_its_body() {
    let over = crate::ai_hull::eye_height(CLASS) + 64.;
    assert!((5. ..15.).contains(&over), "{over}");
}

/// A walk of two seconds a round, in which two feet come down.
fn legs() -> Skeleton {
    let foot = |cycle, id| ClipEvent {
        cycle,
        id,
        flags: 0,
        name: String::new(),
        options: String::new(),
    };
    let walk = Clip {
        events: vec![foot(0.25, 1), foot(0.75, 2)],
        fps: 10.,
        looping: true,
        frames: vec![vec![]; 21],
        layer: ClipLayer::default(),
    };
    Skeleton {
        view_bounds: (Vec3::ZERO, Vec3::ZERO),
        bones: vec![],
        clips: [("walk".to_owned(), walk)].into(),
        sequences: vec![Sequence::new("walk", "ACT_WALK", 1, 1)],
        warnings: vec![],
        pose_parameters: vec![],
        autoplay: vec![],
        attachments: vec![],
        activities: Default::default(),
        nodes: Default::default(),
        hitboxes: vec![],
        bone_surfaces: vec![],
    }
}

fn walking_rig() -> Rig {
    let model = "models/combine_strider.mdl";
    let mut world = street();
    world.entities[0]
        .properties
        .push(("model".into(), model.into()));
    world.model_instances.push(ModelInstance {
        background: false,
        model: model.into(),
        origin: Vec3::Z * 300.,
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: CLASS.into(),
        solid: false,
        solid_mode: None,
        entity: Some(0),
        look: String::new(),
    });
    let key = world.model_instances[0].asset_key();
    world.rigs.insert(key, legs());
    let mut r = Rig::new(world);
    r.scene.send(r.named("walk"), "StartSchedule", "");
    r
}

#[test]
fn showing_an_actor_does_not_emit_hidden_animation_events() {
    let mut r = walking_rig();
    let id = r.named("strider");
    // Hide immediately after a known footfall. A full hidden loop must
    // not replay both missed steps when visibility returns.
    let heard_step = |r: &Rig| r.heard.iter().any(|s| s.name == "NPC_Strider.Footstep");
    for _ in 0..200 {
        r.run(0.015, |_| {});
        if heard_step(&r) {
            break;
        }
    }
    assert!(heard_step(&r));
    assert_eq!(r.scene.states[id].animation, "walk");
    r.scene.states[id].visible = false;
    r.run(2.1, |_| {});
    r.scene.states[id].visible = true;
    r.heard.clear();
    r.run(0.015, |_| {});
    assert!(!heard_step(&r));
    r.run(1.1, |_| {});
    assert!(heard_step(&r));
}

/// Its feet come down in every round of the walk, not in the first alone.
#[test]
fn every_round_of_its_walk_is_heard() {
    let mut r = walking_rig();
    let mut steps = Vec::new();
    r.run(8., |r| {
        let step = |s: &&SoundRequest| s.name == "NPC_Strider.Footstep";
        if r.heard.iter().filter(step).count() > steps.len() {
            steps.push(r.scene.time);
        }
    });
    let apart = |w: &[f64]| (w[1] - w[0] - 1.).abs() < 0.02;
    assert!(steps.len() > 6 && steps.windows(2).all(apart), "{steps:?}");
}
