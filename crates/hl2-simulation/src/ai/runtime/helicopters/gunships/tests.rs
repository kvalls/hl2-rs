use super::super::tests::{entity, track, Rig};
use super::*;
use crate::ai::gunship::CLASS;
use crate::projectiles::EffectKind;
use modkit_core::Brush;

/// d1_trainstation_04's fly-by, on a shorter way: it flies along the path to its target, whose
/// OnPass takes it away. 500 units up, it raises dust from the ground.
#[test]
fn it_flies_along_the_path_to_its_target_and_the_last_node_takes_it_away() {
    let mut r = Rig::new(World {
        entities: vec![
            entity(&[
                ("classname", CLASS),
                ("targetname", "gunship"),
                ("target", "p3"),
                ("origin", "-3000 0 1000"),
            ]),
            track("p1", "p2", "-2000 0 1000", ""),
            track("p2", "p3", "1000 0 1000", ""),
            track("p3", "", "6000 0 1000", "gunship,Kill,,0,-1"),
        ],
        brushes: vec![Brush::cuboid(
            Vec3::new(-9000., -900., 400.),
            Vec3::new(9000., 900., 500.),
            1,
        )],
        ..Default::default()
    });
    let id = r.named("gunship");
    r.run(6., |_| {});
    let at = r.scene.states[id].origin;
    assert!(at.x > -1500. && at.y.abs() < 300., "{at}");
    assert!((at.z - 1000.).abs() < 300., "{at}");
    let dust = |e: &&crate::projectiles::Effect| e.kind == EffectKind::RotorDust;
    let dust = r.scene.impact_effects.iter().find(dust).unwrap();
    assert!((dust.position.z - 500.).abs() < 1. && dust.magnitude > 0.9);
    let mut gone = None;
    r.run(20., |r| {
        gone = gone.or(r.scene.states[id].killed.then_some(r.scene.time));
    });
    assert!(gone.is_some(), "{}", r.scene.states[id].origin);
    let heard = |op: fn(&PatchOp) -> bool| {
        let mut rotor = r.heard.iter().filter(|s| s.name == ROTOR);
        rotor.any(|s| s.patch.as_ref().is_some_and(op))
    };
    assert!(heard(|op| matches!(op, PatchOp::Play { .. })));
    assert!(heard(|op| matches!(op, PatchOp::Destroy)));
}
