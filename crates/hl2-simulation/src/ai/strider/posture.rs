//! How high a strider's body hangs over the ground (CNPC_Strider::OverrideMove, SetHeight and
//! SetIdealHeight): the model's `body_height`, between a crouch and full height.

use serde::Serialize;

/// GetMaxHeight, GetMinHeight and GetMaxHeightModel.
pub const MAX_HEIGHT: f32 = 490.;
pub const MIN_HEIGHT: f32 = 200.;
pub const MODEL_HEIGHT: f32 = 500.;

/// The body's fastest and slowest rise or fall, units a second.
const FASTEST: f32 = 300.;
const SLOWEST: f32 = 10.;
/// It brakes once this much time at its speed takes it to its goal.
const BRAKE_TIME: f32 = 0.4161;
/// What a braking think keeps of its speed, and the share of what is missing to `FASTEST` that
/// an accelerating one adds.
const BRAKE_KEEPS: f32 = 0.8;
const GAIN: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Posture {
    /// The `body_height` pose parameter now, and the one it moves to.
    pub height: f32,
    ideal: f32,
    /// Units a second, up positive.
    speed: f32,
    /// m_bCrouchLocked: a map made it crouch, so nothing but a map lets it stand.
    pub locked: bool,
}

impl Default for Posture {
    fn default() -> Self {
        Self {
            height: MAX_HEIGHT,
            ideal: MAX_HEIGHT,
            speed: 0.,
            locked: false,
        }
    }
}

impl Posture {
    pub fn ideal(&self) -> f32 {
        self.ideal
    }
    pub fn set_ideal(&mut self, height: f32) {
        self.ideal = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
    }
    /// The crouching and standing animations leave the body where they end.
    pub fn settle(&mut self, height: f32) {
        self.set_ideal(height);
        self.height = self.ideal;
        self.speed = 0.;
    }
    /// IsInCrouchedPosture: its goal is under half its full height.
    pub fn crouched(&self) -> bool {
        self.ideal < MAX_HEIGHT * 0.5
    }
    /// GetAdjustedOrigin against the entity's origin: how far the body hangs under it.
    pub fn sag(&self) -> f32 {
        MODEL_HEIGHT - self.height
    }
    /// One think of `dt` seconds toward the goal: it gains half of what is missing to its top
    /// speed each time and brakes in time.
    pub fn step(&mut self, dt: f32) {
        let left = (self.ideal - self.height).abs();
        if left <= 0.01 || dt <= 0. {
            return;
        }
        let way = (self.ideal - self.height).signum();
        let speed = if self.speed.abs() < SLOWEST {
            SLOWEST
        } else {
            self.speed * way
        };
        let speed = if left < speed * BRAKE_TIME {
            (speed * BRAKE_KEEPS).min(left / dt)
        } else {
            (speed + (FASTEST - speed) * GAIN).min(left / BRAKE_TIME)
        };
        self.speed = speed * way;
        self.height = (self.height + self.speed * dt).clamp(MIN_HEIGHT, MAX_HEIGHT);
    }
}
