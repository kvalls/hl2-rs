//! The airboat (`CPropAirboat`).
//!
//! Its controller is part of the closed physics library, so the forces here are a model of our own
//! over the numbers of `scripts/vehicles/airboat.txt`: four pontoon points carry the boat on springs
//! over water and ground, the fan pushes along the boat, and the hull resists sliding sideways.

use glam::{Quat, Vec3};

use super::script::VehicleScript;
use super::{approach, remap_clamped, INCHES_PER_MILE_PER_HOUR};

/// `AIRBOAT_LOCK_SPEED`: faster than this nobody gets in or out.
pub const LOCK_SPEED: f32 = 10.;
/// How fast the throttle follows the keys, per second (guessed from the car's rate).
const THROTTLE_RATE: f32 = 4.;
/// Inches per meter: the springs of the script count in meters.
const INCHES_PER_METER: f32 = 39.37;
/// How much of the sideways speed the hull takes away per second (guessed).
const SIDE_GRIP_WATER: f32 = 1.2;
const SIDE_GRIP_GROUND: f32 = 2.;
/// Turning: degrees per second at full rudder, and how fast the boat gets there (guessed).
const TURN_RATE: f32 = 95.;
const TURN_RESPONSE: f32 = 3.;
/// The fan alone brings the boat to its top speed in about this many seconds (guessed).
const SPEED_UP_TIME: f32 = 1.4;
/// Without the fan the hull slows down by this part per second (guessed).
const DRAG_WATER: f32 = 0.35;
const DRAG_GROUND: f32 = 1.4;

/// The driver's keys of one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// The jump key.
    pub brake: bool,
}

/// `vehicle_controlparams_t`: throttle and steering from -1 to 1, steering positive to the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub throttle: f32,
    pub steering: f32,
    pub handbrake: bool,
}

impl Controls {
    /// `UpdateDriverControls`: throttle and rudder follow the keys; a rudder without a key returns.
    /// `speed` is in inches per second.
    pub fn drive(&mut self, keys: Keys, speed: f32, script: &VehicleScript, dt: f32) {
        let steering = &script.steering;
        let mph = speed.abs() / INCHES_PER_MILE_PER_HOUR;
        let range = (steering.slow_speed, steering.fast_speed);
        let rest = remap_clamped(mph, range, steering.rest_rate);
        let target = f32::from(i8::from(keys.right) - i8::from(keys.left));
        let turns = keys.right || keys.left;
        let mut rate = if turns {
            remap_clamped(mph, range, steering.rate)
        } else {
            rest
        };
        // Against the present side the rudder first comes back at the rest rate, if that is faster.
        if turns && target * self.steering < 0. {
            rate = rate.max(rest);
        }
        if turns && keys.back {
            rate *= steering.brake_rate_factor;
        } else if turns && keys.forward {
            rate *= steering.throttle_rate_factor;
        }
        self.steering = approach(target, self.steering, rate * dt);
        let wanted = f32::from(i8::from(keys.forward) - i8::from(keys.back));
        if wanted * self.throttle < 0. {
            self.throttle = 0.;
        }
        self.throttle = approach(wanted, self.throttle, THROTTLE_RATE * dt);
        self.handbrake = keys.brake;
    }
}

/// The boat as a rigid body, in the units of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub origin: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    /// Radians per second in world space.
    pub spin: Vec3,
}

impl Motion {
    /// Vehicles look along their Y axis (`CPropVehicleDriveable::GetVectors`).
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Z
    }

    /// Speed along the boat, negative backwards.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.forward())
    }

    fn velocity_at(&self, offset: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(offset)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Water,
    Ground,
}

/// What a pontoon point finds below itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// From the point down to the surface; negative when the point is below the water.
    pub distance: f32,
    pub normal: Vec3,
    pub surface: Surface,
}

/// The change of motion of one tick, per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub acceleration: Vec3,
    /// Radians per second squared, in world space.
    pub angular: Vec3,
}

/// The parts of the boat that carry it.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    /// Pontoon points in the boat's space: front left, front right, rear left, rear right.
    pub points: [Vec3; 4],
    /// Reach below a point.
    pub reach: f32,
    pub mass_center: Vec3,
    /// Radius of gyration squared per axis (right, forward, up), inches squared.
    pub gyration: Vec3,
    pub spring: f32,
    pub damping_out: f32,
    pub damping_in: f32,
    pub top_speed: f32,
    pub top_reverse: f32,
}

impl Hull {
    /// `points` are the model's wheel attachments, `size` the box of its collision model.
    pub fn new(script: &VehicleScript, points: [Vec3; 4], size: Vec3) -> Self {
        let axle = script.axles.first().cloned().unwrap_or_default();
        let square = size * size;
        Self {
            points,
            reach: axle.wheel_radius,
            mass_center: script.body.mass_center.unwrap_or(Vec3::ZERO),
            gyration: Vec3::new(
                square.y + square.z,
                square.x + square.z,
                square.x + square.y,
            ) / 12.,
            spring: axle.spring_constant,
            damping_out: axle.spring_damping,
            damping_in: axle.spring_damping_compression,
            top_speed: script.max_speed(),
            top_reverse: script.max_reverse_speed(),
        }
    }

    /// The forces of one tick. `probe` looks straight down from a world position.
    pub fn push(
        &self,
        motion: &Motion,
        controls: Controls,
        mut probe: impl FnMut(Vec3) -> Option<Contact>,
    ) -> Push {
        let center = motion.origin + motion.rotation * self.mass_center;
        let mut push = Push::default();
        let mut wet = 0;
        let mut dry = 0;
        for point in self.points {
            let at = motion.origin + motion.rotation * point;
            let Some(contact) = probe(at).filter(|contact| contact.distance < self.reach) else {
                continue;
            };
            match contact.surface {
                Surface::Water => wet += 1,
                Surface::Ground => dry += 1,
            }
            let offset = at - center;
            let depth = (self.reach - contact.distance).min(self.reach * 2.) / INCHES_PER_METER;
            let rising = motion.velocity_at(offset).dot(contact.normal) / INCHES_PER_METER;
            let damping = if rising < 0. {
                self.damping_in
            } else {
                self.damping_out
            };
            let lift = (self.spring * depth - damping * rising).max(0.) * INCHES_PER_METER;
            self.add(&mut push, motion, offset, contact.normal * lift);
        }
        self.slide(&mut push, motion, controls, wet, dry);
        push
    }

    /// Adds an acceleration that acts at `offset` from the center of mass.
    fn add(&self, push: &mut Push, motion: &Motion, offset: Vec3, acceleration: Vec3) {
        push.acceleration += acceleration;
        let torque = motion.rotation.inverse() * offset.cross(acceleration);
        push.angular += motion.rotation * (torque / self.gyration);
    }

    /// Fan, rudder and the resistance of water and ground.
    fn slide(&self, push: &mut Push, motion: &Motion, controls: Controls, wet: u32, dry: u32) {
        let touching = wet + dry;
        if touching == 0 {
            return;
        }
        let part = touching as f32 / 4.;
        let mix =
            |water: f32, ground: f32| (water * wet as f32 + ground * dry as f32) / touching as f32;
        let forward = (motion.forward() * Vec3::new(1., 1., 0.)).normalize_or_zero();
        let side = forward.cross(Vec3::Z);
        let speed = motion.velocity.dot(forward);
        let drag = mix(DRAG_WATER, DRAG_GROUND);
        let top = if controls.throttle < 0. {
            self.top_reverse
        } else {
            self.top_speed
        };
        // The fan pushes toward its share of the top speed and never brakes a faster boat.
        let wanted = top * controls.throttle;
        let fan = if controls.throttle == 0. || (speed / wanted) >= 1. {
            0.
        } else {
            top.copysign(wanted) / SPEED_UP_TIME * (1. - (speed / wanted).max(-1.) * 0.5)
        };
        let rolling = if controls.throttle == 0. || controls.handbrake {
            -speed * if controls.handbrake { drag * 3. } else { drag }
        } else {
            0.
        };
        let drift = -motion.velocity.dot(side) * mix(SIDE_GRIP_WATER, SIDE_GRIP_GROUND);
        push.acceleration += (forward * (fan + rolling) + side * drift) * part;
        let turn = -controls.steering * TURN_RATE.to_radians() * self.rudder(speed, controls);
        let spin = motion.spin.dot(motion.up());
        push.angular += motion.up() * (turn - spin) * TURN_RESPONSE * part;
    }

    /// The rudders work in the stream of the fan and, weaker, with the speed of the boat.
    fn rudder(&self, speed: f32, controls: Controls) -> f32 {
        let stream = (speed / self.top_speed).clamp(-1., 1.);
        let fan = controls.throttle.abs().max(stream.abs() * 0.6);
        if controls.throttle < 0. || (controls.throttle == 0. && speed < 0.) {
            -fan
        } else {
            fan
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::script;
    use super::*;

    const TICK: f32 = 0.015;
    const GRAVITY: f32 = 600.;

    fn hull() -> (Hull, VehicleScript) {
        let script = script::parse(script::tests::BOAT).unwrap();
        let points = [
            Vec3::new(-30., 40., 0.),
            Vec3::new(30., 40., 0.),
            Vec3::new(-30., -60., 0.),
            Vec3::new(30., -60., 0.),
        ];
        let hull = Hull::new(&script, points, Vec3::new(80., 160., 70.));
        (hull, script)
    }

    fn still(height: f32) -> Motion {
        Motion {
            origin: Vec3::Z * height,
            rotation: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
        }
    }

    /// A flat surface at height 0 and a plain integrator in the place of the physics library.
    fn run(motion: &mut Motion, surface: Surface, keys: Keys, ticks: usize) -> Controls {
        let (hull, script) = hull();
        let mut controls = Controls::default();
        for _ in 0..ticks {
            controls.drive(keys, motion.speed(), &script, TICK);
            let push = hull.push(motion, controls, |at| {
                Some(Contact {
                    distance: at.z,
                    normal: Vec3::Z,
                    surface,
                })
            });
            motion.velocity += (push.acceleration - Vec3::Z * GRAVITY) * TICK;
            motion.spin += push.angular * TICK;
            motion.origin += motion.velocity * TICK;
            motion.rotation =
                (Quat::from_scaled_axis(motion.spin * TICK) * motion.rotation).normalize();
        }
        controls
    }

    #[test]
    fn the_boat_floats_level_at_the_height_its_springs_give() {
        let mut motion = still(12.);
        run(&mut motion, Surface::Water, Keys::default(), 600);
        assert!(motion.velocity.length() < 1., "{motion:?}");
        assert!(motion.up().z > 0.99, "{motion:?}");
        // Four springs of 60 per kilogram and meter against 600 inches per second squared.
        assert!((7. ..8.5).contains(&motion.origin.z), "{motion:?}");
    }

    #[test]
    fn full_throttle_reaches_the_top_speed_of_the_script_and_no_more() {
        let mut motion = still(8.);
        let keys = Keys {
            forward: true,
            ..Default::default()
        };
        run(&mut motion, Surface::Water, keys, 800);
        let speed = motion.speed();
        assert!((500. ..=530.).contains(&speed), "{speed}");
        let mut back = still(8.);
        let keys = Keys {
            back: true,
            ..Default::default()
        };
        run(&mut back, Surface::Water, keys, 800);
        assert!((-353. ..-330.).contains(&back.speed()), "{back:?}");
    }

    #[test]
    fn the_right_key_turns_a_driving_boat_to_the_right() {
        let mut motion = still(8.);
        let keys = Keys {
            forward: true,
            right: true,
            ..Default::default()
        };
        let controls = run(&mut motion, Surface::Water, keys, 40);
        assert_eq!(controls.steering, 1.);
        assert!(motion.forward().x > 0.2, "{motion:?}");
        assert!(motion.up().z > 0.95, "{motion:?}");
    }

    #[test]
    fn ground_stops_the_boat_sooner_than_water() {
        let coast = |surface| {
            let mut motion = still(8.);
            motion.velocity = Vec3::Y * 400.;
            run(&mut motion, surface, Keys::default(), 100);
            motion.speed()
        };
        assert!(coast(Surface::Ground) < coast(Surface::Water) * 0.5);
    }

    #[test]
    fn a_boat_in_the_air_only_falls() {
        let (hull, _) = hull();
        let full = Controls {
            throttle: 1.,
            steering: 1.,
            handbrake: false,
        };
        assert_eq!(hull.push(&still(200.), full, |_| None), Push::default());
    }

    #[test]
    fn a_released_rudder_returns_and_a_new_direction_starts_at_zero() {
        let (_, script) = hull();
        let mut controls = Controls {
            throttle: 1.,
            steering: 1.,
            handbrake: false,
        };
        controls.drive(Keys::default(), 0., &script, 0.05);
        assert!((controls.steering - 0.7).abs() < 1e-5, "{controls:?}");
        let back = Keys {
            back: true,
            ..Default::default()
        };
        controls.drive(back, 0., &script, 0.05);
        assert!((controls.throttle + 0.2).abs() < 1e-5, "{controls:?}");
    }
}
