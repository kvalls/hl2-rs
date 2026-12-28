//! What an entity takes over a level change besides its keyvalues (`campaign::Transfer`): the
//! animation it is in, how its door stands, and its place on what it hangs from.
use super::{number, Scene};
use glam::{Quat, Vec3};
use modkit_core::World;

/// CBaseAnimating's m_nSequence and m_flCycle, and CDynamicProp's default animation.
#[derive(Clone, Debug, Default)]
pub(crate) struct Playing {
    animation: String,
    default_animation: String,
    /// Seconds since it began, and until it has played.
    since: f64,
    left: Option<f64>,
}

impl Scene {
    pub(crate) fn playing(&self, id: usize) -> Playing {
        let state = &self.states[id];
        Playing {
            animation: state.animation.clone(),
            default_animation: state.default_animation.clone(),
            since: self.time - state.animation_started,
            left: state.animation_done.map(|done| done - self.time),
        }
    }

    pub(crate) fn go_on_playing(&mut self, id: usize, playing: Playing) {
        let state = &mut self.states[id];
        state.animation = playing.animation;
        state.default_animation = playing.default_animation;
        state.animation_started = self.time - playing.since;
        state.animation_done = playing.left.map(|left| self.time + left);
    }

    /// The pose its keyvalues tell: a swinging door's is the closed one.
    pub(crate) fn keyed_pose(&self, world: &World, id: usize) -> (Vec3, Quat) {
        let state = &self.states[id];
        if world.entities[id].class() == "prop_door_rotating" {
            (state.base_origin, state.base_rotation)
        } else {
            (state.origin, state.rotation)
        }
    }

    /// The keyvalues that would start it as it is now: a door open or shut and locked or not, a
    /// disabled prop, an NPC that has woken up.
    pub(crate) fn keys_now(&self, world: &World, id: usize) -> Vec<(&'static str, String)> {
        const DOOR_OPEN: u32 = 1;
        const DOOR_LOCKED: u32 = 2048;
        const NPC_WAIT_TILL_SEEN: u32 = 1;
        let (e, state) = (&world.entities[id], &self.states[id]);
        let flags = number(e, "spawnflags", 0.) as u32;
        let mut keys = Vec::new();
        if e.get("StartDisabled").is_some() {
            keys.push(("StartDisabled", u8::from(!state.enabled).to_string()));
        }
        if e.class() == "prop_door_rotating" {
            let open = match state.fraction.abs() > 0.5 {
                false => 0,
                true if state.angle < 0. => 1,
                true => 2,
            };
            let locked = if state.locked { DOOR_LOCKED } else { 0 };
            let flags = flags & !(DOOR_OPEN | DOOR_LOCKED) | locked;
            keys.push(("spawnpos", open.to_string()));
            keys.push(("spawnflags", flags.to_string()));
        } else if e.is_actor() && !state.ai_sleeping {
            keys.push(("sleepstate", "0".into()));
            keys.push(("spawnflags", (flags & !NPC_WAIT_TILL_SEEN).to_string()));
        }
        keys
    }

    /// `parentname` for what it hangs from now ("name" or "name,attachment") and its place there.
    pub(crate) fn hangs(&self, world: &World, id: usize) -> Option<(String, (Vec3, Quat))> {
        let parent = self.states[id].parent.as_ref()?;
        let name = world.entities[parent.entity].get("targetname")?;
        let name = match &parent.attachment {
            Some(attachment) => format!("{name},{attachment}"),
            None => name.to_owned(),
        };
        Some((name, (parent.origin, parent.rotation)))
    }

    pub(crate) fn hang_at(&mut self, id: usize, (origin, rotation): (Vec3, Quat)) {
        if let Some(parent) = &mut self.states[id].parent {
            parent.origin = origin;
            parent.rotation = rotation;
        }
    }
}
