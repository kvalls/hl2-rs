//! The idles of characters that stand without the AI runtime.
use super::*;
use modkit_core::{
    animation::{Clip, Rig, Sequence},
    ModelInstance,
};

/// d1_trainstation_01's intro G-Man (a cycler_actor) has three idles of equal weight and changes
/// between them; an actor posed with another sequence keeps it, and so does a citizen, whose
/// idles are the AI runtime's.
#[test]
fn a_standing_character_changes_its_idle_every_wait() {
    let idles = ["idle_subtle", "idle", "b_idle01"];
    let clip = || Clip {
        layer: Default::default(),
        events: Vec::new(),
        fps: 30.,
        looping: true,
        frames: vec![vec![]; 31],
    };
    let instance = |id: usize| ModelInstance {
        background: false,
        model: "actor.mdl".into(),
        origin: Vec3::ZERO,
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "cycler_actor".into(),
        solid: true,
        solid_mode: None,
        entity: Some(id),
        ..Default::default()
    };
    let world = World {
        entities: vec![
            entity("cycler_actor", "gman", &[]),
            entity("cycler_actor", "posed", &[("DefaultAnim", "sit")]),
            entity("npc_citizen", "citizen", &[]),
        ],
        model_instances: vec![instance(0), instance(1), instance(2)],
        rigs: BTreeMap::from([(
            "actor.mdl#0".into(),
            Rig {
                clips: idles
                    .into_iter()
                    .chain(["sit"])
                    .map(|name| (name.into(), clip()))
                    .collect(),
                sequences: (idles.into_iter().zip(0..))
                    .map(|(name, index)| Sequence::new(name, "ACT_IDLE", 1, index))
                    .collect(),
                ..Default::default()
            },
        )]),
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let first = [0, 1, 2].map(|id| scene.states[id].animation.clone());
    let mut seen = BTreeSet::new();
    for tick in 0..336 * 40 {
        scene.tick(&world, Vec3::ZERO, 0.015);
        if tick < 335 {
            assert_eq!(scene.states[0].animation, first[0]);
        }
        seen.insert(scene.states[0].animation.clone());
    }
    assert_eq!(seen, idles.map(String::from).into());
    assert_eq!(scene.states[1].animation, "sit");
    assert_eq!(scene.states[2].animation, first[2]);
}
