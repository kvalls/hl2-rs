//! How a mounted gun turns: its two axes and the angles that bring its barrel onto a point.

use glam::{Quat, Vec3};

/// The shortest way from `from` to `to` in degrees (UTIL_AngleDistance).
pub fn turn(to: f32, from: f32) -> f32 {
    (to - from + 180.).rem_euclid(360.) - 180.
}

/// One axis of a gun, in degrees and degrees per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Axis {
    pub angle: f32,
    pub center: f32,
    pub rate: f32,
    /// How far it turns to either side of its center.
    pub range: f32,
    pub tolerance: f32,
    pub speed: f32,
}

impl Axis {
    /// Whether `angle` is outside of the range, even with the tolerance.
    pub fn beyond(&self, angle: f32) -> bool {
        turn(angle, self.center).abs() > self.range + self.tolerance
    }

    /// Heads for `angle`, or for the end of the range when `limited`; what is left to turn.
    /// RotateTankToAngles covers the distance in a tenth of a second when its rate allows.
    fn head_for(&mut self, angle: f32, limited: bool) -> f32 {
        let mut goal = self.center + turn(angle, self.center);
        if limited {
            goal = goal.clamp(self.center - self.range, self.center + self.range);
        }
        let left = turn(goal, self.angle);
        self.speed = (left * 10.).clamp(-self.rate, self.rate);
        left
    }

    pub fn advance(&mut self, dt: f32) {
        self.angle += self.speed * dt;
    }
}

/// A gun on its mount, in the frame of what it hangs on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mount {
    pub origin: Vec3,
    /// Positive looks down.
    pub pitch: Axis,
    pub yaw: Axis,
    /// Where the barrel ends, in the gun's own frame.
    pub barrel: Vec3,
}

impl Mount {
    pub fn rotation(&self) -> Quat {
        rotation(self.pitch.angle, self.yaw.angle)
    }

    /// AimBarrelAt: pitch and yaw that put `target` (in the mount's frame) on the line out of the
    /// barrel, which lies above the point the gun turns about. A target nearer than the barrel
    /// is long leaves the gun as it is. (To the side the SDK adds the barrel's offset where it
    /// would have to take it away; the campaign's guns have none.)
    pub fn aim_at(&self, target: Vec3) -> (f32, f32) {
        let to = target - self.origin;
        let distance = to.length_squared();
        if distance <= self.barrel.length_squared() {
            return (self.pitch.angle, self.yaw.angle);
        }
        let beside = |offset: f32| offset.atan2((distance - offset * offset).max(0.).sqrt());
        let yaw = to.y.atan2(to.x) + beside(self.barrel.y);
        let pitch = to.z.atan2(to.truncate().length()) + beside(-self.barrel.z);
        (-pitch.to_degrees(), yaw.to_degrees())
    }

    /// Whether the gun can be turned to these angles.
    pub fn reaches(&self, (pitch, yaw): (f32, f32)) -> bool {
        !self.pitch.beyond(pitch) && !self.yaw.beyond(yaw)
    }

    /// RotateTankToAngles: starts to turn; what is left of pitch and yaw, and whether the angles
    /// are out of reach (both axes then stop at their limits).
    pub fn head_for(&mut self, (pitch, yaw): (f32, f32)) -> (f32, f32, bool) {
        let limited = !self.reaches((pitch, yaw));
        let pitch = self.pitch.head_for(pitch, limited);
        let yaw = self.yaw.head_for(yaw, limited);
        (pitch, yaw, limited)
    }

    pub fn turning(&self) -> bool {
        self.pitch.speed != 0. || self.yaw.speed != 0.
    }

    pub fn stop(&mut self) {
        self.pitch.speed = 0.;
        self.yaw.speed = 0.;
    }

    pub fn advance(&mut self, dt: f32) {
        self.pitch.advance(dt);
        self.yaw.advance(dt);
    }
}

/// The rotation of Source angles without roll.
pub fn rotation(pitch: f32, yaw: f32) -> Quat {
    Quat::from_rotation_z(yaw.to_radians()) * Quat::from_rotation_y(pitch.to_radians())
}
