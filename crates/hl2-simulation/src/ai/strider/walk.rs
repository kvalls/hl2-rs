//! A strider's walk along path_corners (CNPC_Strider::CNavigator, TranslateNavGoal): straight
//! from corner to corner, 490 units over the ground, and lower where the way leads down.

use super::posture::MAX_HEIGHT;
use crate::ai::host::angle_diff;
use glam::Vec3;
use serde::Serialize;

/// CNavigator::MoveUpdateWaypoint: this close to a corner, seen from above, it goes on.
const REACHED: f32 = 10.;
/// MaxYawSpeed 10: degrees for each tenth of a second.
const TURN: f32 = 100.;
/// The body comes down by at most this much ahead of a slope.
const LOWEST: f32 = -192.;
/// It heads this share of its height error back each second.
const LEVELS: f32 = 1.;
/// It sees somebody in its way from this far before they touch: measured, it began to brake 15 and
/// 2 units before.
pub const LOOKS_AHEAD: f32 = 15.;
/// A blocked walk fails, and it stands for a second (SCHED_FAIL) before it looks for its way.
const FAILS: f64 = 1.06;
/// It looks for its way again this often from then on (SCHED_STRIDER_HUNT).
const HUNTS: f64 = 4.06;

/// Where it walks to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Walk {
    /// The path_corner it goes to.
    pub corner: usize,
    /// Over the ground there.
    pub goal: Vec3,
    /// Another one follows, so it does not slow down for this one.
    pub goes_on: bool,
}

/// How it moves now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Gait {
    pub speed: f32,
}

/// Whether somebody in its way holds it up (CAI_Navigator::OnNavFailed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Halt {
    stands: bool,
    /// When it looks for its way the next time; none before the first time it was held up.
    looks: Option<f64>,
}

impl Halt {
    pub fn stands(&self) -> bool {
        self.stands
    }

    /// Whether it walks at `now`, with `clear` units free ahead of it.
    pub fn walks(&mut self, now: f64, clear: f32) -> bool {
        if self.looks.is_some_and(|at| at <= now) {
            *self = Self {
                stands: false,
                looks: Some(now + HUNTS),
            };
        }
        if clear < 0.1 {
            self.stands = true;
            self.looks.get_or_insert(now + FAILS);
        }
        !self.stands
    }
}

/// The height its origin keeps over the ground at `ground`.
pub fn over(ground: Vec3) -> Vec3 {
    ground + Vec3::Z * MAX_HEIGHT
}

/// One step of `dt` seconds: the new origin and yaw, and whether it reached its corner. `top` is
/// the walk animation's ground speed; its acceleration is that speed each second
/// (GetIdealAccel), and so it brakes for what is `clear` units ahead.
pub fn step(
    walk: &Walk,
    gait: &mut Gait,
    (at, yaw): (Vec3, f32),
    (top, clear): (f32, f32),
    dt: f32,
) -> (Vec3, f32, bool) {
    let way = (walk.goal - at).truncate();
    let left = way.length();
    if left <= REACHED {
        if !walk.goes_on {
            gait.speed = 0.;
        }
        return (at, yaw, true);
    }
    // It brakes for the last corner only, as fast as it picks up speed.
    let brake = if walk.goes_on {
        top
    } else {
        (2. * top * (left - REACHED).max(1.)).sqrt()
    };
    let ahead = (2. * top * clear).sqrt();
    gait.speed = (gait.speed + top * dt).min(top).min(brake).min(ahead);
    let along = (gait.speed * dt).min(left);
    let direction = way / left;
    let slope = (walk.goal.z - at.z).max(LOWEST);
    let rise = (slope * along / left).clamp(-along * LEVELS, along * LEVELS);
    let at = at + (direction * along).extend(rise);
    let ideal = direction.y.atan2(direction.x).to_degrees();
    (at, turned(yaw, ideal, dt), false)
}

/// The yaw after turning toward `ideal` for `dt` seconds.
pub fn turned(yaw: f32, ideal: f32, dt: f32) -> f32 {
    let off = angle_diff(ideal, yaw);
    yaw + off.clamp(-TURN * dt, TURN * dt)
}
