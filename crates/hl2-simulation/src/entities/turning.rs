//! Yaw arithmetic of scenes and scripted turns.

/// UTIL_AngleDiff: signed shortest difference `a - b` in degrees.
pub(super) fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % 360.;
    if d > 180. {
        d -= 360.;
    } else if d < -180. {
        d += 360.;
    }
    d
}
/// AI_ClampYaw: move `current` toward `target` by at most `speed` degrees.
pub(super) fn clamp_yaw(speed: f32, current: f32, target: f32) -> f32 {
    let step = angle_diff(target, current).clamp(-speed, speed);
    (current + step).rem_euclid(360.)
}

/// A standing NPC's turn toward its ideal yaw (CAI_Motor::UpdateYaw), spread over the ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiTurn {
    /// Degrees.
    pub ideal: f32,
    /// Degrees a second (MaxYawSpeed x 10).
    pub rate: f32,
    /// Scene time after which the turn lapses unless a think renews it.
    pub until: f64,
}

/// How long an AI turn lasts without a think renewing it: the longest gap between thinks
/// (`UpdateYaw` takes at most 0.2 s a call).
const AI_TURN_HOLD: f64 = 0.2;

impl super::Scene {
    /// Turns actor `id` toward `ideal` at `rate` degrees a second from this tick on. Retail
    /// steps the yaw once per think and its client draws the step over the interpolation
    /// window (`cl_interp`); HL2-RS moves NPCs every tick, so the step is spread over the ticks
    /// at the same rate instead of landing within one.
    pub fn ai_turn(&mut self, id: usize, ideal: f32, rate: f32) {
        let until = self.time + AI_TURN_HOLD;
        if let Some(state) = self.states.get_mut(id) {
            state.ai_turn = Some(AiTurn { ideal, rate, until });
        }
    }

    /// Steps every standing NPC's turn by one tick of `dt`; a reached or lapsed turn ends.
    pub(super) fn step_ai_turns(&mut self, dt: f32) {
        let time = self.time;
        for state in &mut self.states {
            let Some(turn) = state.ai_turn else { continue };
            if state.killed || time > turn.until {
                state.ai_turn = None;
                continue;
            }
            let forward = state.rotation * glam::Vec3::X;
            let current = forward.y.atan2(forward.x).to_degrees();
            let next = clamp_yaw(turn.rate * dt, current, turn.ideal);
            state.rotation = crate::physics::angles(glam::Vec3::new(0., next, 0.));
            if angle_diff(turn.ideal, next).abs() <= 1e-3 {
                state.ai_turn = None;
            }
        }
    }
}
