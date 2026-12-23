//! The characters of a map whose models can take another's animations.

use glam::Vec3;
use modkit_core::World;
use modkit_core::animation::{Bone, Clip, Pose, Rig};

/// People, whose skeletons the animation is made for.
const PEOPLE: [&str; 12] = [
    "npc_alyx",
    "npc_barney",
    "npc_breen",
    "npc_citizen",
    "npc_combine_s",
    "npc_eli",
    "npc_fisherman",
    "npc_gman",
    "npc_kleiner",
    "npc_metropolice",
    "npc_monk",
    "npc_mossman",
];

/// The people among the map's characters, each with the key of its rig.
pub(crate) fn instances(world: &World) -> Vec<(usize, String)> {
    (world.model_instances.iter())
        .filter_map(|i| Some((i.entity?, i.asset_key())))
        .filter(|(e, _)| PEOPLE.contains(&world.entities[*e].class()))
        .collect()
}

/// The rigs of the map's people, each once.
pub(crate) fn rigs(world: &mut World) -> impl Iterator<Item = (&String, &mut Rig)> {
    let keys: std::collections::BTreeSet<String> =
        instances(world).into_iter().map(|(_, key)| key).collect();
    world
        .rigs
        .iter_mut()
        .filter(move |(k, _)| keys.contains(*k))
}

/// The clip on another skeleton: each bone turns as the source's of the same name does, and
/// keeps its own length, so no body takes the source's proportions; the hips move as they do
/// there, moved by `lean`. None for a body without the hips and hands of the source's.
pub(crate) fn retargeted(clip: &Clip, from: &[Bone], to: &[Bone], lean: Vec3) -> Option<Clip> {
    let same = |name: &str| from.iter().position(|b| b.name.eq_ignore_ascii_case(name));
    let places: Vec<Option<usize>> = to.iter().map(|b| same(&b.name)).collect();
    let has = |part: &str| {
        to.iter()
            .zip(&places)
            .any(|(b, place)| place.is_some() && b.name.ends_with(part))
    };
    if !["Bip01_Pelvis", "Bip01_L_Hand", "Bip01_R_Hand"]
        .iter()
        .all(|part| has(part))
    {
        return None;
    }
    let pose = |frame: &Vec<Pose>| {
        let bones = to.iter().zip(&places);
        bones
            .map(|(bone, place)| match place.and_then(|p| frame.get(p)) {
                Some(theirs) => Pose {
                    position: match bone.name.ends_with("Bip01_Pelvis") {
                        true => theirs.position + lean,
                        false => bone.bind.position,
                    },
                    rotation: theirs.rotation,
                },
                None => bone.bind.clone(),
            })
            .collect()
    };
    Some(Clip {
        frames: clip.frames.iter().map(pose).collect(),
        ..clip.clone()
    })
}
