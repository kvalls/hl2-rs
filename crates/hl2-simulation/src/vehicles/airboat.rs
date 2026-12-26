//! The airboat (`CPropAirboat`, the physics library's ray-cast airboat controller): what the
//! driver's keys do, and the forces that move the boat.
//!
//! Four rays go down from the pontoons. Over ground they reach 0.35 m, over water 0.1 m, and the
//! bow's two lengthen with the speed, so that the boat planes. The fan pushes along the boat
//! whether it touches anything or not, the rudder turns it at any speed, and in the air it levels
//! itself. The numbers are the installed library's; like it, this counts in meters, kilograms
//! and seconds, and every force is per kilogram of the boat.

use glam::{Quat, Vec3};
use source_assets::vehicle_script::VehicleScript;

use super::{approach, remap_clamped, INCHES_PER_MILE_PER_HOUR};

pub mod gun;
pub mod looks;
pub mod sounds;

/// `AIRBOAT_LOCK_SPEED`, compared with the speed in whole miles per hour.
pub const LOCK_SPEED: f32 = 10.;
/// The controller lets the boat fall with this instead of the map's gravity (m/s²).
pub const GRAVITY: f32 = 9.81;
/// Meters.
pub(crate) const INCH: f32 = 0.0254;

/// The fan's thrust at full throttle, ahead and back (m/s²).
const THRUST: (f32, f32) = (11., 7.5);
/// Of the thrust left above the top speed, and from what multiple of it on nothing is.
const OVERSPEED: (f32, f32) = (0.1, 1.1);
/// The rays' reach over ground and over water.
const REACH: f32 = 0.35;
const WATER_REACH: f32 = 0.1;
/// What a pontoon point under water is lifted with: per inch of depth, and up to which depth.
const BUOYANCY: f32 = 28.448;
const DEEPEST: f32 = 0.41;
/// Drag on water by the square of the speed, on ground as friction: right, ahead, up.
const WATER_DRAG: Vec3 = Vec3::new(0.6, 0.005, 0.0025);
const GROUND_DRAG: Vec3 = Vec3::new(2., 1., 0.8);
const GROUND_GRIP: f32 = 9.81 * 0.6;
/// The rudder's turn at first and half a second later, and what works against a turn.
const RUDDER: (f32, f32) = (0.00045, 0.00225);
const TURN_DRAG: (f32, f32) = (0.001, 0.00004);
/// In the air the boat turns its bow this far up.
const NOSE_UP: f32 = 10. * std::f32::consts::PI / 180.;
/// By how much of the lean, its change per second, and at most (radians).
const PITCH_HELP: (f32, f32, f32) = (0.1, 0.04, 0.026_18);
const ROLL_HELP: (f32, f32, f32) = (0.2, 0.3, 0.034_907);
/// Slower off the ground than this, a jump is weak: no pitch help and half the thrust (m/s).
const JUMP_SPEED: f32 = 11.;

/// What the driver's keys ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// The attack key.
    pub fire: bool,
}

/// Throttle and steering from -1 to 1, steering positive to the right. The boat has no brake
/// pedal (`SetHasBrakePedal( false )`), so the jump key does nothing here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub throttle: f32,
    pub steering: f32,
    pub handbrake: bool,
}

impl Controls {
    /// `UpdateDriverControls`: the script names no throttle time, so the fan answers at once;
    /// the rudder moves at the script's rate and returns without a key. `speed` in inches per
    /// second.
    pub fn drive(&mut self, keys: Keys, speed: f32, script: &VehicleScript, dt: f32) {
        self.throttle = match (keys.forward, keys.back) {
            (true, _) => 1.,
            (_, true) => -1.,
            _ => 0.,
        };
        self.handbrake = false;
        let steering = &script.params.steering;
        let mph = speed.abs() / INCHES_PER_MILE_PER_HOUR;
        let range = (steering.speed_slow, steering.speed_fast);
        let rests = (steering.rest_rate_slow, steering.rest_rate_fast);
        let mut rest = remap_clamped(mph, range, rests);
        if !(keys.left || keys.right) {
            self.steering = approach(0., self.steering, rest * dt);
            return;
        }
        if keys.forward && !keys.back {
            rest *= steering.throttle_rest_rate_factor;
        }
        let target = if keys.left { -1f32 } else { 1. };
        let mut rate = remap_clamped(mph, range, (steering.rate_slow, steering.rate_fast));
        // Over to the other side it goes at the rate of return, if that is faster. The middle
        // counts as the right side.
        if (target < 0.) != (self.steering < 0.) {
            rate = rate.max(rest);
        }
        if keys.back {
            rate *= steering.brake_rate_factor;
        }
        self.steering = approach(target, self.steering, rate * dt);
    }

    /// `ResetControls`, when the engine goes off.
    pub fn reset(&mut self) {
        *self = Self {
            handbrake: true,
            ..Self::default()
        };
    }
}

/// The boat's body in the world: inches, and radians per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub origin: Vec3,
    pub rotation: Quat,
    /// Of the center of mass.
    pub velocity: Vec3,
    pub spin: Vec3,
    pub center: Vec3,
}

impl Motion {
    /// Vehicles look along their Y axis (`CPropVehicleDriveable::GetVectors`).
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Z
    }

    /// Along the boat, negative backwards.
    pub fn speed(&self) -> f32 {
        self.velocity.dot(self.forward())
    }

    fn velocity_at(&self, point: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(point - self.center)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Water,
    Ground { friction: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub point: Vec3,
    pub normal: Vec3,
    pub surface: Surface,
}

/// What the boat can feel around it (`IPhysicsGameTrace`).
pub trait Surroundings {
    /// The first solid thing or water surface between two points.
    fn ray(&self, start: Vec3, end: Vec3) -> Option<Contact>;
    /// How far a point is under water, in inches; 0 outside.
    fn depth(&self, point: Vec3) -> f32;
}

/// The impulses of one step per kilogram of the boat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Push {
    /// Where (inches, world), and by how much (m/s).
    pub at: Vec<(Vec3, Vec3)>,
    /// At the center of mass.
    pub center: Vec3,
    /// Turning, m²/s about the world's axes.
    pub turn: Vec3,
}

/// What of the boat stays the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Hull {
    /// Where the rays start in the boat's space: front left, front right, rear left, rear right.
    points: [Vec3; 4],
    spring: f32,
    /// Against stretching and against squeezing.
    damping: (f32, f32),
    pub top_speed: f32,
    top_reverse: f32,
    /// How far the script lets the rudder turn, radians.
    rudder: f32,
}

impl Hull {
    /// `points` are the model's `raytrace_*` attachments.
    pub fn new(script: &VehicleScript, points: [Vec3; 4]) -> Self {
        let params = &script.params;
        let axle = params.axles.first().cloned().unwrap_or_default();
        let springs = axle.suspension;
        Self {
            points,
            spring: springs.spring_constant,
            damping: (springs.spring_damping, springs.spring_damping_compression),
            top_speed: params.engine.max_speed * INCHES_PER_MILE_PER_HOUR,
            top_reverse: params.engine.max_reverse_speed * INCHES_PER_MILE_PER_HOUR,
            rudder: params.steering.degrees_slow.to_radians(),
        }
    }
}

/// What a pontoon point feels this step.
#[derive(Clone, Copy, Debug)]
struct Pontoon {
    start: Vec3,
    /// Meters.
    reach: f32,
    contact: Option<Contact>,
    depth: f32,
}

impl Pontoon {
    fn on_water(&self) -> bool {
        (self.contact).is_some_and(|contact| contact.surface == Surface::Water)
    }

    /// The spring that carries this corner, or the water it is in.
    fn carry(&self, hull: &Hull, motion: &Motion, dt: f32, push: &mut Push) {
        let Some(contact) = self.contact else {
            if self.depth > 0. {
                let at = self.start - motion.up() * self.reach / INCH;
                let lift = BUOYANCY * self.depth.min(DEEPEST);
                push.at.push((at, Vec3::Z * lift * dt));
            }
            return;
        };
        let squeezed = self.reach - contact.point.distance(self.start) * INCH;
        if squeezed <= 0. {
            return;
        }
        let slope = 1.1 / (contact.normal.dot(motion.up()).abs() + 0.1);
        let rising = motion.velocity_at(contact.point).dot(contact.normal) * INCH;
        let damping = if rising > 0. {
            hull.damping.0
        } else {
            hull.damping.1
        };
        let lift = hull.spring * squeezed * slope.min(3.) - damping * rising;
        let impulse = contact.normal * lift.max(0.) * dt;
        push.at.push((contact.point, impulse));
    }
}

/// The boat's state from step to step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boat {
    pub controls: Controls,
    airborne: bool,
    weak_jump: bool,
    /// How long the rudder is held to this side, and where it was.
    held: f32,
    rudder: f32,
    reversing: bool,
    /// The leans of the last step.
    pitch: f32,
    roll: f32,
}

impl Boat {
    /// One step of `clock`'s second value at the time of its first.
    pub fn step(
        &mut self,
        hull: &Hull,
        motion: &Motion,
        around: &impl Surroundings,
        (time, dt): (f64, f32),
    ) -> Push {
        let thrust = self.thrust(hull, motion.speed());
        let pontoons = feel(hull, motion, around, (thrust != 0., time));
        let touching = pontoons.iter().any(|pontoon| pontoon.contact.is_some());
        self.leave_ground(touching, motion.velocity.length() * INCH);
        let mut push = Push::default();
        for pontoon in &pontoons {
            pontoon.carry(hull, motion, dt, &mut push);
        }
        push.center = drag(&pontoons, motion, dt) + self.fan(thrust, motion) * dt;
        push.turn = motion.up() * self.turn(hull, thrust, motion, dt);
        push.turn += motion.rotation * self.level(motion, touching, dt);
        push
    }

    /// The controls' thrust in m/s². Above the top speed hardly any is left.
    fn thrust(&self, hull: &Hull, speed: f32) -> f32 {
        let throttle = self.controls.throttle;
        if self.controls.handbrake || throttle == 0. {
            return 0.;
        }
        let over = |top: f32| speed.abs() / top.max(1.);
        if throttle > 0. {
            let left = match over(hull.top_speed) {
                over if over <= 1. => 1.,
                over if over <= OVERSPEED.1 => OVERSPEED.0,
                _ => 0.,
            };
            throttle * left * THRUST.0
        } else if over(hull.top_reverse) > 1. {
            throttle * OVERSPEED.0 * THRUST.1
        } else {
            throttle * THRUST.1
        }
    }

    fn leave_ground(&mut self, touching: bool, speed: f32) {
        if touching {
            (self.airborne, self.weak_jump) = (false, false);
        } else if !self.airborne {
            (self.airborne, self.weak_jump) = (true, speed < JUMP_SPEED);
        }
    }

    /// The fan does not push the boat up a wall.
    fn fan(&self, thrust: f32, motion: &Motion) -> Vec3 {
        let weak = self.weak_jump || self.airborne && thrust < 0.;
        let ahead = motion.forward() * thrust * if weak { 0.5 } else { 1. };
        let climb = motion.forward().z * thrust.signum();
        ahead * if climb > 0.5 { 1. - climb } else { 1. }
    }

    /// The rudder and the drag of the turn, about the boat's up axis.
    fn turn(&mut self, hull: &Hull, thrust: f32, motion: &Motion, dt: f32) -> f32 {
        let angle = self.controls.steering * hull.rudder;
        // Driving backwards it works the other way round, until the boat goes ahead again.
        if angle == 0. || thrust != 0. {
            if thrust < 0. {
                self.reversing = true;
            } else if thrust > 0. || motion.speed() > 0. {
                self.reversing = false;
            }
        }
        let angle = if self.reversing { -angle } else { angle };
        let mut force = 0.;
        if angle.abs() > 0.01 {
            if self.rudder.abs() < 0.01 || (angle < 0.) != (self.rudder < 0.) {
                self.held = 0.;
            }
            force = angle.signum() * remap_clamped(self.held, (0., 0.5), RUDDER);
            self.held += dt;
        }
        self.rudder = angle;
        // To the right is clockwise from above.
        let spin = -motion.spin.dot(motion.up());
        let drag = spin * TURN_DRAG.0 + spin * spin.abs() * TURN_DRAG.1;
        (drag - force) / dt
    }

    /// `DoSimulationKeepUprightPitch` and `...Roll`: in the air, back to a level boat with its
    /// bow a little up. In the boat's space.
    fn level(&mut self, motion: &Motion, touching: bool, dt: f32) -> Vec3 {
        let (sin, cos) = NOSE_UP.sin_cos();
        let goal = Vec3::new(0., sin, cos);
        let up = motion.rotation.inverse() * Vec3::Z;
        let help = |(axis, lean): (Vec3, f32), before: f32, by: (f32, f32, f32)| {
            let turn = lean * by.0 + (lean - before) / dt * by.1;
            axis * turn.clamp(-by.2, by.2)
        };
        let mut turn = Vec3::ZERO;
        if !self.weak_jump {
            let pitch = lean(goal, up.with_x(0.));
            if !touching {
                turn += help(pitch, self.pitch, PITCH_HELP);
            }
            self.pitch = pitch.1;
        }
        let roll = lean(goal, up.with_z(cos));
        if !touching && roll.1 >= NOSE_UP {
            turn += help(roll, self.roll, ROLL_HELP);
        }
        self.roll = roll.1;
        turn
    }
}

/// How far `up` is from `goal`, and the axis that turns the boat back.
fn lean(goal: Vec3, up: Vec3) -> (Vec3, f32) {
    let up = up.normalize_or(goal);
    let across = goal.cross(up);
    let angle = across.length().atan2(goal.dot(up));
    (across.normalize_or_zero(), angle)
}

/// The rays down from the pontoons.
fn feel(
    hull: &Hull,
    motion: &Motion,
    around: &impl Surroundings,
    (driven, time): (bool, f64),
) -> [Pontoon; 4] {
    let down = -motion.up() / INCH;
    let starts = hull.points.map(|p| motion.origin + motion.rotation * p);
    let wet = starts.map(|start| around.depth(start + down * REACH) > 0.);
    let bow_wet = wet[0] && wet[1];
    // With the bow on water its rays grow to their full reach at 10 m/s, half without throttle.
    let plane = (motion.speed() * INCH / 10.).clamp(0., 1.) * if driven { 1. } else { 0.5 };
    let speed = motion.velocity.length() * INCH;
    std::array::from_fn(|i| {
        let start = starts[i];
        let reach = match (wet[i], i < 2, bow_wet) {
            (false, ..) => REACH,
            (_, true, true) => WATER_REACH + (REACH - WATER_REACH) * plane + wave(i, speed, time),
            (_, true, false) => WATER_REACH + wave(i, speed, time),
            _ => WATER_REACH,
        };
        let depth = around.depth(start);
        // A point under water is lifted by its depth, not by a ray.
        let contact = (depth <= 0.)
            .then(|| around.ray(start, start + down * reach))
            .flatten();
        Pontoon {
            start,
            reach,
            contact,
            depth,
        }
    })
}

/// How far the water rocks a side of the bow: 3 cm at rest, 1 cm from 15 m/s on, and at low
/// speed the two sides one after the other.
fn wave(side: usize, speed: f32, time: f64) -> f32 {
    let part = (speed / 15.).clamp(0., 1.);
    let behind = if part < 0.3 { side as f64 * 1.5 } else { 0. };
    ((time + behind) * 1.5).sin() as f32 * (0.01 + 0.02 * (1. - part))
}

/// What water and ground take of the speed.
fn drag(pontoons: &[Pontoon; 4], motion: &Motion, dt: f32) -> Vec3 {
    let local = motion.rotation.inverse() * motion.velocity * INCH;
    let speed = local.length();
    let mut change = Vec3::ZERO;
    if pontoons.iter().any(Pontoon::on_water) {
        change -= local * WATER_DRAG * speed * dt;
    }
    let grounds = pontoons.iter().filter_map(|pontoon| match pontoon.contact {
        Some(Contact {
            surface: Surface::Ground { friction },
            ..
        }) => Some(friction),
        _ => None,
    });
    let (count, friction) = grounds.fold((0, 0.), |(n, sum), friction| (n + 1, sum + friction));
    if count > 0 && speed > 0. {
        let grip = GROUND_GRIP * friction / count as f32 * dt / speed;
        // It stops the boat but does not throw it back.
        change -= local * (GROUND_DRAG * grip).min(Vec3::ONE);
    }
    motion.rotation * change
}

#[cfg(test)]
mod tests;
