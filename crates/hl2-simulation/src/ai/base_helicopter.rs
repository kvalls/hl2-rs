//! What Source's flying Combine machines share (SDK cbasehelicopter.cpp, CBaseHelicopter): the
//! point a second ahead they fly to, drag, the doppler shift of their rotors, the wash on the
//! ground and the volumes they keep out of. `track_pather` picks their way.

use super::track_pather::{TrackPather, View};
use glam::Vec3;
use modkit_core::World;
use serde::Serialize;

/// HELICOPTER_THINK_INTERVAL.
pub const THINK: f64 = 0.1;
/// SF_NOROTORWASH and SF_AWAITINPUT.
pub const NO_ROTOR_WASH: u32 = 0x20;
pub const AWAITS_INPUT: u32 = 0x40;
/// InputKill: silent at once, gone after this long.
pub const KILL_DELAY: f64 = 3.;
/// m_vecRandomOffset: it drifts this far around where it wants to be, anew every second.
const DRIFT: f32 = 25.;
const DRIFT_EVERY: f64 = 1.;
/// The speed of sound, inches a second (UpdatePlayerDopplerShift).
const SOUND_SPEED: f32 = 13049.;

/// A flying body: `angles` are pitch, yaw and roll in degrees and `spin` their change a second.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Body {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub angles: Vec3,
    pub spin: Vec3,
}

impl Body {
    /// Forward, right and up.
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let turn = crate::physics::angles(self.angles);
        (turn * Vec3::X, turn * Vec3::NEG_Y, turn * Vec3::Z)
    }

    /// ApplySidewaysDrag and ApplyGeneralDrag, once a think.
    pub fn drag(&mut self) {
        let (_, right, _) = self.axes();
        self.velocity *= Vec3::ONE - right.abs() * 0.05;
        self.velocity *= 0.995;
    }

    /// PhysicsStep's angles between two thinks.
    pub fn turn(&mut self, dt: f32) {
        self.angles += self.spin * dt;
        for angle in [&mut self.angles.x, &mut self.angles.y, &mut self.angles.z] {
            *angle = super::host::angle_diff(*angle, 0.);
        }
    }
}

/// m_vecRandomOffset and when it changes.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Drift {
    offset: Vec3,
    next: f64,
}

impl Drift {
    pub fn at(&mut self, now: f64, mut roll: impl FnMut() -> f32) -> Vec3 {
        if self.next <= now {
            let mut one = || (roll() * 2. - 1.) * DRIFT;
            self.offset = Vec3::new(one(), one(), one());
            self.next = now + DRIFT_EVERY;
        }
        self.offset
    }
}

/// ComputeActualTargetPosition without its noise: at most `reach` toward the point it wants, and
/// past that point as fast as the path goes on.
pub fn target_position(pather: &TrackPather, view: &View, reach: f32) -> Vec3 {
    let way = pather.desired - view.origin;
    let far = way.length();
    if far > reach {
        return view.origin + way * (reach / far);
    }
    if !pather.on_path() || reach <= 0. {
        return view.origin + way;
    }
    let onward = pather.arrival_velocity(view.paths) * reach;
    view.origin + way + onward * (1. - far / reach)
}

/// MoveTopSpeed and MoveSpecifiedSpeed: at once this fast toward where it goes, or ahead when it
/// is there.
pub fn jump_to_speed(body: &mut Body, target: Vec3, speed: f32) {
    let way = target - body.origin;
    let direction = if way.length() < 1e-3 {
        body.axes().0
    } else {
        way.normalize()
    };
    body.velocity = direction * speed;
}

/// UpdatePlayerDopplerShift: the pitch of the rotor for the player, percent.
pub fn doppler(body: &Body, player: Vec3, player_velocity: Vec3) -> f32 {
    let toward = (player - body.origin).normalize_or_zero();
    let receiver = player_velocity.dot(toward);
    let transmitter = -body.velocity.dot(toward);
    let pitch = 100. * ((1. - receiver / SOUND_SPEED) / (1. + transmitter / SOUND_SPEED));
    pitch.trunc().clamp(50., 250.)
}

/// npc_heli_avoidsphere: helicopters keep out of it, over it unless the map lets them under.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AvoidSphere {
    pub center: Vec3,
    pub radius: f32,
    pub below: bool,
}

/// SF_AVOIDSPHERE_AVOID_BELOW.
const AVOID_BELOW: u32 = 0x10000;

pub fn avoid_spheres(world: &World) -> Vec<AvoidSphere> {
    let spheres = (world.entities.iter()).filter(|e| e.class() == "npc_heli_avoidsphere");
    let number = |v: &str| v.trim().parse::<f32>().ok();
    spheres
        .map(|e| AvoidSphere {
            center: e.origin(),
            radius: e.get("radius").and_then(number).unwrap_or(0.),
            below: e.get("spawnflags").and_then(number).unwrap_or(0.) as u32 & AVOID_BELOW != 0,
        })
        .collect()
}

impl AvoidSphere {
    /// The push away from it for a body of `radius` whose next `ahead` seconds touch it
    /// (CAvoidSphere::ComputeAvoidanceForces).
    pub fn push(&self, center: Vec3, velocity: Vec3, radius: f32, ahead: f32) -> Vec3 {
        let reach = radius + self.radius;
        let way = velocity * ahead;
        let Some((enter, leave)) = sweep_sphere(center, way, self.center, reach) else {
            return Vec3::ZERO;
        };
        let nearest = center + way * ((enter + leave) * 0.5);
        let off = nearest - self.center;
        let far = off.length();
        let (direction, travel) = if far < 0.01 {
            (Vec3::Z, reach)
        } else if off.z < 0. && !self.below {
            // Always over it: out through its upper half.
            let up = off.reject_from(Vec3::Z) - Vec3::Z * off.z;
            let exit = self.center + up / far * reach - nearest;
            (exit.normalize_or_zero(), exit.length())
        } else {
            (off / far, reach - far)
        };
        direction * (1.25 * travel / enter.max(0.25))
    }
}

/// IntersectRayWithSphere: when a point moving by `way` is in the sphere, clipped to the move.
fn sweep_sphere(from: Vec3, way: Vec3, center: Vec3, radius: f32) -> Option<(f32, f32)> {
    let off = from - center;
    let a = way.length_squared();
    if a == 0. {
        return (off.length_squared() <= radius * radius).then_some((0., 0.));
    }
    let b = 2. * off.dot(way);
    let c = off.length_squared() - radius * radius;
    let root = b * b - 4. * a * c;
    if root < 0. {
        return None;
    }
    let root = root.sqrt();
    let (enter, leave) = ((-b - root) / (2. * a), (-b + root) / (2. * a));
    (enter <= 1. && leave >= 0.).then(|| (enter.max(0.), leave.min(1.)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotors_sound_higher_coming_than_leaving() {
        let mut body = Body {
            velocity: Vec3::X * 1300.,
            ..Default::default()
        };
        let player = Vec3::X * 1000.;
        assert_eq!(doppler(&body, player, Vec3::ZERO), 111.);
        body.velocity = -body.velocity;
        assert_eq!(doppler(&body, player, Vec3::ZERO), 90.);
    }

    #[test]
    fn it_is_pushed_over_a_sphere_in_its_way() {
        let mut sphere = AvoidSphere {
            center: Vec3::new(1000., 0., 50.),
            radius: 200.,
            below: false,
        };
        let push = |s: &AvoidSphere| s.push(Vec3::ZERO, Vec3::X * 500., 350., 2.);
        assert!(push(&sphere).z > 0., "it passes under the middle");
        sphere.below = true;
        assert!(push(&sphere).z < 0.);
        sphere.center.y = 2000.;
        assert_eq!(push(&sphere), Vec3::ZERO);
    }
}
