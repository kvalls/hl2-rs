//! The dropship's flight model (Source SDK server/hl2/npc_combinedropship.cpp,
//! CNPC_CombineDropship::Flight): it tilts its body toward the push it needs and is pushed along
//! its own up.

use super::super::base_helicopter::Body;
use super::super::host::angle_diff;
use crate::vehicles::approach;
use glam::Vec3;
use modkit_core::animation::{simple_spline, Rig};
use serde::Serialize;

/// DROPSHIP_ACCEL_RATE and DROPSHIP_MAX_SPEED (120 miles an hour).
pub const ACCEL_RATE: f32 = 300.;
pub const MAX_SPEED: f32 = 60. * 17.6;
/// The flight model's gravity, and its share of one think.
const GRAVITY: f32 = 384.;
const GRAVITY_IMPULSE: f32 = 38.4;
/// Within how long it means to have turned.
const TURN_TIME: f32 = 0.6;
/// From this far off its path it is drawn back to it, and from this far no longer let away.
const PIPE_PULL: f32 = 200.;
const PIPE_HOLD: f32 = 100.;

/// What one think of flight steers by.
#[derive(Clone, Copy, Debug)]
pub struct Course {
    /// Where it wants to be in a second.
    pub point: Vec3,
    /// The way it should face (m_vecDesiredFaceDir).
    pub facing: Vec3,
    /// The nearest point of its path, while it flies along one.
    pub path: Option<Vec3>,
}

/// How hard it pushes, ahead and to its side: what its fins follow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    ahead: f32,
    aside: f32,
}

/// What carries over from think to think besides its body.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Flight {
    pub body: Body,
    /// m_vecAngAcceleration.
    turn: Vec3,
    /// m_flForce.
    force: f32,
    pub fins: Fins,
}

/// The pose of the legs and arms: how it leans into its acceleration and its turns, -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Fins {
    /// With a load they are the `cargo_body_*` parameters.
    pub loaded: bool,
    pub accel: f32,
    pub sway: f32,
}

impl Fins {
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        let names = match self.loaded {
            true => ["cargo_body_accel", "cargo_body_sway"],
            false => ["body_accel", "body_sway"],
        };
        for (name, value) in names.into_iter().zip([self.accel, self.sway]) {
            rig.set_pose(params, name, value);
        }
    }

    /// The numbers a pose depends on.
    pub fn values(&self) -> [f32; 3] {
        [self.accel, self.sway, f32::from(u8::from(self.loaded))]
    }
}

/// The angles it needs to push itself along `accel`, and how fast to turn toward them.
fn wanted_turn(body: &Body, accel: Vec3, facing: Vec3) -> Vec3 {
    let (forward, right, _) = body.axes();
    let up = accel.normalize_or(Vec3::Z);
    let lean = |axis: Vec3| axis.dot(up).clamp(-1., 1.).asin().to_degrees();
    let yaw = facing.y.atan2(facing.x).to_degrees();
    let goal = Vec3::new(
        lean(forward).clamp(-45., 60.),
        yaw,
        lean(right).clamp(-45., 45.),
    );
    let way = Vec3::new(
        angle_diff(goal.x, body.angles.x),
        angle_diff(goal.y, body.angles.y),
        angle_diff(goal.z, body.angles.z),
    );
    let limit = Vec3::new(300., 120., 300.);
    let accel = (way - body.spin * TURN_TIME) * 2. / (TURN_TIME * TURN_TIME);
    accel.clamp(-limit, limit)
}

impl Flight {
    pub fn at(body: Body) -> Self {
        Self {
            body,
            ..Self::default()
        }
    }

    /// One think: turned, dragged and pushed.
    pub fn fly(&mut self, course: &Course) -> Push {
        let (_, right, up) = self.body.axes();
        // The push that brings it to the point in a second.
        let gap = course.point - self.body.origin - self.body.velocity;
        let mut accel = 2. * (gap + Vec3::Z * 0.5 * GRAVITY);
        let off = course.path.map_or(Vec3::ZERO, |on| on - self.body.origin);
        let (off_path, back) = (off.length(), off.normalize_or_zero());
        if off_path > PIPE_PULL {
            let share = ((off_path - PIPE_PULL) / PIPE_PULL).clamp(0., 1.);
            accel += back * share * PIPE_PULL;
        }
        // It falls with no more than four fifths of its weight and climbs with as much again.
        accel.z = accel.z.clamp(GRAVITY * 0.2, GRAVITY * 2.);
        let wanted = wanted_turn(&self.body, accel, course.facing);
        // Its thrusters take their time.
        self.turn += (wanted - self.turn).clamp(Vec3::splat(-100.), Vec3::splat(100.));
        self.body.drag();
        self.body.spin += self.turn * 0.1;
        self.body.spin.y = self.body.spin.y.clamp(-120., 120.);
        let push = accel.z + accel.x.abs() * 0.1 + accel.y.abs() * 0.1;
        self.force = self.force * 0.8 + push * 0.1 * 0.2;
        let mut impulse = up * self.force - Vec3::Z * GRAVITY_IMPULSE;
        let moving = self.body.velocity.normalize_or_zero();
        if off_path > PIPE_HOLD {
            for away in [impulse.dot(back), moving.dot(back)] {
                if away < 0. {
                    impulse -= back * away * 0.1;
                }
            }
        }
        self.body.velocity += impulse;
        let going = moving.with_z(0.);
        Push {
            ahead: self.force * going.dot(impulse.normalize_or_zero()),
            aside: self.force * going.dot(right),
        }
    }

    /// The fins follow the push. Landing, it tucks in its back end.
    pub fn pose(&mut self, loaded: bool, tucks: bool, push: Push) {
        if self.fins.loaded != loaded {
            self.fins = Fins {
                loaded,
                ..Fins::default()
            };
        }
        // SimpleSplineRemapVal: past 60 the spline turns back.
        let blend = |push: f32| simple_spline((push + 60.) / 120.) * 2. - 1.;
        let ahead = if tucks { -60. } else { push.ahead };
        self.fins.accel = approach(blend(ahead), self.fins.accel, 0.1).clamp(-1., 1.);
        self.fins.sway = approach(blend(push.aside), self.fins.sway, 0.1).clamp(-1., 1.);
    }
}
