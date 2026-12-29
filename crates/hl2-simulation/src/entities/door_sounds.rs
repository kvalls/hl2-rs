//! The sounds doors make (`World::door_sounds`): SDK doors.cpp CBaseDoor, props.cpp CBasePropDoor
//! and func_movelinear.cpp.

use super::{number, Scene};
use crate::sounds::{channels, SoundRequest};
use glam::Vec3;
use modkit_core::World;

/// SF_DOOR_SILENT.
const SILENT: u32 = 4096;
/// DOOR_SOUNDWAIT: the handle is not heard again sooner.
const HANDLE_WAIT: f64 = 1.;

#[derive(Clone, Copy, Debug)]
pub(super) enum DoorSound {
    /// It starts to open or to close.
    Moves { open: bool },
    /// It is all the way open or closed.
    Arrives { open: bool },
    /// Somebody tries the handle (PlayLockSounds).
    Handle { locked: bool },
}

impl Scene {
    pub(super) fn door_sound(&mut self, world: &World, id: usize, sound: DoorSound) {
        let Some(sounds) = world.door_sounds.get(&id) else {
            return;
        };
        let door = self.ent(world, id);
        if number(door, "spawnflags", 0.) as u32 & SILENT != 0 {
            return;
        }
        let name = match sound {
            DoorSound::Moves { open: true } => &sounds.opening,
            DoorSound::Moves { open: false } => &sounds.closing,
            DoorSound::Arrives { open: true } => &sounds.opened,
            DoorSound::Arrives { open: false } => &sounds.closed,
            DoorSound::Handle { locked: true } => &sounds.locked,
            DoorSound::Handle { locked: false } => &sounds.unlocked,
        };
        // PlayLockSounds is shared by brush and prop doors. Only brush doors
        // specify a static channel for motion. CFuncMoveLinear uses the body.
        let channel = match (sound, door.class()) {
            (DoorSound::Handle { .. }, _) => channels::raw(name, channels::ITEM),
            (_, "func_door" | "func_door_rotating") => channels::raw(name, channels::STATIC),
            (_, "func_movelinear" | "func_water_analog") => channels::raw(name, channels::BODY),
            _ => None,
        };
        match sound {
            // StopMovingSound; a prop door's move sound ends by itself when it has opened.
            DoorSound::Arrives { open } if !open || door.class() != "prop_door_rotating" => {
                let moving = if open {
                    &sounds.opening
                } else {
                    &sounds.closing
                };
                if !moving.is_empty() {
                    self.sounds.push(SoundRequest::stop(moving, id as u64));
                }
            }
            // locksound_t::flwaitSound, kept where a trigger keeps its last OnTrigger.
            DoorSound::Handle { .. } => {
                if self.time < self.states[id].last_trigger + HANDLE_WAIT {
                    return;
                }
                self.states[id].last_trigger = self.time;
            }
            _ => {}
        }
        if !name.is_empty() {
            self.sounds.push(SoundRequest {
                emitter: Some(id as u64),
                channel,
                origin: Some(self.door_center(world, id)),
                ..name.clone().into()
            });
        }
    }

    /// Somebody uses a locked door: it rattles and tells.
    pub(super) fn locked_use(&mut self, world: &World, id: usize) {
        self.door_sound(world, id, DoorSound::Handle { locked: true });
        self.fire(id, "OnLockedUse", usize::MAX);
    }

    /// Where a door is heard: a prop at its origin, a brush at its middle.
    fn door_center(&self, world: &World, id: usize) -> Vec3 {
        let state = &self.states[id];
        let model = (self.ent(world, id).get("model"))
            .and_then(|name| name.strip_prefix('*')?.parse::<usize>().ok());
        (model.and_then(|model| world.brush_models.iter().find(|m| m.id == model)))
            .map_or(state.origin, |m| {
                state.origin + state.rotation * ((m.mins + m.maxs) * 0.5)
            })
    }
}

/// Every sound the map's doors can make.
pub(super) fn required(world: &World) -> impl Iterator<Item = SoundRequest> + '_ {
    let names = world.door_sounds.values().flat_map(|s| {
        [
            &s.opening,
            &s.closing,
            &s.opened,
            &s.closed,
            &s.locked,
            &s.unlocked,
        ]
    });
    names.filter(|n| !n.is_empty()).map(|n| n.clone().into())
}
