//! Somebody uses a prop door (SDK props.cpp CBasePropDoor::OnUse): the handle turns first, and
//! the door starts to move when its animation says so (AE_DOOR_OPEN).

use super::{door_sounds::DoorSound, number, sequence_finish, Scene};
use glam::Vec3;
use modkit_core::{animation::Clip, World};

/// SF_DOOR_USE_CLOSES.
const USE_CLOSES: u32 = 8192;
const AE_DOOR_OPEN: i32 = 1;
/// CDynamicProp::AnimThink, every 0.1 s in whole ticks.
const THINK: f64 = 0.105;
/// The inputs that a turned handle gives the door and its linked leaves (DoorActivate): Open and
/// Close without the handle's sound.
pub(super) const SWING_OPEN: &str = "swingopen";
pub(super) const SWING_SHUT: &str = "swingshut";

/// Seconds from the handle to the motion: the first think that sees the event passed, or the
/// animation over, which it is from its last visible cycle on (StudioFrameAdvance).
fn handle_time(clip: &Clip) -> f64 {
    let Some(event) = clip.events.iter().find(|e| e.id == AE_DOOR_OPEN) else {
        return 0.;
    };
    let passed = f64::from(event.cycle * clip.duration()).min(sequence_finish(clip));
    (passed / THINK).ceil().max(1.) * THINK
}

impl Scene {
    pub(super) fn use_prop_door(&mut self, world: &World, id: usize, opener: Option<Vec3>) {
        let door = self.ent(world, id);
        let use_closes = number(door, "spawnflags", 0.) as u32 & USE_CLOSES != 0;
        let state = &self.states[id];
        let rests = (state.target - state.fraction).abs() < 0.00001;
        let open = state.target >= 1.;
        if open && !use_closes {
            return;
        }
        let input = if open { SWING_SHUT } else { SWING_OPEN };
        if !rests {
            return self.swing(world, id, input, 0., opener);
        }
        if state.locked {
            self.locked_use(world, id);
            self.animate_activity_if_present(world, id, "ACT_DOOR_LOCKED");
            return;
        }
        let own = format!("#{id}");
        if (self.queue.iter()).any(|p| p.target == own && p.input == input) {
            return; // its handle is being turned
        }
        self.door_sound(world, id, DoorSound::Handle { locked: false });
        self.animate_activity_if_present(world, id, "ACT_DOOR_OPEN");
        let instance = world.model_instances.iter().find(|i| i.entity == Some(id));
        let clip = instance
            .and_then(|i| world.rigs.get(&i.asset_key()))
            .and_then(|rig| rig.clips.get(&self.states[id].animation));
        self.swing(world, id, input, clip.map_or(0., handle_time), opener);
    }

    /// The door and the leaves linked to it move in `delay` seconds.
    fn swing(&mut self, world: &World, id: usize, input: &str, delay: f64, opener: Option<Vec3>) {
        let entity = self.ent(world, id);
        let named = |key| entity.get(key).filter(|s| !s.is_empty());
        let group = named("slavename").or_else(|| named("targetname"));
        let linked = |(other, e): &(usize, &modkit_core::Entity)| {
            *other == id
                || e.class() == "prop_door_rotating"
                    && group.is_some_and(|name| e.get("targetname") == Some(name))
        };
        let doors = world.entities.iter().enumerate().filter(linked);
        for door in doors.map(|(i, _)| i).collect::<Vec<_>>() {
            self.send_delayed(door, input, "", delay);
            self.queue.last_mut().expect("queued door use").opener = opener;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::{ClipEvent, ClipLayer};

    /// Ticks from the handle to the motion in the retail game (demos of d1_trainstation_02 and
    /// _03): 14 for door01_left's 13 frames, 21 for door02_double's 101.
    #[test]
    fn a_door_moves_when_its_handle_has_turned() {
        let clip = |frames: usize, cycle: Option<f32>| Clip {
            events: (cycle.iter())
                .map(|&cycle| ClipEvent {
                    cycle,
                    id: AE_DOOR_OPEN,
                    flags: 0,
                    name: String::new(),
                    options: String::new(),
                })
                .collect(),
            fps: 30.,
            looping: false,
            frames: vec![Vec::new(); frames],
            layer: ClipLayer {
                fade_out: 0.2,
                ..Default::default()
            },
        };
        let ticks = |clip| (handle_time(&clip) / 0.015).round() as i32;
        assert_eq!(ticks(clip(13, Some(0.667))), 14);
        assert_eq!(ticks(clip(101, Some(0.08))), 21);
        assert_eq!(ticks(clip(13, None)), 0);
    }
}
