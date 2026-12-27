//! How people climb the ladders that map files build: with the game's own ladder animation,
//! borrowed for characters whose models do not include it. Only on a map with such ladders.

use crate::links::CLIMBER;
use crate::people::retargeted;
use glam::Vec3;
use modkit_core::World;
use modkit_core::animation::{Clip, ClipLayer, Rig};
use modkit_core::world_extension::{ModelClips, NavClimber};
use std::collections::BTreeSet;

/// Alyx's scripted climb (`ep2_outland` ladder work): it waits, climbs, then steps off.
const SOURCE: &str = "models/alyx_animations.mdl";
const SEQUENCE: &str = "ladderwork_climb";
/// The part of it that is climbing and nothing else, of its whole.
const CLIMBING: (f32, f32) = (0.25, 0.5);
const UP: &str = "hl2rs_ladder_up";
const DOWN: &str = "hl2rs_ladder_down";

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
    let people = crate::people::instances(world);
    for (entity, key) in people {
        let Some(rig) = world.rigs.get_mut(&key) else {
            continue;
        };
        let Some(up) = retargeted(&clip, &source.bones, &rig.bones, Vec3::X * CLIMBER) else {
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

#[cfg(test)]
mod tests;
