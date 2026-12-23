//! A full-body press of a button, for a `scripted_sequence` (`m_iszPlay`): the game has the
//! movement only as a gesture over another animation, so it is laid over a standing idle, on
//! a map with added space or with a sequence that asks for it. A map with added space gets it
//! before any sequence does, as one may come with a live reload.

use glam::Vec3;
use modkit_core::World;
use modkit_core::animation::{Clip, ClipLayer, Rig};
use modkit_core::world_extension::ModelClips;
use std::collections::BTreeSet;

/// What a map file names in `m_iszPlay`.
const PRESS: &str = "hl2rs_press";
const SOURCE: &str = "models/humans/group01/male_07.mdl";
const IDLE: &str = "idle_subtle";
const GESTURE: &str = "gesturebutton";

/// Gives the people among the map's characters the animation.
pub(crate) fn grant(world: &mut World, models: &dyn ModelClips) {
    let asked = |key| move |e: &modkit_core::Entity| e.get(key).is_some_and(|v| v == PRESS);
    if world.nav.is_empty() && !world.entities.iter().any(asked("m_iszPlay")) {
        return;
    }
    let wanted = BTreeSet::from([IDLE.to_owned(), GESTURE.to_owned()]);
    let found = (models.clips(SOURCE, &wanted)).and_then(|rig| Some((laid(&rig)?, rig)));
    let Some((clip, source)) = found else {
        let line = format!("button press: no {GESTURE} over {IDLE} in {SOURCE}");
        world.warnings.push(line);
        return;
    };
    for (_, rig) in crate::people::rigs(world) {
        match crate::people::retargeted(&clip, &source.bones, &rig.bones, Vec3::ZERO) {
            Some(own) => {
                rig.clips.insert(PRESS.to_owned(), own);
            }
            None => continue,
        }
    }
}

/// The gesture over the idle's first frame, frame by frame.
fn laid(source: &Rig) -> Option<Clip> {
    let gesture = source.clips.get(GESTURE)?;
    let last = gesture.frames.len().checked_sub(1).filter(|&n| n > 0)?;
    let base = source.local_pose(IDLE, 0.);
    let frame = |n: usize| {
        let mut pose = base.clone();
        let cycle = n as f32 / last as f32;
        source.accumulate_pose(&mut pose, GESTURE, cycle, 1.).ok()?;
        Some(pose)
    };
    Some(Clip {
        events: Vec::new(),
        fps: gesture.fps,
        looping: false,
        frames: (0..=last).map(frame).collect::<Option<_>>()?,
        layer: ClipLayer::default(),
    })
}
