//! npc_helicopter, the hunter-chopper (SDK hl2/npc_attackchopper.cpp): its flight. The body only
//! pushes along its own up axis; it leans where it wants to go. `track_pather` picks the way and
//! `runtime::helicopters` moves it in the world.

use super::base_helicopter::{self, AvoidSphere, Body, Drift};
use super::host::angle_diff;
use super::track_pather::{Reach, TrackPather, View};
use glam::Vec3;
use serde::Serialize;

pub mod fleet;

pub const ROTORS: &str = "NPC_AttackHelicopter.Rotors";
pub const ROTORS_LOUD: &str = "NPC_AttackHelicopter.RotorsLoud";
pub const ROTOR_BLAST: &str = "NPC_AttackHelicopter.RotorBlast";
pub const SOUNDS: &[&str] = &[ROTORS, ROTORS_LOUD, ROTOR_BLAST];

/// The inputs `Helicopter::input` takes.
pub const INPUTS: &[&str] = &[
    "activate",
    "choosefarthestpathpoint",
    "choosenearestpathpoint",
    "disablerotorsound",
    "disablerotorwash",
    "enablerotorsound",
    "enablerotorwash",
    "flytopathtrack",
    "flytospecifictrackviapath",
    "kill",
    "movespecifiedspeed",
    "movetopspeed",
    "setangles",
    "settrack",
    "startbreakablemovement",
    "startpatrol",
    "startpatrolbreakable",
    "stopbreakablemovement",
    "stoppatrol",
];

/// CHOPPER_MAX_SPEED: 60 miles an hour.
pub const MAX_SPEED: f32 = 60. * 17.6;
/// GetMaxSpeed against an enemy in a vehicle.
const MAX_SPEED_VEHICLE: f32 = 3000.;
/// CHOPPER_ACCEL_RATE, nine times that after a vehicle.
const ACCELERATION: f32 = 500.;
const VEHICLE_ACCELERATION: f32 = 9.;
/// g_helicopter_maxfiringdist, and the reach against vehicles.
const FIRING_DISTANCE: f32 = 2500.;
const FIRING_DISTANCE_VEHICLE: f32 = 8000.;
/// EnemySearchDistance.
pub const SEARCH_DISTANCE: f32 = 6000.;
/// HELICOPTER_GRAVITY, units a second squared.
const GRAVITY: f32 = 384.;
const DT: f32 = base_helicopter::THINK as f32;
/// The share of the lift it keeps from one think to the next (HELICOPTER_FORCE_BLEND).
const LIFT_KEPT: f32 = 0.8;
const LIFT_KEPT_VEHICLE: f32 = 0.2;
/// How far out and how early it feels what it must avoid.
const AVOID_RADIUS: f32 = 350.;
const AVOID_AHEAD: f32 = 2.;
/// It faces its enemy this long after it saw him.
const FACES_FOR: f64 = 5.;

const LOUD_ROTOR: u32 = 0x10000;
const IGNORES_AVOIDANCE: u32 = 0x80000;
const AGGRESSIVE: u32 = 0x100000;

/// Its enemy at one think.
#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub entity: usize,
    /// WorldSpaceCenter.
    pub center: Vec3,
    pub velocity: Vec3,
    /// In sight now.
    pub visible: bool,
    pub in_vehicle: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Helicopter {
    pub flags: u32,
    pub body: Body,
    pub pather: TrackPather,
    /// Startup has run: it thinks, flies and sounds.
    pub started: bool,
    pub next_think: f64,
    pub last_think: f64,
    /// m_flMaxSpeed: PatrolSpeed or its own.
    max_speed: f32,
    /// m_flForce, the push along its up axis at each think.
    lift: f32,
    /// m_vecAngAcceleration.
    turning: Vec3,
    drift: Drift,
    /// m_vecTargetPosition: where it last saw its enemy.
    target: Vec3,
    pub last_seen: f64,
    /// Its enemy's entity.
    pub enemy: Option<usize>,
    /// The world has it where its spawn put it.
    pub placed: bool,
    /// The time its body was last moved.
    pub last_step: f64,
    /// m_bSuppressSound.
    pub silent: bool,
    /// When an InputKill takes it away.
    pub gone_at: Option<f64>,
    /// The volume its rotor goes to; None before it sounds.
    pub rotor_volume: Option<f32>,
    seed: u64,
}

impl Helicopter {
    pub fn for_entity(id: usize, e: &modkit_core::Entity) -> Option<Self> {
        if e.class() != "npc_helicopter" {
            return None;
        }
        let number = |key: &str| e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
        let flags = number("spawnflags").unwrap_or(0.) as u32;
        let reach = Reach {
            arrival: 128.,
            threshold: if flags & AGGRESSIVE != 0 { 64. } else { 128. },
            avoid: 512.,
        };
        let angles = e.get("angles").and_then(modkit_core::parse_vec3);
        Some(Self {
            flags,
            body: Body {
                origin: e.origin(),
                angles: angles.unwrap_or(Vec3::ZERO),
                ..Default::default()
            },
            pather: TrackPather::new(reach, e.origin(), 0.),
            started: false,
            next_think: 0.,
            last_think: 0.,
            max_speed: number("PatrolSpeed").filter(|s| *s > 0.).unwrap_or(MAX_SPEED),
            lift: 0.,
            turning: Vec3::ZERO,
            drift: Drift::default(),
            target: Vec3::ZERO,
            last_seen: f64::NEG_INFINITY,
            silent: false,
            gone_at: None,
            enemy: None,
            placed: false,
            last_step: 0.,
            rotor_volume: None,
            seed: 0x9e37_79b9_7f4a_7c15 ^ (id as u64 + 1).wrapping_mul(0x2545_f491_4f6c_dd1d),
        })
    }

    pub fn awaits_input(&self) -> bool {
        self.flags & base_helicopter::AWAITS_INPUT != 0
    }

    /// Startup, by the map's start or by Activate.
    pub fn start(&mut self, now: f64) {
        self.flags &= !base_helicopter::AWAITS_INPUT;
        self.started = true;
        self.next_think = now + base_helicopter::THINK;
    }

    pub fn rotor(&self) -> &'static str {
        if self.flags & LOUD_ROTOR != 0 {
            ROTORS_LOUD
        } else {
            ROTORS
        }
    }

    /// GetMaxSpeed: a node's own speed wins over the helicopter's.
    pub fn top_speed(&self, enemy: Option<&Enemy>) -> f32 {
        if enemy.is_some_and(|e| e.in_vehicle) {
            MAX_SPEED_VEHICLE
        } else if self.pather.path_speed != 0. {
            self.pather.path_speed
        } else {
            self.max_speed
        }
    }

    /// The inputs that are about its way and its speed; false for another.
    pub fn input(&mut self, view: &View, input: &str, parameter: &str) -> bool {
        if self.pather.input(view, input, parameter) {
            return true;
        }
        let speed = match input {
            "movetopspeed" => self.top_speed(None),
            "movespecifiedspeed" => parameter.trim().parse().unwrap_or(0.),
            "setangles" => {
                let angles = modkit_core::parse_vec3(parameter);
                self.body.angles = angles.unwrap_or(self.body.angles);
                return true;
            }
            "activate" => {
                if self.awaits_input() {
                    self.start(view.now);
                }
                return true;
            }
            "enablerotorwash" => {
                self.flags &= !base_helicopter::NO_ROTOR_WASH;
                return true;
            }
            "disablerotorwash" => {
                self.flags |= base_helicopter::NO_ROTOR_WASH;
                return true;
            }
            "enablerotorsound" => {
                self.silent = false;
                return true;
            }
            "disablerotorsound" => {
                self.silent = true;
                return true;
            }
            "kill" => {
                self.silent = true;
                self.gone_at = Some(view.now + base_helicopter::KILL_DELAY);
                return true;
            }
            _ => return false,
        };
        let target = base_helicopter::target_position(&self.pather, view, self.top_speed(None));
        base_helicopter::jump_to_speed(&mut self.body, target, speed);
        true
    }

    fn roll(&mut self) -> f32 {
        super::roll(&mut self.seed)
    }

    /// Hunt: one think of flight. Returns the nodes it passed.
    pub fn think(
        &mut self,
        view: &View,
        enemy: Option<&Enemy>,
        spheres: &[AvoidSphere],
    ) -> Vec<usize> {
        self.last_think = view.now;
        self.next_think = view.now + base_helicopter::THINK;
        let vehicle = enemy.is_some_and(|e| e.in_vehicle);
        self.pather.farthest_distance = if vehicle {
            FIRING_DISTANCE_VEHICLE
        } else {
            FIRING_DISTANCE
        };
        match enemy {
            Some(e) if e.visible || self.flags & AGGRESSIVE != 0 => {
                self.target = e.center;
                if e.visible {
                    self.last_seen = view.now;
                }
            }
            Some(_) => {}
            None => self.target = self.pather.desired,
        }
        let passed = self.pather.update(view);
        self.fly(view, enemy, spheres);
        passed
    }

    /// Flight.
    fn fly(&mut self, view: &View, enemy: Option<&Enemy>, spheres: &[AvoidSphere]) {
        let vehicle = enemy.is_some_and(|e| e.in_vehicle);
        let faster = if vehicle { VEHICLE_ACCELERATION } else { 1. };
        let reach = self.body.velocity.length() + ACCELERATION * faster;
        let reach = reach.min(self.top_speed(enemy));
        let mut drift = self.drift;
        let offset = drift.at(view.now, || self.roll());
        self.drift = drift;
        let target = base_helicopter::target_position(&self.pather, view, reach) + offset;
        let facing = self.facing(view.now, enemy.is_some(), target);
        let mut wanted = self.acceleration(target);
        if self.flags & IGNORES_AVOIDANCE == 0 {
            let (center, velocity) = (view.center, self.body.velocity);
            let push = |s: &AvoidSphere| s.push(center, velocity, AVOID_RADIUS, AVOID_AHEAD);
            wanted += spheres.iter().map(push).sum::<Vec3>();
        }
        let wanted = self.push(wanted, target.z - self.body.origin.z, vehicle);
        self.lean(wanted, facing);
    }

    /// UpdateFacingDirection while it does not lead: its enemy while he was seen lately, else the
    /// way it goes.
    fn facing(&self, now: f64, has_enemy: bool, target: Vec3) -> Vec3 {
        let origin = self.body.origin;
        let ahead = self.body.axes().0;
        if has_enemy {
            let recent = self.flags & AGGRESSIVE != 0 || self.last_seen + FACES_FOR > now;
            return if recent { self.target - origin } else { ahead };
        }
        let way = target - origin;
        if way.truncate().length() <= 50. {
            ahead
        } else {
            way
        }
    }

    /// The acceleration that would bring it to `target` in one second, holding it up as well.
    fn acceleration(&self, target: Vec3) -> Vec3 {
        2. * (target - self.body.origin - self.body.velocity) + Vec3::Z * GRAVITY
    }

    /// ComputeVelocity: the lift for what it wants and one think's impulse along its up axis.
    /// Returns what it wants once limited, which it then leans into.
    fn push(&mut self, mut wanted: Vec3, below: f32, vehicle: bool) -> Vec3 {
        // Never falling faster than 0.2 g nor climbing faster than 2 g.
        wanted.z = wanted.z.clamp(GRAVITY * 0.2, GRAVITY * 2.);
        let mut sideways = (wanted.x.abs() + wanted.y.abs()) * 0.1;
        // Far over its path it keeps from going sideways, to come down.
        let high = spline((below.clamp(-1000., -500.) + 500.) / -500.);
        let limited = sideways + (2.5 * GRAVITY * 0.2 - sideways) * high;
        let share = if limited != 0. { limited / sideways } else { 1. };
        if share < 1. {
            wanted.x *= share;
            wanted.y *= share;
            sideways = limited;
        }
        let up = self.body.axes().2;
        let kept = if vehicle { LIFT_KEPT_VEHICLE } else { LIFT_KEPT };
        self.lift = self.lift * kept + (wanted.z + sideways) * DT * (1. - kept);
        self.body.drag();
        self.body.velocity += up * self.lift - Vec3::Z * GRAVITY * DT;
        wanted
    }

    /// ComputeAngularVelocity: it leans so that its up axis points where it wants to accelerate,
    /// and turns to face `facing`, each no faster than its mechanics allow.
    fn lean(&mut self, wanted: Vec3, facing: Vec3) {
        let up = wanted.normalize_or(Vec3::Z);
        let (forward, right, _) = self.body.axes();
        let pitch = (forward.dot(up).asin().to_degrees() * 0.75).clamp(-30., 45.);
        let roll = right.dot(up).asin().to_degrees().clamp(-45., 45.);
        let yaw = if facing.truncate().length() < 1e-3 {
            self.body.angles.y
        } else {
            facing.y.atan2(facing.x).to_degrees()
        };
        let goal = Vec3::new(pitch, yaw, roll);
        const REACHES_IN: f32 = 0.6;
        const LIMIT: Vec3 = Vec3::new(300., 120., 300.);
        for axis in 0..3 {
            let off = angle_diff(goal[axis], self.body.angles[axis]);
            let toward = 2. * (off - self.body.spin[axis] * REACHES_IN) / REACHES_IN.powi(2);
            let toward = toward.clamp(-LIMIT[axis], LIMIT[axis]);
            let change = ((toward - self.turning[axis]) / DT).clamp(-1000., 1000.);
            self.turning[axis] += change * DT;
            self.body.spin[axis] += self.turning[axis] * DT;
        }
        self.body.spin.y = self.body.spin.y.clamp(-120., 120.);
    }

    /// The model's rudder pose, degrees.
    pub fn rudder(&self) -> f32 {
        -1.5 * self.body.spin.y.clamp(-30., 30.)
    }
}

/// SimpleSpline.
fn spline(x: f32) -> f32 {
    x * x * (3. - 2. * x)
}

#[cfg(test)]
mod tests;
