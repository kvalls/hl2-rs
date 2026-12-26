//! The car controller of vehicles on wheels: steering, engine, gears, boost and brakes as in
//! VPhysics' CVehicleController (rules read in the installed vphysics.dll), with the numbers of
//! the vehicle's script. IVP's solver of real wheels is closed, so the suspension and the tires
//! are modelled here: every wheel is a ball that hangs on a spring along the body's vertical
//! axis, and the friction of all tires is solved together, once per tick before the bodies move.
use super::remap_clamped;
use crate::physics::{vehicles::WheelHit, Physics};
use glam::{Mat3, Vec2, Vec3};
use rapier3d::prelude::RigidBodyHandle;
use source_assets::vehicle_script::{VehicleAxle, VehicleParams};
use std::f32::consts::TAU;

/// HL2IVP_FACTOR: meters in a unit.
const METERS: f32 = 0.0254;
/// The controller's m/s in one mph of a script.
const MPH: f32 = 0.44707;
/// One mph of a script in units/s.
pub const MPH_TO_UNITS: f32 = MPH / METERS;
/// sv_gravity 600 in m/s^2.
pub(super) const GRAVITY: f32 = 600. * METERS;
/// Watts in a horsepower times seconds in a minute, the controller's own constant.
const HORSEPOWER_PER_MINUTE: f32 = 745. * 60.;
/// Both wheels of an axle share its torque.
const WHEEL_SHARE: f32 = 0.5;
/// Beyond the top speed a tenth of the throttle is left.
const OVERSPEED_THROTTLE: f32 = 0.1;
/// The engine's drag when neither throttle nor brake is held.
const COASTING_BRAKE: f32 = 0.1;
/// The handbrake counts as braking above this speed (mph).
const HANDBRAKE_SPEED: f32 = 6.;
/// Rounds of the tires' friction solver.
const FRICTION_ROUNDS: usize = 12;

/// vehicle_controlparams_t.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// -1 to 1.
    pub throttle: f32,
    /// -1 full left to 1 full right.
    pub steering: f32,
    pub brake: f32,
    pub boost: f32,
    pub handbrake: bool,
    pub handbrake_left: bool,
    pub handbrake_right: bool,
    pub analog_steering: bool,
}
/// vehicle_operatingparams_t: what the controller tells the game.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Operating {
    /// Units/s along the car's front.
    pub speed: f32,
    pub engine_rpm: f32,
    pub gear: usize,
    /// Seconds until the next boost is ready, the running one included.
    pub boost_delay: f32,
    /// Percent of the boost that is ready.
    pub boost_time_left: i32,
    /// Units/s of the fastest slipping tire.
    pub skid_speed: f32,
    /// Degrees, right positive.
    pub steering_angle: f32,
    pub wheels_in_contact: usize,
    pub torque_boosting: bool,
}
/// VEHICLE_TIRE_*: which material the tires have now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tires {
    #[default]
    Normal,
    Braking,
    PowerSlide,
}
/// Where a wheel stands.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vec3,
    pub normal: Vec3,
    pub entity: Option<usize>,
    /// Units/s that the tire slips over the ground.
    pub slip: f32,
}
/// One wheel, in the order front left, front right, rear left, rear right.
#[derive(Clone, Debug, Default)]
pub struct Wheel {
    /// Its center in the body's space with the spring unloaded.
    pub anchor: Vec3,
    /// How far up the body it can go (units).
    pub travel: f32,
    /// How far up it is.
    pub lift: f32,
    /// Its turning rate, radians/s, forward positive.
    pub rate: f32,
    /// Degrees that it has turned, 0 to 360.
    pub spin: f32,
    pub contact: Option<Contact>,
    /// The handbrake holds it.
    pub locked: bool,
    /// What turns it, and the most that a brake holds it with (N m).
    torque: f32,
    brake: f32,
}
impl Wheel {
    /// One that hangs at `anchor` and can go up by `travel`.
    pub fn new(anchor: Vec3, travel: f32) -> Self {
        Self {
            anchor,
            travel,
            ..Self::default()
        }
    }
}
/// Friction of an axle's tire materials (normal, braking, skidding).
#[derive(Clone, Copy, Debug)]
pub struct TireFriction(pub [f32; 3]);

/// A car's controller and wheels; the body belongs to the physics world, which leaves its gravity
/// to the car: what holds it up then cancels it exactly, and a car at rest stands still.
#[derive(Clone, Debug)]
pub struct Car {
    pub body: RigidBodyHandle,
    pub params: VehicleParams,
    /// Mass of the body without the wheels, kg.
    body_mass: f32,
    pub wheels: Vec<Wheel>,
    frictions: Vec<TireFriction>,
    pub operating: Operating,
    pub tires: Tires,
    /// CVehicleController::SetEngineDisabled: no throttle, and the handbrake is on.
    pub engine_disabled: bool,
}

/// The body's motion while forces are summed up, in meters.
struct Motion {
    linear: Vec3,
    angular: Vec3,
    inverse_mass: f32,
    inverse_inertia: Mat3,
}
impl Motion {
    fn at(&self, arm: Vec3) -> Vec3 {
        self.linear + self.angular.cross(arm)
    }
    fn push(&mut self, impulse: Vec3, arm: Vec3) {
        self.linear += impulse * self.inverse_mass;
        self.angular += self.inverse_inertia * arm.cross(impulse);
    }
    /// The speed along `axis` that a unit of impulse at `arm` gives.
    fn give(&self, axis: Vec3, arm: Vec3) -> f32 {
        let turn = arm.cross(axis);
        self.inverse_mass + turn.dot(self.inverse_inertia * turn)
    }
}
/// A tire on the ground during one tick.
struct Tire {
    wheel: usize,
    forward: Vec3,
    side: Vec3,
    /// From the mass center to the ground and to where the axle takes the drive.
    ground: Vec3,
    hub: Vec3,
    /// The most friction impulse it can pass on.
    limit: f32,
    radius: f32,
    inverse_inertia: f32,
    given: Vec2,
    /// What its brake has done.
    held: f32,
}

impl Car {
    /// `anchors` and `travels` per wheel from the model's attachments, `frictions` per axle.
    pub fn new(
        body: RigidBodyHandle,
        params: VehicleParams,
        body_mass: f32,
        wheels: Vec<Wheel>,
        frictions: Vec<TireFriction>,
    ) -> Self {
        Self {
            body,
            params,
            body_mass,
            wheels,
            frictions,
            operating: Operating {
                boost_time_left: 100,
                ..Operating::default()
            },
            tires: Tires::Normal,
            engine_disabled: false,
        }
    }
    fn axle(&self, wheel: usize) -> &VehicleAxle {
        &self.params.axles[wheel / self.params.wheels_per_axle.max(1)]
    }
    /// Top speed in units/s: the engine's, or the boost's.
    pub fn max_speed(&self, boosting: bool) -> f32 {
        let engine = &self.params.engine;
        let mph = if boosting {
            engine.boost_max_speed
        } else {
            engine.max_speed
        };
        mph * MPH_TO_UNITS
    }
    /// The boost runs now: its delay starts only after it.
    pub fn is_boosting(&self) -> bool {
        self.operating.boost_delay - self.params.engine.boost_delay > 0.
    }
    /// CVehicleController::CalcSteeringAngle: the wheels' angle in degrees at a speed in mph.
    pub fn steering_degrees(&self, mph: f32, steering: f32, analog: bool) -> f32 {
        let (s, speed) = (&self.params.steering, mph * MPH_TO_UNITS);
        let (max, boost) = (self.max_speed(false), self.max_speed(true));
        let cone = if speed > max {
            remap_clamped(speed, (max, boost), (s.degrees_fast, s.degrees_boost))
        } else {
            remap_clamped(
                mph,
                (s.speed_slow, s.speed_fast),
                (s.degrees_slow, s.degrees_fast),
            )
        };
        if s.exponent == 0. {
            return cone * steering;
        }
        let turned = steering.abs().powf(s.exponent) * if steering < 0. { -1. } else { 1. };
        if analog {
            (turned * s.degrees_slow).clamp(-cone, cone)
        } else {
            turned * cone
        }
    }
    /// UpdateEngineTransmission: the automatic gears, by the mean speed of the wheels.
    fn shift(&mut self, throttle: f32) {
        let engine = &self.params.engine;
        if !engine.auto_transmission || engine.gears.is_empty() {
            return;
        }
        let mean =
            self.wheels.iter().map(|w| w.rate.abs()).sum::<f32>() / self.wheels.len().max(1) as f32;
        let rpm = |gear: usize| mean / TAU * 60. * engine.axle_ratio * engine.gears[gear];
        let mut gear = self.operating.gear.min(engine.gears.len() - 1);
        while throttle > 0. && gear + 1 < engine.gears.len() && rpm(gear) > engine.shift_up_rpm {
            gear += 1;
        }
        while gear > 0 && rpm(gear) < engine.shift_down_rpm {
            gear -= 1;
        }
        self.operating.gear = gear;
        self.operating.engine_rpm = rpm(gear);
    }
    /// The boost's countdown (activate_booster, update_booster) and whether the engine is
    /// asked for the boost's speed.
    fn boost(&mut self, boost: f32, dt: f32) -> bool {
        let engine = &self.params.engine;
        let op = &mut self.operating;
        let total = engine.boost_duration + engine.boost_delay;
        if boost > 0. && op.boost_delay <= 0. {
            op.boost_delay = total;
        }
        op.boost_delay = (op.boost_delay - dt).max(0.);
        op.torque_boosting = boost > 0. && engine.torque_boost;
        if total > 0. {
            op.boost_time_left = (100. - op.boost_delay / total * 100.) as i32;
        }
        op.torque_boosting
    }
    /// UpdateEngine: the torque of every wheel (N m, forward positive).
    fn drive(&mut self, controls: &Controls, mut throttle: f32, mut brake: f32, boost: bool) {
        self.shift(throttle);
        let engine = &self.params.engine;
        let (speed, max) = (self.operating.speed, self.max_speed(boost).max(1.));
        let fast = speed.abs();
        if throttle > 0. && fast > max {
            let over = fast / max;
            if over <= engine.autobrake_speed_gain || self.operating.wheels_in_contact != 0 {
                throttle *= OVERSPEED_THROTTLE;
            } else {
                (throttle, brake) = (0., (over - 1.) * engine.autobrake_speed_factor);
            }
        }
        if throttle < 0. && !boost && fast > engine.max_reverse_speed * MPH_TO_UNITS {
            throttle *= OVERSPEED_THROTTLE;
        }
        let largest = self
            .params
            .axles
            .iter()
            .map(|a| a.wheel.radius * METERS)
            .fold(0., f32::max);
        // The force at the wheels for the engine's power at its highest speed.
        let mut force = 0.;
        if engine.max_rpm > self.operating.engine_rpm && largest > 0. {
            let gear = engine.gears.get(self.operating.gear).unwrap_or(&1.);
            force = engine.horsepower * throttle * HORSEPOWER_PER_MINUTE * gear * engine.axle_ratio
                / (largest * engine.max_rpm * TAU);
        }
        let mut share = WHEEL_SHARE;
        if boost && self.is_boosting() {
            let near = (fast / self.max_speed(false).max(1.)).clamp(0., 1.) * 0.9 + 0.1;
            share = share.max((1. - controls.steering.abs() * 0.95) * engine.boost_force * near);
        }
        let factors = self.params.axles.iter().map(|a| a.torque_factor);
        let scale = 1. / factors.sum::<f32>().max(1e-6);
        let weight = self.total_mass() * GRAVITY;
        let per_axle = self.params.wheels_per_axle.max(1);
        for (index, wheel) in self.wheels.iter_mut().enumerate() {
            let axle = &self.params.axles[index / per_axle];
            let radius = axle.wheel.radius * METERS;
            (wheel.torque, wheel.brake) = if throttle != 0. {
                (share * force * axle.torque_factor * scale * radius, 0.)
            } else {
                let brake = WHEEL_SHARE * brake * axle.brake_factor;
                (0., brake * weight * radius)
            };
        }
    }
    fn total_mass(&self) -> f32 {
        let wheels = (0..self.wheels.len()).map(|w| self.axle(w).wheel.mass);
        self.body_mass + wheels.sum::<f32>()
    }
    /// UpdateHandbrake: the wheels stand still while the handbrake is held, and when the
    /// throttle works against the way the car goes, once a wheel touches the ground.
    fn lock_wheels(&mut self, controls: &Controls, throttle: f32) {
        let speed = self.operating.speed;
        let against = (throttle < 0. && speed > 1.) || (throttle > 0. && speed < -1.);
        let grounded = self.wheels.iter().any(|w| w.contact.is_some());
        let lock = grounded && (controls.handbrake || against);
        for wheel in &mut self.wheels {
            wheel.locked = lock;
        }
    }
    /// One tick of the controller (CVehicleController::Update) and of the wheels' forces,
    /// before the physics world moves the body. Without `wake` a body at rest may go to sleep.
    pub fn update(&mut self, physics: &mut Physics, controls: &Controls, dt: f32, wake: bool) {
        let Some(body) = physics.bodies.get(self.body) else {
            return;
        };
        let forward = *body.rotation() * Vec3::Y;
        self.operating.speed = body.linvel().dot(forward) / METERS;
        let mph = self.operating.speed.abs() / MPH_TO_UNITS;
        let handbrake = controls.handbrake && mph > HANDBRAKE_SPEED;
        let (mut throttle, mut brake) = (controls.throttle, controls.brake);
        if controls.handbrake || self.engine_disabled {
            throttle = 0.;
        }
        if self.is_boosting() {
            throttle = if throttle >= 0. { 1. } else { -1. };
        } else if throttle == 0. && brake == 0. && !controls.handbrake {
            brake = COASTING_BRAKE;
        }
        let steering = controls.steering.clamp(-1., 1.);
        self.operating.steering_angle =
            self.steering_degrees(mph, steering, controls.analog_steering);
        self.tires = match (
            handbrake,
            controls.handbrake_left || controls.handbrake_right,
        ) {
            (false, _) => Tires::Normal,
            (true, false) => Tires::Braking,
            (true, true) => Tires::PowerSlide,
        };
        let boost = self.boost(controls.boost, dt);
        self.drive(controls, throttle, brake, boost);
        self.lock_wheels(controls, throttle);
        self.roll(physics, dt, wake);
    }
    /// The suspension and the tires of one tick.
    fn roll(&mut self, physics: &mut Physics, dt: f32, wake: bool) {
        let Some(body) = physics.bodies.get(self.body) else {
            return;
        };
        let (rotation, center) = (*body.rotation(), body.center_of_mass());
        let origin = body.translation();
        let up = rotation * Vec3::Z;
        let props = body.mass_properties().local_mprops;
        if props.inv_mass == 0. {
            return;
        }
        let frame = Mat3::from_quat(rotation * props.principal_inertia_local_frame);
        let mut motion = Motion {
            linear: body.linvel(),
            angular: body.angvel(),
            inverse_mass: props.inv_mass,
            inverse_inertia: frame
                * Mat3::from_diagonal(props.inv_principal_inertia)
                * frame.transpose(),
        };
        // Extra gravity holds the car down; the wheels have none.
        let extra = self.params.body.add_gravity * self.body_mass * motion.inverse_mass;
        motion.linear -= Vec3::Z * GRAVITY * (1. + extra) * dt;
        let hits: Vec<Option<WheelHit>> = (0..self.wheels.len())
            .map(|index| self.find_ground(physics, index, origin, rotation))
            .collect();
        let old: Vec<f32> = self.wheels.iter().map(|w| w.lift).collect();
        for (wheel, hit) in self.wheels.iter_mut().zip(&hits) {
            wheel.lift = hit.map_or(0., |hit| wheel.travel * (1. - hit.fraction));
        }
        let mut tires = Vec::with_capacity(self.wheels.len());
        for (index, hit) in hits.iter().enumerate() {
            let force = self.spring_force(index, old[index], dt);
            let hub = origin + rotation * (self.raised(index) * METERS) - center;
            motion.push(up * force * dt, hub);
            let Some(hit) = hit else {
                self.wheels[index].contact = None;
                continue;
            };
            // The ground carries the wheel itself, so the body hangs only on the spring.
            let own = self.axle(index).wheel.mass * GRAVITY;
            motion.push(Vec3::Z * own * dt, hub);
            let load = force / up.dot(hit.normal).max(0.2) + own;
            if let Some(tire) = self.tire(index, hit, hub, rotation, load.max(0.) * dt) {
                tires.push(tire);
            }
        }
        self.solve(&mut motion, &mut tires, dt);
        self.finish(&motion, &tires, center, &hits, dt);
        if let Some(body) = physics.bodies.get_mut(self.body) {
            let limit = self.params.body.max_angular_velocity.to_radians();
            let turn = motion.angular.length();
            if limit > 0. && turn > limit {
                motion.angular *= limit / turn;
            }
            body.set_linvel(motion.linear, wake);
            body.set_angvel(motion.angular, wake);
        }
    }
    /// A wheel's center in the body's space now.
    pub fn raised(&self, wheel: usize) -> Vec3 {
        let wheel = &self.wheels[wheel];
        wheel.anchor + Vec3::Z * wheel.lift
    }
    fn find_ground(
        &self,
        physics: &Physics,
        index: usize,
        origin: Vec3,
        rotation: glam::Quat,
    ) -> Option<WheelHit> {
        let (wheel, up) = (&self.wheels[index], rotation * Vec3::Z);
        let top = origin / METERS + rotation * (wheel.anchor + Vec3::Z * wheel.travel);
        let radius = self.axle(index).wheel.radius;
        physics
            .wheel_cast(self.body, top, up * -wheel.travel, radius)
            .filter(|hit| hit.normal.dot(up) > 0.1)
    }
    /// The spring of a wheel and its axle's stabilizer (N): constants per kg of the body.
    fn spring_force(&self, index: usize, old_lift: f32, dt: f32) -> f32 {
        let (wheel, springs) = (&self.wheels[index], &self.axle(index).suspension);
        if wheel.lift <= 0. {
            return 0.;
        }
        let closing = (wheel.lift - old_lift) * METERS / dt;
        let damping = if closing > 0. {
            springs.spring_damping_compression
        } else {
            springs.spring_damping
        };
        let other = self.wheels.get(index ^ 1).map_or(wheel.lift, |w| w.lift);
        let tilt = (wheel.lift - other) * METERS * springs.stabilizer_constant;
        let force = wheel.lift * METERS * springs.spring_constant + closing * damping + tilt;
        let most = if springs.max_body_force > 0. {
            springs.max_body_force
        } else {
            f32::INFINITY
        };
        force.clamp(0., most) * self.body_mass
    }
    /// The tire of a wheel on the ground: its directions and the friction it can pass on.
    fn tire(
        &self,
        index: usize,
        hit: &WheelHit,
        hub: Vec3,
        rotation: glam::Quat,
        load: f32,
    ) -> Option<Tire> {
        let axle = self.axle(index);
        let front = index < self.params.wheels_per_axle.max(1);
        let turn = if front {
            self.operating.steering_angle.to_radians()
        } else {
            0.
        };
        let heading = rotation * Vec3::new(turn.sin(), turn.cos(), 0.);
        let side = heading.cross(hit.normal).try_normalize()?;
        let radius = axle.wheel.radius * METERS;
        let ground = hub - hit.normal * radius;
        let friction = self.frictions[index / self.params.wheels_per_axle.max(1)].0
            [self.tires as usize]
            * hit.friction;
        // A solid ball, unless the script gives an inertia.
        let inertia = if axle.wheel.inertia > 0. {
            axle.wheel.inertia
        } else {
            0.4 * axle.wheel.mass * radius * radius
        };
        Some(Tire {
            wheel: index,
            forward: hit.normal.cross(side),
            side,
            ground,
            // The body takes that share of what the engine turns the wheels with: with all of it
            // the car noses up as if the ground pushed it, without any the axle does.
            hub: ground
                + hit.normal * radius * (1. - self.params.body.counter_torque_factor.clamp(0., 1.)),
            limit: load * friction,
            radius,
            inverse_inertia: 1. / inertia.max(1e-3),
            given: Vec2::ZERO,
            held: 0.,
        })
    }
    /// Turns the wheels by their torque and lets the tires hold the ground: a rolling wheel
    /// slips only when its friction is used up.
    fn solve(&mut self, motion: &mut Motion, tires: &mut [Tire], dt: f32) {
        for tire in tires.iter() {
            let wheel = &mut self.wheels[tire.wheel];
            wheel.rate = if wheel.locked {
                0.
            } else {
                wheel.rate + wheel.torque * tire.inverse_inertia * dt
            };
        }
        for _ in 0..FRICTION_ROUNDS {
            for tire in tires.iter_mut() {
                let wheel = &mut self.wheels[tire.wheel];
                let turning = if wheel.locked {
                    0.
                } else {
                    tire.inverse_inertia * tire.radius * tire.radius
                };
                let along = motion.at(tire.hub).dot(tire.forward) - wheel.rate * tire.radius;
                let across = motion.at(tire.ground).dot(tire.side);
                let wanted = tire.given
                    - Vec2::new(
                        along / (motion.give(tire.forward, tire.hub) + turning),
                        across / motion.give(tire.side, tire.ground),
                    );
                let given = wanted.clamp_length_max(tire.limit);
                let change = given - tire.given;
                tire.given = given;
                motion.push(tire.forward * change.x, tire.hub);
                motion.push(tire.side * change.y, tire.ground);
                if !wheel.locked {
                    wheel.rate -= change.x * tire.radius * tire.inverse_inertia;
                    // A brake stops it and never turns it back.
                    let most = wheel.brake * dt;
                    let held = tire.held - wheel.rate / tire.inverse_inertia;
                    let held = held.clamp(-most, most);
                    wheel.rate += (held - tire.held) * tire.inverse_inertia;
                    tire.held = held;
                }
            }
        }
    }
    /// What the wheels report after the tick: contacts, slip and their turning.
    fn finish(
        &mut self,
        motion: &Motion,
        tires: &[Tire],
        center: Vec3,
        hits: &[Option<WheelHit>],
        dt: f32,
    ) {
        self.operating.wheels_in_contact = tires.len();
        self.operating.skid_speed = 0.;
        for tire in tires {
            let (Some(hit), wheel) = (hits[tire.wheel], &mut self.wheels[tire.wheel]) else {
                continue;
            };
            let along = motion.at(tire.hub).dot(tire.forward) - wheel.rate * tire.radius;
            let across = motion.at(tire.ground).dot(tire.side);
            let slip = Vec2::new(along, across).length() / METERS;
            self.operating.skid_speed = self.operating.skid_speed.max(slip);
            wheel.contact = Some(Contact {
                point: (center + tire.ground) / METERS,
                normal: hit.normal,
                entity: hit.entity,
                slip,
            });
        }
        for (index, wheel) in self.wheels.iter_mut().enumerate() {
            if wheel.contact.is_none() && !wheel.locked {
                let axle = &self.params.axles[index / self.params.wheels_per_axle.max(1)];
                let radius = axle.wheel.radius * METERS;
                let inertia = (0.4 * axle.wheel.mass * radius * radius).max(1e-3);
                wheel.rate += wheel.torque / inertia * dt;
                let slowed = wheel.brake / inertia * dt;
                wheel.rate -= wheel.rate.clamp(-slowed, slowed);
            }
            wheel.spin = (wheel.spin + (wheel.rate * dt).to_degrees()).rem_euclid(360.);
        }
    }
}

#[cfg(test)]
mod tests;
