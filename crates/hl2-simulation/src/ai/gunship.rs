//! The Combine gunship (Source SDK server/hl2/npc_combinegunship.cpp over cbasehelicopter.cpp): it
//! hangs from its rotor's thrust and leans into where it wants to go. This is its own state and its
//! flight along the map's paths; `runtime::gunships` carries it through the map. It has no weapons
//! and nothing hurts it yet.

use super::base_helicopter::{self, Body, Craft, Drift, THINK};
use super::host::angle_diff;
use super::track_pather::{Paths, Reach, TrackPather, View};
use crate::projectiles::{Damage, DamageTarget};
use glam::Vec3;
use modkit_core::animation::Rig;
use modkit_core::{Entity, World};
use serde::Serialize;
use std::collections::BTreeMap;

pub const CLASS: &str = "npc_combinegunship";
/// GUNSHIP_ARRIVE_DIST, GUNSHIP_MIN_CHASE_DIST_DIFF and sk_gunship_burst_min, its InitPathingData.
const REACH: Reach = Reach {
    arrival: 128.,
    threshold: 128.,
    avoid: 800.,
};
/// GUNSHIP_MAX_SPEED and GUNSHIP_ACCEL_RATE.
const MAX_SPEED: f32 = 1056.;
const ACCELERATION: f32 = 500.;
/// GUNSHIP_INNER_NAV_DIST and GUNSHIP_OUTER_NAV_DIST: this far off its path it is drawn back.
const INNER_PATH: f32 = 400.;
const OUTER_PATH: f32 = 800.;
/// The gravity its flight model works with, a second squared and a think.
const GRAVITY: f32 = 384.;
const THINK_FALL: f32 = 38.4;
/// A ping comes this often.
const PING_EVERY: f64 = 3.;

/// The sounds of its flight, which loop as long as it flies, and its call.
pub const ROTOR: &str = "NPC_CombineGunship.RotorSound";
pub const EXHAUST: &str = "NPC_CombineGunship.ExhaustSound";
pub const BLAST: &str = "NPC_CombineGunship.RotorBlastSound";
const PATROL_PING: &str = "NPC_CombineGunship.PatrolPing";
/// Every script sound it can play, for the host to prepare.
pub const SOUNDS: &[&str] = &[ROTOR, EXHAUST, BLAST, PATROL_PING];

/// The inputs `Gunship::input` takes.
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

/// The pose parameters it moves: how its fins stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Fins {
    accel: f32,
    sway: f32,
}

/// What its sounds are at now, so that only changes are sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Hum {
    pub pitch: f32,
    pub rotor: f32,
    pub exhaust: f32,
    pub blast: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gunship {
    pub craft: Craft,
    pub body: Body,
    pub pather: TrackPather,
    fins: Fins,
    /// What its loops play, while they do.
    pub hum: Option<Hum>,
    /// m_vecAngAcceleration.
    turn: Vec3,
    /// m_flForce: its rotor's thrust in one think.
    force: f32,
    drift: Drift,
    next_ping: f64,
}

/// SimpleSplineRemapVal of -60..60 to -1..1.
fn fin(speed: f32) -> f32 {
    let v = (speed + 60.) / 120.;
    (2. * (3. - 2. * v) * v * v - 1.).clamp(-1., 1.)
}

impl Gunship {
    pub fn for_entity(_: usize, e: &Entity) -> Option<Self> {
        if e.class() != CLASS {
            return None;
        }
        let mut pather = TrackPather::new(REACH, e.origin(), 0.);
        pather.target = e.get("target").filter(|t| !t.is_empty()).map(Into::into);
        Some(Self {
            craft: Craft::new(crate::npc_makers::flags(e)),
            body: Body::default(),
            pather,
            fins: Fins::default(),
            hum: None,
            turn: Vec3::ZERO,
            force: 0.,
            drift: Drift::default(),
            next_ping: 0.,
        })
    }

    /// GetMaxSpeed: what the last node asks for, else its own.
    fn top_speed(&self) -> f32 {
        match self.pather.path_speed {
            speed if speed > 0. => speed,
            _ => MAX_SPEED,
        }
    }

    /// The inputs of CAI_TrackPather, CBaseHelicopter and the gunship; false for another.
    pub fn input(&mut self, view: &View, input: &str, parameter: &str) -> bool {
        let speed = match input {
            "movetopspeed" => self.top_speed(),
            "movespecifiedspeed" => parameter.trim().parse().unwrap_or(0.),
            "setangles" => {
                let angles = modkit_core::parse_vec3(parameter);
                self.body.angles = angles.unwrap_or(self.body.angles);
                return true;
            }
            _ => {
                return self.pather.input(view, input, parameter)
                    || self.craft.input(input, view.now)
            }
        };
        let target = base_helicopter::target_position(&self.pather, view, speed);
        base_helicopter::jump_to_speed(&mut self.body, target, speed);
        true
    }

    /// One think: its way along the path, then its flight. The path nodes it passed. `roll` gives
    /// numbers from 0 to 1.
    pub fn think(&mut self, view: &View, roll: impl FnMut() -> f32) -> Vec<usize> {
        self.craft.begin_think(view.now);
        let passed = self.pather.update(view);
        let speed = (self.body.velocity.length() + ACCELERATION).min(self.top_speed());
        let target = base_helicopter::target_position(&self.pather, view, speed);
        let aim = target + self.drift.at(view.now, roll) - view.origin;
        let back = self.pather.on_path().then(|| {
            let back = self.pather.closest_point(view).1 - view.origin;
            (back.normalize_or_zero(), back.length())
        });
        // UpdateFacingDirection without an enemy: where it goes, else as it is.
        let way = self.pather.desired - view.origin;
        let facing = if way.length_squared() > 1. {
            way
        } else {
            self.body.axes().0
        };
        self.fly(aim, facing, back);
        passed
    }

    /// Flight: it leans, its rotor pulls and gravity takes its share. `aim` is where it wants to
    /// be in a second, `back` the way to its path and how far that is.
    fn fly(&mut self, aim: Vec3, facing: Vec3, back: Option<(Vec3, f32)>) {
        // The thrust it wants, held up against gravity.
        let mut accel = 2. * (aim - self.body.velocity);
        accel.z += GRAVITY;
        if let Some((toward, distance)) = back {
            accel += toward * ((distance - OUTER_PATH) / 200.).clamp(0., 1.) * 200.;
        }
        accel.z = accel.z.clamp(GRAVITY * 0.2, GRAVITY * 2.);
        let (_, right, up) = self.body.axes();
        self.lean(accel, facing);
        // ApplySidewaysDrag and ApplyGeneralDrag.
        self.body.velocity *= (Vec3::ONE - right.abs() * 0.04) * 0.995;
        self.force = self.force * 0.8 + (accel.z + (accel.x.abs() + accel.y.abs()) * 0.1) * 0.02;
        let mut impulse = self.force * up - Vec3::Z * THINK_FALL;
        let mut heading = self.body.velocity.normalize_or_zero();
        if let Some((toward, _)) = back.filter(|&(_, distance)| distance > INNER_PATH) {
            impulse -= toward * impulse.dot(toward).min(0.) * 0.1;
            impulse -= toward * heading.dot(toward).min(0.) * 0.1;
        }
        let push = impulse.normalize_or_zero().with_z(0.);
        heading.z = 0.;
        let ahead = fin(self.force * heading.dot(push));
        let aside = fin(self.force * heading.dot(right));
        self.fins.accel += (ahead - self.fins.accel).clamp(-0.5, 0.5);
        self.fins.sway += (aside - self.fins.sway).clamp(-0.5, 0.5);
        self.body.velocity += impulse;
    }

    /// The body turns so that its up points along the thrust it wants and its nose at `facing`.
    fn lean(&mut self, accel: Vec3, facing: Vec3) {
        let (forward, right, _) = self.body.axes();
        let up = accel.normalize_or(Vec3::Z);
        let tilt = |axis: Vec3| axis.dot(up).clamp(-1., 1.).asin().to_degrees();
        let yaw = facing.y.atan2(facing.x).to_degrees();
        let (pitch, roll) = (tilt(forward).clamp(-45., 60.), tilt(right).clamp(-45., 45.));
        let (limits, dt) = (Vec3::new(300., 120., 300.), 0.6);
        let angles = self.body.angles;
        let away = Vec3::new(
            angle_diff(pitch, angles.x),
            angle_diff(yaw, angles.y),
            angle_diff(roll, angles.z),
        );
        let wanted = (2. * (away - self.body.spin * dt) / (dt * dt)).clamp(-limits, limits);
        let step = Vec3::splat(1000. * THINK as f32);
        self.turn += (wanted - self.turn).clamp(-step, step);
        self.body.spin += self.turn * THINK as f32;
        self.body.spin.y = self.body.spin.y.clamp(-120., 120.);
    }

    /// Ping: it calls every three seconds, for the first time after two.
    pub fn ping(&mut self, now: f64) -> Option<&'static str> {
        if self.next_ping == 0. {
            self.next_ping = now + 2.;
        }
        let due = now > self.next_ping;
        if due {
            self.next_ping = now + PING_EVERY;
        }
        due.then_some(PATROL_PING)
    }

    /// UpdateRotorSoundPitch: its loops for a player there; `rotor` is where its rotor is.
    pub fn hum_for(&self, rotor: Vec3, player: Vec3, velocity: Vec3) -> Hum {
        let volume = if self.craft.silent { 0. } else { 1. };
        let beside = (player - rotor).truncate().length_squared();
        let near = |full: f32, none: f32| {
            let (full, none) = (full * full, none * none);
            volume * (1. - (beside - full) / (none - full)).clamp(0., 1.)
        };
        Hum {
            pitch: base_helicopter::doppler(&self.body, player, velocity),
            rotor: volume,
            exhaust: near(900., 1800.),
            blast: near(600., 700.),
        }
    }
}

/// The gunships of a map and what they fly by.
#[derive(Clone, Debug, Default)]
pub struct Wing {
    pub machines: BTreeMap<usize, Gunship>,
    pub paths: Paths,
    /// What the map told them since their last tick: (gunship, input, parameter).
    pub inputs: Vec<(usize, String, String)>,
    /// How many of the world's entities it has looked at: more come at runtime.
    known: usize,
}

impl Wing {
    /// Takes in the world's gunships it does not know yet; true when there were any.
    pub fn scan(&mut self, world: &World) -> bool {
        let found = base_helicopter::newcomers(&mut self.known, world, Gunship::for_entity);
        if found.is_empty() {
            return false;
        }
        if self.machines.is_empty() {
            self.paths = Paths::new(world);
        }
        self.machines.extend(found);
        true
    }

    /// The hits that are not meant for one of them: only rockets hurt a gunship, and its death is
    /// not made yet.
    pub fn others(&self, mut hits: Vec<Damage>) -> Vec<Damage> {
        let ours = |hit: &Damage| matches!(hit.target, DamageTarget::Entity(id) if self.machines.contains_key(&id));
        if !self.machines.is_empty() {
            hits.retain(|hit| !ours(hit));
        }
        hits
    }

    /// Writes a gunship's fins over its model's normalized pose parameters.
    pub fn pose(&self, id: usize, rig: &Rig, params: &mut [f32]) {
        let Some(values) = self.pose_values(id) else {
            return;
        };
        for (name, value) in ["fin_accel", "fin_sway"].into_iter().zip(values) {
            if let Some(i) = rig.pose_parameter(name) {
                params[i] = rig.pose_parameters[i].normalize(value);
            }
        }
    }

    /// What `pose` depends on; none for anything else.
    pub fn pose_values(&self, id: usize) -> Option<[f32; 2]> {
        let fins = self.machines.get(&id)?.fins;
        Some([fins.accel, fins.sway])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gunship() -> Gunship {
        let class = ("classname".to_string(), CLASS.to_string());
        let e = Entity {
            properties: vec![class],
        };
        let mut g = Gunship::for_entity(0, &e).unwrap();
        g.body.origin = Vec3::Z * 1000.;
        g.pather.desired = g.body.origin;
        g.craft.start(0.);
        g
    }

    /// Flies it in open air for some seconds, as the stage does.
    fn fly(g: &mut Gunship, seconds: f32) {
        let paths = Paths::default();
        for i in 0..(seconds * 10.) as usize {
            let body = g.body;
            let view = View {
                now: 100. + i as f64 * THINK,
                paths: &paths,
                origin: body.origin,
                center: body.origin,
                velocity: body.velocity,
                enemy: None,
                sees: &|_, _| true,
            };
            g.think(&view, || 0.5);
            for _ in 0..7 {
                g.body.turn(0.1 / 7.);
                g.body.origin += g.body.velocity * 0.1 / 7.;
            }
        }
    }

    #[test]
    fn it_hovers_where_it_wants_to_be() {
        let mut g = gunship();
        g.force = THINK_FALL;
        fly(&mut g, 20.);
        let Body {
            origin,
            velocity,
            angles,
            ..
        } = g.body;
        assert!(origin.distance(Vec3::Z * 1000.) < 120., "{origin}");
        assert!(velocity.length() < 60., "{velocity}");
        assert!(angles.x.abs() < 10. && angles.z.abs() < 10., "{angles}");
    }

    #[test]
    fn it_leans_toward_where_it_flies_and_turns_its_nose_there() {
        let mut g = gunship();
        g.pather.desired = Vec3::new(0., 20_000., 1000.);
        fly(&mut g, 3.);
        assert!(g.body.velocity.y > 200., "{}", g.body.velocity);
        fly(&mut g, 7.);
        let angles = g.body.angles;
        assert!(angle_diff(angles.y, 90.).abs() < 15., "{angles}");
        assert!(angles.x > 2., "nose down: {angles}");
        let speed = g.body.velocity.length();
        assert!(speed > 500. && speed < MAX_SPEED + 100., "{speed}");
    }

    #[test]
    fn its_sounds_follow_the_player_and_it_calls_every_three_seconds() {
        let mut g = gunship();
        let whole = Hum {
            pitch: 100.,
            rotor: 1.,
            exhaust: 1.,
            blast: 1.,
        };
        let rotor = g.body.origin;
        assert_eq!(g.hum_for(rotor, Vec3::ZERO, Vec3::ZERO), whole);
        let far = g.hum_for(rotor, Vec3::X * 2000., Vec3::ZERO);
        assert_eq!((far.exhaust, far.blast, far.rotor), (0., 0., 1.));
        g.craft.silent = true;
        assert_eq!(g.hum_for(rotor, Vec3::ZERO, Vec3::ZERO).rotor, 0.);
        let calls: Vec<bool> = [10., 11.9, 12.1, 15., 15.2]
            .map(|now| g.ping(now).is_some())
            .into();
        assert_eq!(calls, [false, false, true, false, true]);
    }

    #[test]
    fn nothing_hurts_it_yet_and_hits_on_others_go_on() {
        let mut wing = Wing::default();
        wing.machines.insert(3, gunship());
        let hit = |id| Damage {
            target: DamageTarget::Entity(id),
            amount: 10.,
            kind: 2,
            dissolve: false,
            direction: Vec3::X,
            origin: Vec3::ZERO,
            attacker: Default::default(),
        };
        let left = wing.others(vec![hit(3), hit(4)]);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].target, DamageTarget::Entity(4));
    }
}
