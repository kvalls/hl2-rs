//! How fast physics lets a body move and turn (`physics_performanceparams_t`, Source SDK
//! public/vphysics/performance.h; the game keeps its defaults).

use super::{Physics, SCALE};
use glam::Vec3;

/// Units/s.
pub(crate) const MAX_VELOCITY: f32 = 2000.;
/// Degrees/s.
const MAX_SPIN: f32 = 360. * 10.;
/// What is faster goes on with this share of the limit.
const VELOCITY_LEFT: f32 = 0.99;
const SPIN_LEFT: f32 = 0.9;

/// What the limits leave of a velocity (m/s) and a spin (rad/s).
pub(super) fn limited(velocity: Vec3, spin: Vec3) -> (Vec3, Vec3) {
    let cut = |speed: Vec3, most: f32, left: f32| {
        if speed.length_squared() > most * most {
            speed.normalize() * (most * left)
        } else {
            speed
        }
    };
    (
        cut(velocity, MAX_VELOCITY * SCALE, VELOCITY_LEFT),
        cut(spin, MAX_SPIN.to_radians(), SPIN_LEFT),
    )
}

impl Physics {
    /// Slows the bodies that became too fast in this step.
    pub(super) fn limit_speeds(&mut self) {
        let too_fast = |(handle, body): (_, &rapier3d::prelude::RigidBody)| {
            let speeds = (body.linvel(), body.angvel());
            let limited = limited(speeds.0, speeds.1);
            (body.is_dynamic() && !body.is_sleeping() && limited != speeds)
                .then_some((handle, limited))
        };
        let slowed: Vec<_> = self.bodies.iter().filter_map(too_fast).collect();
        for (handle, (velocity, spin)) in slowed {
            let body = &mut self.bodies[handle];
            body.set_linvel(velocity, false);
            body.set_angvel(spin, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_too_fast_goes_on_a_little_below_the_limit() {
        let slow = (Vec3::X * 1999. * SCALE, Vec3::Y * 62.);
        assert_eq!(limited(slow.0, slow.1), slow);
        let (velocity, spin) = limited(Vec3::X * 4000. * SCALE, Vec3::Y * 100.);
        assert!((velocity.x / SCALE - 1980.).abs() < 0.1, "{velocity}");
        assert!((spin.y.to_degrees() - 3240.).abs() < 0.1, "{spin}");
    }
}
