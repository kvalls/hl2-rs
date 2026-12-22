//! A drawn height that trails steps instead of jumping up or down them.
//!
//! The player's view follows `CBasePlayer::SmoothViewOnStairs` (Source SDK
//! `game/shared/baseplayer_shared.cpp`): while on non-moving ground, the drawn origin height
//! moves toward the real one at 150 units a second, never more than one 18-unit step behind,
//! and snaps whenever the view offset changes (crouching) or the player leaves such ground.
//! Retail NPCs move once per 0.1 s think and step simulation spreads that move (step-ups
//! included) over the ticks until the next think; HL2-RS moves them every tick, so the same
//! trailing height at one step per think (180 units a second) stands in for it.

/// The largest height difference a step covers, and the most the drawn height trails.
pub const STEP_SIZE: f32 = 18.;
/// `SmoothViewOnStairs`: units a second the player's drawn height catches up.
pub const PLAYER_SPEED: f32 = 150.;
/// One step per 0.1 s NPC think.
pub const NPC_SPEED: f32 = 180.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepSmoothing {
    old: Option<f32>,
    old_offset: f32,
}

impl StepSmoothing {
    /// The drawn height for real height `z` after `dt` seconds. With `smooth` (on non-moving
    /// ground, smoothing enabled) and an unchanged `offset` (the view offset; 0 for NPCs), the
    /// drawn height moves toward `z` at `speed`, at most [`STEP_SIZE`] behind; otherwise it is
    /// `z`.
    pub fn update(&mut self, z: f32, offset: f32, smooth: bool, speed: f32, dt: f32) -> f32 {
        let old = self.old.unwrap_or(z);
        if !(smooth && old != z && self.old_offset == offset) {
            self.old = Some(z);
            self.old_offset = offset;
            return z;
        }
        let step = dt.max(0.) * speed;
        let next = if z > old {
            (old + step).min(z).max(z - STEP_SIZE)
        } else {
            (old - step).max(z).min(z + STEP_SIZE)
        };
        self.old = Some(next);
        next
    }

    /// Forget the trail: the next update starts at its height.
    pub fn reset(&mut self) {
        self.old = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1. / 60.;

    #[test]
    fn a_step_up_is_eased_at_the_retail_rate_and_never_trails_more_than_a_step() {
        let mut view = StepSmoothing::default();
        assert_eq!(view.update(0., 64., true, PLAYER_SPEED, FRAME), 0.);
        // An 18-unit step: 2.5 units a 60 Hz frame, so it is reached after 8 frames.
        let first = view.update(18., 64., true, PLAYER_SPEED, FRAME);
        assert!((first - 2.5).abs() < 1e-4, "{first}");
        let mut drawn = first;
        let mut frames = 1;
        while drawn < 18. {
            drawn = view.update(18., 64., true, PLAYER_SPEED, FRAME);
            frames += 1;
        }
        assert_eq!((drawn, frames), (18., 8));
        // A flight of stairs taken faster than the rate: the trail is capped at one step.
        for i in 1..=10 {
            let z = 18. + 18. * i as f32;
            let drawn = view.update(z, 64., true, PLAYER_SPEED, FRAME);
            assert!(z - drawn <= STEP_SIZE + 1e-4, "{z} {drawn}");
        }
    }

    #[test]
    fn steps_down_are_eased_too() {
        let mut view = StepSmoothing::default();
        view.update(100., 64., true, PLAYER_SPEED, FRAME);
        let drawn = view.update(82., 64., true, PLAYER_SPEED, FRAME);
        assert!((drawn - 97.5).abs() < 1e-4, "{drawn}");
    }

    #[test]
    fn moving_ground_disabled_smoothing_or_a_new_view_offset_snap() {
        let mut view = StepSmoothing::default();
        view.update(0., 64., true, PLAYER_SPEED, FRAME);
        assert_eq!(view.update(18., 64., false, PLAYER_SPEED, FRAME), 18.);
        // Crouching changes the view offset: no smoothing that frame, and from the new offset on.
        assert_eq!(view.update(30., 28., true, PLAYER_SPEED, FRAME), 30.);
        assert!(view.update(48., 28., true, PLAYER_SPEED, FRAME) < 48.);
        view.reset();
        assert_eq!(view.update(500., 28., true, PLAYER_SPEED, FRAME), 500.);
    }

    #[test]
    fn a_slope_climbed_slower_than_the_rate_is_followed_exactly() {
        let mut npc = StepSmoothing::default();
        let tick = 0.015;
        for i in 0..20 {
            // 100 units a second up a ramp, under the 180-unit rate.
            let z = i as f32 * 1.5;
            assert_eq!(npc.update(z, 0., true, NPC_SPEED, tick), z);
        }
    }
}
