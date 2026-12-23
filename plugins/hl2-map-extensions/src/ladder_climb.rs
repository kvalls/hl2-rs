//! How people climb the ladders that map files build: with the game's own ladder animation,
//! borrowed for characters whose models do not include it. Only on a map with such ladders.

use crate::links::CLIMBER;
use glam::Vec3;
use modkit_core::World;
use modkit_core::animation::{Bone, Clip, ClipLayer, Pose, Rig};
use modkit_core::world_extension::{ModelClips, NavClimber};
use std::collections::BTreeSet;

/// Alyx's scripted climb (`ep2_outland` ladder work): it waits, climbs, then steps off.
const SOURCE: &str = "models/alyx_animations.mdl";
const SEQUENCE: &str = "ladderwork_climb";
/// The part of it that is climbing and nothing else, of its whole.
const CLIMBING: (f32, f32) = (0.25, 0.5);
const UP: &str = "hl2rs_ladder_up";
const DOWN: &str = "hl2rs_ladder_down";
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

/// Gives the people among the map's characters the ladder animation, on a map with added
/// ladders.
pub(crate) fn grant(world: &mut World, models: &dyn ModelClips) {
    if world.nav.ladders.is_empty() {
        return;
    }
    let wanted = BTreeSet::from([SEQUENCE.to_owned()]);
    let found = (models.clips(SOURCE, &wanted)).and_then(|rig| Some((climbing(&rig)?, rig)));
    let Some(((clip, speed), source)) = found else {
        let line = format!("ladder climbing: no {SEQUENCE} in {SOURCE}");
        world.warnings.push(line);
        return;
    };
    let people: Vec<(usize, String)> = (world.model_instances.iter())
        .filter_map(|i| Some((i.entity?, i.asset_key())))
        .filter(|(e, _)| PEOPLE.contains(&world.entities[*e].class()))
        .collect();
    for (entity, key) in people {
        let Some(rig) = world.rigs.get_mut(&key) else {
            continue;
        };
        let Some(up) = retargeted(&clip, &source.bones, &rig.bones) else {
            continue;
        };
        let mut down = up.clone();
        down.frames.reverse();
        rig.clips.insert(UP.to_owned(), up);
        rig.clips.insert(DOWN.to_owned(), down);
        world.nav.climbers.push(NavClimber {
            entity,
            up: UP.to_owned(),
            down: DOWN.to_owned(),
            speed,
        });
    }
}

/// The climbing part as a loop, and the speed it climbs at.
fn climbing(source: &Rig) -> Option<(Clip, f32)> {
    let clip = source.clips.get(SEQUENCE)?;
    let motion = clip.layer.root_motion.as_ref()?;
    let (from, to) = CLIMBING;
    let height = |cycle| Some(motion.movement(0., cycle).ok()?.position.z);
    let rise = height(to)? - height(from)?;
    let last = clip.frames.len().checked_sub(1)?;
    let frame = |cycle: f32| (cycle * last as f32).round() as usize;
    let frames = clip.frames.get(frame(from)..frame(to))?.to_vec();
    let seconds = frames.len() as f32 / clip.fps;
    (rise > 0. && seconds > 0.).then(|| {
        let looped = Clip {
            events: Vec::new(),
            fps: clip.fps,
            looping: true,
            frames,
            layer: ClipLayer::default(),
        };
        (looped, rise / seconds)
    })
}

/// The clip on another skeleton: each bone turns as the source's of the same name does, and
/// keeps its own length, so no body takes the source's proportions; the hips move as they do
/// there. None for a body without the hips and hands of the source's.
fn retargeted(clip: &Clip, from: &[Bone], to: &[Bone]) -> Option<Clip> {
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
                        // A climber is routed `CLIMBER` out from the ladder; the body leans back in.
                        true => theirs.position + Vec3::X * CLIMBER,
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

#[cfg(test)]
mod tests;
