//! The driver's view (`SharedVehicleViewSmoothing`): the eyes sit at `vehicle_driver_eyes`, the
//! vehicle's yaw turns them, small leans of the vehicle do not reach them, and they give way
//! when it speeds up or brakes. Angles are pitch (positive down), yaw and roll in degrees.

use glam::Vec3;
use modkit_core::animation::simple_spline;

use super::remap_clamped;
use crate::{physics, projectiles::quat_angles};

/// Up to `zero` degrees a lean is hidden, from `linear` on it is passed on in full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeanCurve {
    pub zero: f32,
    pub linear: f32,
}

/// `r_AirboatPitchCurveZero`, `r_AirboatPitchCurveLinear` and the same for the roll.
const PITCH: LeanCurve = LeanCurve {
    zero: 25.,
    linear: 60.,
};
const ROLL: LeanCurve = LeanCurve {
    zero: 90.,
    linear: 120.,
};
/// How far the driver looks up and down in the vehicle (`UpdateViewAngles`).
const LOOK_PITCH: (f32, f32) = (-85., 25.);
/// After so long at the throttle without the mouse, the view goes back to the bow by this part
/// a tick (`r_AirboatViewBlendToTime`, `r_AirboatViewBlendToScale`).
const CENTER_AFTER: f32 = 1.5;
const CENTER_PART: f32 = 0.03;

impl LeanCurve {
    /// `RemapAngleRange`: nothing below `zero`, a smooth rise to `linear`, the angle itself above.
    pub fn apply(self, degrees: f32) -> f32 {
        let angle = short(degrees);
        let size = angle.abs();
        if size < self.zero {
            0.
        } else if size <= self.linear {
            let part = (size - self.zero) / (self.linear - self.zero);
            (simple_spline(part) * self.linear).copysign(angle)
        } else {
            angle
        }
    }
}

/// An angle the short way round, -180 to 180.
fn short(degrees: f32) -> f32 {
    (degrees + 180.).rem_euclid(360.) - 180.
}

fn between(to: Vec3, from: Vec3) -> Vec3 {
    (to - from).map(short)
}

/// `RemapViewAngles`: the seat's angles as the driver feels them. Near straight up or down the
/// roll stays as it is.
pub fn level(seat: Vec3) -> Vec3 {
    let pitch = PITCH.apply(seat.x);
    let roll = short(seat.z);
    let part = if short(seat.x).abs() > 60. {
        remap_clamped(pitch.abs(), (60., 80.), (1., 0.))
    } else {
        1.
    };
    Vec3::new(pitch, seat.y, roll + (ROLL.apply(roll) - roll) * part)
}

/// Where the driver looks, away from straight ahead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pitch: f32,
    yaw: f32,
    /// How long he has kept his hand off the mouse at the throttle.
    still: f32,
}

impl Look {
    pub fn turn(&mut self, (pitch, yaw): (f32, f32), throttle: f32, dt: f32) {
        self.pitch = (self.pitch + pitch).clamp(LOOK_PITCH.0, LOOK_PITCH.1);
        self.yaw = short(self.yaw + yaw);
        if pitch != 0. || yaw != 0. || throttle.abs() < 0.01 {
            self.still = 0.;
        } else {
            self.still += dt;
        }
        if self.still > CENTER_AFTER {
            self.pitch *= 1. - CENTER_PART;
            self.yaw *= 1. - CENTER_PART;
        }
    }

    /// The view's angles from a seat that points along `seat`.
    pub fn from(&self, seat: Vec3) -> Vec3 {
        let look = physics::angles(Vec3::new(self.pitch, self.yaw, 0.));
        quat_angles(physics::angles(level(seat)) * look)
    }
}

/// The eyes on their spring (`DampenForwardMotion`): 7 Hz, and never farther than a foot from
/// the seat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EyeSpring {
    eye: Vec3,
    seat: Vec3,
    velocity: Vec3,
}

const EYE_REACH: f32 = 12.;
/// `r_AirboatViewDampenFreq` 7 and `r_AirboatViewDampenDamp` 1 as stiffness and damping.
const STIFFNESS: f32 = 9. * 7. * 7.;
const DAMPING: f32 = 4.5 * 7.;

impl EyeSpring {
    pub fn at(seat: Vec3) -> Self {
        Self {
            eye: seat,
            seat,
            velocity: Vec3::ZERO,
        }
    }

    /// The eye this step: only along the view it is off the seat.
    pub fn step(&mut self, seat: Vec3, forward: Vec3, dt: f32) -> Vec3 {
        let speed = (seat - self.seat) / dt;
        self.seat = seat;
        let eye = self.eye + self.velocity * dt;
        let behind = seat - eye;
        if behind.length() > EYE_REACH {
            let back = if forward.dot(speed) >= 0. { -1. } else { 1. };
            self.eye = seat + forward * EYE_REACH * back;
            self.velocity = speed;
            return self.eye;
        }
        let soft = 1. / (1. + DAMPING * dt + STIFFNESS * dt * dt);
        let pull = behind * STIFFNESS + (speed - self.velocity) * (DAMPING + STIFFNESS * dt);
        self.velocity += pull * soft * dt;
        self.eye = eye;
        seat - forward * forward.dot(behind)
    }
}

/// The view's way from where it was to where an entry or exit animation has it. Its shape came
/// with the seat of @OrbitalMan's PR #5.
#[derive(Clone, Copy, Debug)]
pub struct Blend {
    start: f64,
    seconds: f32,
    from: Vec3,
    /// The angles last seen, how far they were off the animation's first, and what is left.
    angles: Vec3,
    error: Vec3,
    left: Vec3,
}

impl Blend {
    pub fn new((start, seconds): (f64, f32), view: (Vec3, Vec3), seat: Vec3) -> Self {
        let error = between(seat, view.1);
        Self {
            start,
            seconds: seconds.max(0.001),
            from: view.0,
            angles: view.1,
            error,
            left: error,
        }
    }

    /// Eye and angles at `now`. `seat` is where the animation has them, `end` where an exit
    /// leads. The error in the angles fades, or is gone sooner where the animation comes closer
    /// by itself, and never grows.
    pub fn view(&mut self, now: f64, seat: (Vec3, Vec3), end: Option<Vec3>) -> (Vec3, Vec3) {
        let part = simple_spline(((now - self.start) as f32 / self.seconds).clamp(0., 1.));
        let eye = match end {
            Some(end) => seat.0.lerp(end, part),
            None => self.from.lerp(seat.0, part),
        };
        let seat = level(seat.1);
        let (current, faded) = (between(seat, self.angles), self.error * (1. - part));
        for axis in 0..3 {
            for off in [current[axis], faded[axis]] {
                if off.abs() < self.left[axis].abs() {
                    self.left[axis] = off;
                }
            }
        }
        self.angles = seat - self.left;
        (eye, self.angles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_leans_do_not_reach_the_eyes() {
        assert_eq!(PITCH.apply(20.), 0.);
        assert_eq!(PITCH.apply(-24.9), 0.);
        assert!((PITCH.apply(60.) - 60.).abs() < 1e-3);
        assert_eq!(PITCH.apply(-75.), -75.);
        assert_eq!(PITCH.apply(355.), 0., "the short way round");
        let middle = PITCH.apply(42.5);
        assert!((middle - 30.).abs() < 1e-3, "{middle}");
        assert_eq!(level(Vec3::new(10., 70., -40.)), Vec3::new(0., 70., 0.));
    }

    #[test]
    fn the_view_turns_with_the_vehicle_and_stops_at_its_limits() {
        let mut look = Look::default();
        look.turn((60., 40.), 0., 0.015);
        let angles = look.from(Vec3::new(5., 100., 3.));
        assert!(
            (angles - Vec3::new(25., 140., 0.)).length() < 0.01,
            "{angles}"
        );
        look.turn((-200., 0.), 0., 0.015);
        let angles = look.from(Vec3::new(0., -90., 0.));
        assert!((angles.x + 85.).abs() < 0.01, "{angles}");
        assert!((angles.y + 50.).abs() < 0.01, "{angles}");
    }

    #[test]
    fn at_the_throttle_the_view_goes_back_to_the_bow() {
        let mut look = Look::default();
        look.turn((10., 90.), 1., 0.015);
        for _ in 0..95 {
            look.turn((0., 0.), 1., 0.015);
        }
        assert_eq!(look.yaw, 90., "not yet");
        for _ in 0..100 {
            look.turn((0., 0.), 1., 0.015);
        }
        assert!(look.yaw < 10. && look.yaw > 0., "{look:?}");
        look.turn((0., 60.), 1., 0.015);
        let yaw = look.yaw;
        for _ in 0..500 {
            look.turn((0., 0.), 0., 0.015);
        }
        assert_eq!(look.yaw, yaw, "it stays where a gliding driver looks");
    }

    #[test]
    fn the_eyes_give_way_to_a_start_and_catch_up() {
        let mut spring = EyeSpring::at(Vec3::ZERO);
        let (mut seat, mut speed, mut most) = (Vec3::ZERO, 0., 0f32);
        for tick in 0..400 {
            speed = if tick < 100 {
                speed + 430. * 0.015
            } else {
                speed
            };
            seat += Vec3::X * speed * 0.015;
            let eye = spring.step(seat, Vec3::X, 0.015);
            most = most.max(seat.x - eye.x);
        }
        let end = seat.x
            - spring
                .step(seat + Vec3::X * speed * 0.015, Vec3::X, 0.015)
                .x;
        assert!(most > 0.5 && most < 12., "{most}");
        assert!((end + speed * 0.015).abs() < 0.2, "{end}");
    }

    #[test]
    fn an_entry_leads_the_view_from_the_player_to_the_seat() {
        let (eye, angles) = (Vec3::new(50., 0., 0.), Vec3::new(20., 170., 0.));
        let seat = (Vec3::ZERO, Vec3::new(0., -170., 0.));
        let mut blend = Blend::new((5., 1.), (eye, angles), seat.1);
        let (at, turned) = blend.view(5., seat, None);
        assert!(
            at == eye && between(turned, angles).length() < 1e-3,
            "{turned}"
        );
        let (at, turned) = blend.view(5.5, seat, None);
        assert!((at.x - 25.).abs() < 1e-3, "{at}");
        assert!(short(turned.y - 180.).abs() < 1e-2, "{turned}");
        assert_eq!(blend.view(6., seat, None).0, seat.0);
        let out = Some(Vec3::Y * 80.);
        assert_eq!(blend.view(6., seat, out).0, Vec3::Y * 80.);
    }
}
