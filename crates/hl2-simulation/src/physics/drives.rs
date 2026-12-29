//! What keeps pushing or turning an object while it is on (Source SDK server/phys_controller.cpp):
//! phys_motor, phys_thruster, phys_torque and phys_keepupright. Each step they change the object's
//! speed before the solver runs, like a VPhysics motion controller; a sleeping object is left alone.

use super::constraints::{axis_to, named, number};
use super::{angles, Physics, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use rapier3d::prelude::RigidBody;
use std::collections::BTreeMap;

pub(super) const CLASSES: [&str; 4] = [
    "phys_motor",
    "phys_thruster",
    "phys_torque",
    "phys_keepupright",
];

/// phys_controller.cpp spawnflags of the thrusters.
const START_ACTIVE: u32 = 0x1;
const FORCE: u32 = 0x2;
const TORQUE: u32 = 0x4;
const LOCAL_ORIENTATION: u32 = 0x8;
const MASS_INDEPENDENT: u32 = 0x10;
const IGNORE_POSITION: u32 = 0x20;
/// Spawnflags of the motor.
const MOTOR_START_ON: u32 = 0x1;
const MOTOR_NO_COLLIDE: u32 = 0x2;
const MOTOR_HINGE: u32 = 0x4;
/// SF_KEEPUPRIGHT_START_INACTIVE.
const UPRIGHT_START_OFF: u32 = 0x1;

/// What the map asks of a drive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    /// TurnOn, Activate.
    On,
    /// TurnOff, Deactivate.
    Off,
    /// SetSpeed (degrees/s), scale, SetAngularLimit (degrees/s).
    Value(f32),
}

struct Drive {
    object: usize,
    work: Work,
}

enum Work {
    Motor(Motor),
    Thrust(Thrust),
    Upright(Upright),
}

/// CPhysMotor and CMotorController; speeds in degrees/s around `axis` (world).
struct Motor {
    axis: Vec3,
    /// The speed the map asks for, and the one the motor goes for now.
    target: f32,
    speed: f32,
    /// How fast `speed` comes to `target` (degrees/s^2), while the motor runs.
    rise: f32,
    runs: bool,
    /// inertiafactor.
    gain: f32,
    /// The most it turns (degrees/s^2); 0: no limit.
    most: f32,
    /// The object's speed at the last step and the push of that step.
    last: Option<(f32, f32)>,
}

/// CPhysThruster and CPhysTorque.
struct Thrust {
    flags: u32,
    /// Where it sits: the offset from the object's origin in its frame (meters), and the way it
    /// looks, in the object's frame with SF_THRUST_LOCAL_ORIENTATION, else in the world's.
    at: Vec3,
    toward: Vec3,
    force: f32,
    /// forcetime; 0: until it is switched off.
    time: f32,
    on: Option<Push>,
}

/// A constant acceleration (meters, radians), until `left` seconds have passed.
#[derive(Clone, Copy)]
struct Push {
    linear: Vec3,
    /// In the object's frame.
    angular: Vec3,
    scale: f32,
    left: f32,
}

/// CKeepUpright: holds the object's own up along `goal`.
struct Upright {
    goal: Vec3,
    limit: f32,
    on: bool,
}

#[derive(Default)]
pub(super) struct Drives {
    made: BTreeMap<usize, Drive>,
}

/// The inertia of a body along a world direction (kg m^2).
pub(super) fn inertia_along(body: &RigidBody, axis: Vec3) -> f32 {
    let props = body.mass_properties().local_mprops;
    let frame = *body.rotation() * props.principal_inertia_local_frame;
    (props.principal_inertia() * (frame.inverse() * axis))
        .abs()
        .element_sum()
}

/// World change in spin (rad/s) from a world torque impulse about the mass center (kg m²/s).
pub(crate) fn spin_by(body: &RigidBody, torque: Vec3) -> Vec3 {
    let props = body.mass_properties().local_mprops;
    let frame = *body.rotation() * props.principal_inertia_local_frame;
    let (turn, inertia) = (frame.inverse() * torque, props.principal_inertia());
    let spin = |i: usize| {
        if inertia[i] > 0. {
            turn[i] / inertia[i]
        } else {
            0.
        }
    };
    frame * Vec3::new(spin(0), spin(1), spin(2))
}

impl Motor {
    fn new(e: &Entity) -> Option<Self> {
        let far = (e.get("axis").and_then(parse_vec3)? - e.origin()).length() > 1.;
        let axis = axis_to(e, "axis").filter(|_| far)?;
        let target = number(e, "speed");
        let mut motor = Self {
            axis,
            target,
            speed: 0.,
            rise: 0.,
            runs: false,
            gain: number(e, "inertiafactor"),
            most: 0.,
            last: None,
        };
        motor.rise = Self::rise(target, number(e, "spinup"));
        motor.most = motor.gain * (motor.rise + number(e, "addangaccel"));
        Some(motor)
    }

    /// CalculateAcceleration: `spinup` is how many seconds it takes to the full speed.
    fn rise(target: f32, spin_up: f32) -> f32 {
        let time = if spin_up == 0. { 1. } else { spin_up };
        (target / time).abs()
    }

    /// Think: the speed it goes for comes nearer to the one the map asks for.
    fn think(&mut self, dt: f32) {
        if self.runs {
            let step = self.rise * dt;
            self.speed += (self.target - self.speed).clamp(-step, step);
        }
    }

    /// CMotorController::Simulate: how hard it turns (degrees/s^2) an object that turns with
    /// `now`. What the last push did not reach is pushed again on top.
    fn push(&mut self, now: f32) -> f32 {
        if self.speed == 0. {
            return 0.;
        }
        let missing = self.speed - now;
        let mut push = missing * self.gain;
        if let Some((before, last)) = self.last.filter(|(_, last)| *last != 0.) {
            let gained = now - before;
            if gained * missing > 0. {
                push += last * (1. - (gained / last).clamp(0., 1.));
            } else if now != 0. && (gained / last).abs() < 0.05 {
                push += last;
            }
        }
        if self.most != 0. {
            push = push.clamp(-self.most, self.most);
        }
        self.last = Some((now, push));
        push
    }
}

impl Thrust {
    /// OnActivate: it keeps its place on the object, which may move before it is switched on.
    fn new(e: &Entity, body: &RigidBody) -> Self {
        let mut flags = crate::npc_makers::flags(e);
        let own = angles(e.get("angles").and_then(parse_vec3).unwrap_or(Vec3::ZERO));
        let mut toward = own * Vec3::X;
        if e.class() == "phys_torque" {
            // CPhysTorque::Spawn: it only turns, by its force in degrees/s^2.
            flags = flags & !FORCE | TORQUE | MASS_INDEPENDENT;
            toward = axis_to(e, "axis").unwrap_or(Vec3::ZERO);
        } else if flags & LOCAL_ORIENTATION != 0 {
            toward = body.rotation().inverse() * toward;
        }
        let at = body.position().inverse_transform_point(e.origin() * SCALE);
        Self {
            flags,
            at: if flags & IGNORE_POSITION == 0 {
                at
            } else {
                Vec3::ZERO
            },
            toward,
            force: number(e, "force"),
            time: number(e, "forcetime"),
            on: None,
        }
    }

    /// ForceOn: what the force does to the object as it stands now, from here on.
    fn switch_on(&mut self, body: &RigidBody, torque_only: bool) {
        if self.on.is_some() {
            return;
        }
        let rotation = *body.rotation();
        let local = self.flags & LOCAL_ORIENTATION != 0;
        let (linear, angular) = if torque_only {
            let turn = rotation.inverse() * self.toward * self.force.to_radians();
            (Vec3::ZERO, turn)
        } else {
            let toward = if local {
                rotation * self.toward
            } else {
                self.toward
            };
            let mut force = toward * self.force * SCALE;
            if self.flags & MASS_INDEPENDENT != 0 {
                force *= body.mass();
            }
            let at = body.position().transform_point(self.at) - body.center_of_mass();
            let linear = force / body.mass().max(1e-6);
            let linear = if local {
                rotation.inverse() * linear
            } else {
                linear
            };
            (linear, rotation.inverse() * spin_by(body, at.cross(force)))
        };
        let part = |flag: u32, part: Vec3| {
            if self.flags & flag != 0 {
                part
            } else {
                Vec3::ZERO
            }
        };
        self.on = Some(Push {
            linear: part(FORCE, linear),
            angular: part(TORQUE, angular),
            scale: 1.,
            left: if self.time > 0. {
                self.time
            } else {
                f32::INFINITY
            },
        });
    }
}

impl Upright {
    /// CKeepUpright::Simulate: the change of spin (radians/s, the object's frame) that would turn
    /// the object's up onto the goal in this step, at most `limit` degrees/s.
    fn push(&self, rotation: Quat, spin: Vec3, dt: f32) -> Vec3 {
        let goal = rotation.inverse() * self.goal;
        let across = Vec3::Z.cross(goal);
        let axis = across.normalize_or_zero();
        let angle = across.length().atan2(goal.z);
        let wanted = axis * (angle / dt - axis.dot(rotation.inverse() * spin));
        wanted.clamp_length_max(self.limit.to_radians())
    }
}

impl Work {
    /// One step on an object that is awake.
    fn step(&mut self, body: &mut RigidBody, dt: f32) {
        let rotation = *body.rotation();
        let (speed, spin) = (body.linvel(), body.angvel());
        match self {
            Self::Motor(motor) => {
                let push = motor.push(spin.dot(motor.axis).to_degrees()).to_radians();
                if push != 0. {
                    let torque = motor.axis * (inertia_along(body, motor.axis) * push);
                    let turned = spin + spin_by(body, torque * dt);
                    body.set_angvel(turned, true);
                }
            }
            Self::Thrust(thrust) => {
                let Some(push) = thrust.on else {
                    return;
                };
                let local = thrust.flags & LOCAL_ORIENTATION != 0;
                let linear = if local {
                    rotation * push.linear
                } else {
                    push.linear
                };
                body.set_linvel(speed + linear * push.scale * dt, true);
                body.set_angvel(spin + rotation * push.angular * push.scale * dt, true);
            }
            Self::Upright(upright) if upright.on => {
                body.set_angvel(spin + rotation * upright.push(rotation, spin, dt), false);
            }
            Self::Upright(_) => {}
        }
    }
}

impl Physics {
    /// Activate of every drive of the map.
    pub(super) fn add_drives(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            self.add_drive(world, id);
        }
    }

    pub(super) fn add_drive(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        if !CLASSES.contains(&e.class()) {
            return;
        }
        let name = e.get("attach1").map_or("", str::trim);
        let object = named(world, name).find_map(|id| Some((id, self.object_body(id)?)));
        let Some((object, body)) = object.and_then(|(id, b)| Some((id, self.bodies.get(b)?)))
        else {
            return;
        };
        let flags = crate::npc_makers::flags(e);
        let mut starts = flags & START_ACTIVE != 0;
        let work = match e.class() {
            "phys_motor" => {
                let Some(motor) = Motor::new(e) else {
                    return;
                };
                if flags & MOTOR_HINGE != 0 {
                    let (axis, apart) = (motor.axis, flags & MOTOR_NO_COLLIDE != 0);
                    self.hinge_to_world(id, object, e.origin(), axis, apart);
                    // FVPHYSICS_NO_PLAYER_PICKUP.
                    self.no_pickup.insert(object);
                }
                starts = flags & MOTOR_START_ON != 0;
                Work::Motor(motor)
            }
            "phys_keepupright" => {
                starts = flags & UPRIGHT_START_OFF == 0;
                let turned = e.get("angles").and_then(parse_vec3).unwrap_or(Vec3::ZERO);
                let limit = e.get("angularlimit").map(|_| number(e, "angularlimit"));
                Work::Upright(Upright {
                    goal: angles(turned) * Vec3::Z,
                    limit: limit.unwrap_or(15.),
                    on: false,
                })
            }
            _ => Work::Thrust(Thrust::new(e, body)),
        };
        self.drives.made.insert(id, Drive { object, work });
        if starts {
            self.drive_input(world, id, Input::On);
        }
    }

    /// TurnOn, TurnOff, SetSpeed, Activate, Deactivate, scale and SetAngularLimit.
    pub fn drive_input(&mut self, world: &World, id: usize, input: Input) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        let object = self.drives.made.get(&id).map(|drive| drive.object);
        let Some(handle) = object.and_then(|object| self.object_body(object)) else {
            return;
        };
        let (Some(body), Some(drive)) = (self.bodies.get(handle), self.drives.made.get_mut(&id))
        else {
            return;
        };
        let mut wakes = true;
        match (&mut drive.work, input) {
            (Work::Motor(motor), Input::On) => {
                motor.runs = true;
                motor.think(TICK);
            }
            (Work::Motor(motor), Input::Off) => {
                (motor.runs, motor.speed) = (false, 0.);
                wakes = false;
            }
            (Work::Motor(motor), Input::Value(speed)) => {
                if motor.target == speed {
                    return;
                }
                (motor.runs, motor.target) = (true, speed);
                motor.rise = Motor::rise(speed, number(e, "spinup"));
            }
            (Work::Thrust(thrust), Input::On) => thrust.switch_on(body, is_torque(e)),
            (Work::Thrust(thrust), Input::Off) => thrust.on = None,
            (Work::Thrust(thrust), Input::Value(scale)) => {
                thrust.switch_on(body, is_torque(e));
                if let Some(push) = &mut thrust.on {
                    push.scale = scale;
                }
            }
            (Work::Upright(upright), Input::Value(limit)) => upright.limit = limit,
            (Work::Upright(upright), on) => {
                upright.on = on == Input::On;
                wakes = false;
            }
        }
        if let Some(body) = self
            .bodies
            .get_mut(handle)
            .filter(|b| wakes && b.is_dynamic())
        {
            body.wake_up(true);
        }
    }

    /// One step of every drive whose object is awake.
    pub(super) fn drive_objects(&mut self, dt: f32) {
        for drive in self.drives.made.values_mut() {
            if let Work::Motor(motor) = &mut drive.work {
                motor.think(dt);
            }
            let body = self.dynamic.get(&drive.object);
            let body = body.and_then(|body| self.bodies.get_mut(*body));
            let awake = |b: &&mut RigidBody| b.is_dynamic() && b.is_enabled() && !b.is_sleeping();
            if let Some(body) = body.filter(awake) {
                drive.work.step(body, dt);
            }
            if let Work::Thrust(thrust) = &mut drive.work {
                if let Some(push) = &mut thrust.on {
                    push.left -= dt;
                    if push.left <= 0. {
                        thrust.on = None;
                    }
                }
            }
        }
    }

    pub(super) fn drive_ids(&self) -> impl Iterator<Item = usize> + '_ {
        self.drives.made.keys().copied()
    }

    pub(super) fn remove_drive(&mut self, id: usize) {
        self.drives.made.remove(&id);
    }
}

fn is_torque(e: &Entity) -> bool {
    e.class() == "phys_torque"
}

/// gpGlobals->interval_per_tick.
const TICK: f32 = 0.015;

#[cfg(test)]
mod tests;
