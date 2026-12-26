//! npc_combinedropship (Source SDK server/hl2/npc_combinedropship.cpp): it flies its path_tracks,
//! lands where it is told to, lets the soldiers out of its container one by one and leaves again,
//! with or without the container. This module decides; `ai::runtime::dropships` tells it what the
//! world is like and carries out its commands.

use super::base_helicopter::{self, Body, Craft, Drift};
use super::host::angle_diff;
use super::track_pather::{Reach, TrackPather, View};
use crate::entities::number;
use crate::npc_probe::Hull;
use crate::vehicles::approach;
use flight::{Course, Flight, Push};
use glam::{Quat, Vec3};
use modkit_core::animation::Rig;
use modkit_core::Entity;
use serde::Serialize;

pub mod container;
pub mod flight;
pub mod gun;
pub mod parts;
pub mod sounds;
pub mod squadron;
#[cfg(test)]
mod tests;

pub const CLASS: &str = "npc_combinedropship";
/// DROPSHIP_MAX_SOLDIERS.
pub const MAX_SOLDIERS: usize = 6;
/// SF_DROPSHIP_WAIT_FOR_DROPOFF_INPUT: on the ground it waits for StopWaitingForDropoff.
const WAITS_FOR_DROPOFF: u32 = 1 << 15;
/// DROPSHIP_ARRIVE_DIST, DROPSHIP_MIN_CHASE_DIST_DIFF and DROPSHIP_AVOID_DIST.
const REACH: Reach = Reach {
    arrival: 128.,
    threshold: 128.,
    avoid: 256.,
};
/// DROPSHIP_LANDING_HOVER_TIME: how long it stands with nobody to let out; with a vehicle it goes
/// almost at once.
const STAND_TIME: f64 = 5.;
const VEHICLE_STAND_TIME: f64 = 0.5;
/// After the last soldier it stays for as long, its engines running up.
const LEAVE_DELAY: f64 = 0.5;
/// Something stands where the next soldier would: it looks again after this.
const TROOP_RETRY: f64 = 1.;
/// How near and how slow it must be over its landing place before it goes down.
const ABOVE_TARGET: f32 = 70.;
const ABOVE_TARGET_SPEED: f32 = 100.;
/// It comes this far above the middle of its land target.
const APPROACH_HEIGHT: f32 = 256.;
/// MAX_LAND_VEL, MIN_LAND_VEL and ALTITUDE_CAP: how fast it sinks, by its height.
const SINK: (f32, f32) = (-300., -75.);
const SINK_FROM: f32 = 512.;
/// Below this it levels out; above it sways by up to DROPSHIP_MAX_LAND_TILT.
const LEVEL_BELOW: f32 = 72.;
const LAND_TILT: f32 = 2.5;
/// Turned to within this many degrees of the landing place's direction it may touch down.
const TURNED: f32 = 5.;
const TOUCHES: f32 = 0.5;
/// Off the ground by this much it flies on.
const LIFTED: f32 = 120.;
/// Its engines on the ground.
const IDLE_THRUST: f32 = 0.2;
/// Closer than this to what it picks up, it has it.
const GRAB_DISTANCE: f32 = 50.;

/// The inputs `Dropship::input` takes.
pub const INPUTS: &[&str] = &[
    "activate",
    "choosefarthestpathpoint",
    "choosenearestpathpoint",
    "disablerotorsound",
    "disablerotorwash",
    "dropapc",
    "enablerotorsound",
    "enablerotorwash",
    "flytopathtrack",
    "flytospecifictrackviapath",
    "gunoff",
    "gunon",
    "hover",
    "inputstartleading",
    "inputstopleading",
    "kill",
    "landleavecrate",
    "landtakecrate",
    "missileoff",
    "missileon",
    "movespecifiedspeed",
    "movetopspeed",
    "npcfinishdustoff",
    "pickup",
    "setangles",
    "setgunrange",
    "setlandtarget",
    "settrack",
    "startbreakablemovement",
    "startpatrol",
    "startpatrolbreakable",
    "stopbreakablemovement",
    "stoppatrol",
    "stopwaitingfordropoff",
];

/// CRATE_TYPES: what it carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Load {
    Jeep,
    Apc,
    Strider,
    Rollermines,
    Soldiers,
    Nothing,
}

impl Load {
    pub fn of(e: &Entity) -> Self {
        match number(e, "CrateType", 2.) as i32 {
            -3 => Self::Jeep,
            -2 => Self::Apc,
            -1 => Self::Strider,
            0 => Self::Rollermines,
            1 => Self::Soldiers,
            _ => Self::Nothing,
        }
    }

    /// The negative types: a vehicle or a strider. No soldiers come out and no gun fires.
    pub fn vehicle(self) -> bool {
        matches!(self, Self::Jeep | Self::Apc | Self::Strider)
    }
}

/// LandingState_t.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Landing {
    No,
    LevelOut,
    Descend,
    Touchdown,
    Unloading,
    Liftoff,
    Swooping,
    HoverLevelOut,
    HoverDescend,
    HoverTouchdown,
}

impl Landing {
    pub fn hovers(self) -> bool {
        matches!(
            self,
            Self::HoverLevelOut | Self::HoverDescend | Self::HoverTouchdown
        )
    }

    /// The flight model runs; otherwise it stands.
    pub fn flies(self) -> bool {
        !matches!(
            self,
            Self::Touchdown | Self::Unloading | Self::HoverTouchdown
        )
    }

    /// It sounds a warning while it comes down and stands.
    pub fn warns(self) -> bool {
        matches!(
            self,
            Self::Descend | Self::Touchdown | Self::Unloading | Self::HoverDescend
        )
    }

    /// Its back end is tucked in.
    fn tucks(self) -> bool {
        matches!(self, Self::Descend | Self::Touchdown | Self::Unloading) || self.hovers()
    }
}

/// What it flies to besides path_tracks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// WorldSpaceCenter and GetAbsOrigin.
    pub center: Vec3,
    pub origin: Vec3,
    pub yaw: f32,
}

/// What a think needs to know besides `View`.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    /// GetAltitude: how far its box is above the world's brushes.
    pub altitude: f32,
    pub land: Option<Spot>,
    /// The top of what it picks up.
    pub pickup: Option<Vec3>,
    /// The soldier it let out last is alive and still on his way.
    pub troop_leaving: bool,
    /// Its own activity has played to its end.
    pub activity_done: bool,
    /// What its gun aims by, with an enemy.
    pub sight: Option<gun::Sight>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Fire(&'static str),
    Activity(&'static str),
    /// The container's sequence.
    Container(&'static str),
    /// The soldier of this template should come out: answered by `troop_out` or `troop_blocked`.
    Troop(usize),
    /// This NPC is outside: he goes to the dust-off point of this template.
    Dustoff(usize, usize),
    /// It lets go of this load, which leaves with this velocity.
    Release(usize, Vec3),
    Grab(usize),
    /// Those below get away from here.
    Danger(Vec3),
    /// 20 a second to whoever is under it this think, on the way down to here.
    Burn(Vec3, f32),
    Shot(gun::Round),
}

/// A soldier who is being copied: which one, how many entities there were before him, and when
/// it gives him up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Awaited {
    pub soldier: usize,
    pub after: usize,
    pub until: f64,
}

/// The soldiers it lets out.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Troops {
    /// m_soldiersToDrop and m_iCurrentTroopExiting.
    wanted: usize,
    out: usize,
    /// m_flNextTroopSpawnAttempt.
    next: f64,
}

/// Where its load hangs, in its own frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Hold {
    pub origin: Vec3,
    pub rotation: Quat,
}

impl Default for Hold {
    fn default() -> Self {
        Self {
            origin: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        }
    }
}

impl Hold {
    /// Spawn: a container is part of it, vehicles hang across.
    fn of(load: Load) -> Self {
        let across = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        match load {
            Load::Apc => Self {
                origin: Vec3::Z * -25.,
                rotation: across,
            },
            Load::Jeep => Self {
                origin: Vec3::ZERO,
                rotation: across,
            },
            _ => Self::default(),
        }
    }

    /// Flight: what it picked up is drawn into place, a twentieth of the rest each think.
    fn settle(&mut self) {
        self.origin *= 0.95;
        self.rotation = self.rotation.slerp(Quat::IDENTITY, 0.05);
    }
}

/// What an input names in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named {
    pub id: usize,
    pub origin: Vec3,
    pub health: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Dropship {
    pub craft: Craft,
    pub flight: Flight,
    pub pather: TrackPather,
    pub load: Load,
    /// m_hContainer: what hangs under it, an APC or a jeep too.
    pub carried: Option<usize>,
    pub hold: Hold,
    activity: &'static str,
    pub landing: Landing,
    pub gun: gun::Gun,
    /// GunRange; it may grow or shrink.
    pub gun_range: f32,
    pub enemy: Option<usize>,
    /// When it last saw him.
    pub last_seen: f64,
    /// Neither it nor its load can be hurt.
    pub invulnerable: bool,
    /// m_iszLandTarget: a name it looks for when it is told to land.
    pub land_name: Option<String>,
    /// m_hLandTarget and m_hPickupTarget: it flies there, not along its path.
    pub land_at: Option<usize>,
    pub picking_up: Option<usize>,
    /// Who came out last (m_hLastTroopToLeave).
    pub last_troop: Option<usize>,
    pub awaited: Option<Awaited>,
    /// NPCTemplate to NPCTemplate6, and Dustoff1 to Dustoff6.
    pub templates: [Option<String>; MAX_SOLDIERS],
    pub dustoffs: [Option<String>; MAX_SOLDIERS],
    pub sounds: sounds::Sounds,
    /// m_engineThrust.
    pub thrust: f32,
    landing_speed: f32,
    /// m_existPitch and m_existRoll, worked out while it sinks.
    settle: (f32, f32),
    troops: Troops,
    leave_crate: bool,
    waits: bool,
    /// When it leaves the ground; None while somebody is on his way out.
    take_off: Option<f64>,
    dropped_off: bool,
    door_open: bool,
    /// Its rotor blows now (DoRotorWash).
    blows: bool,
    drift: Drift,
    seed: u64,
}

fn text(e: &Entity, key: &str) -> Option<String> {
    let value = e.get(key).map(str::trim).filter(|value| !value.is_empty());
    value.map(str::to_owned)
}

impl Dropship {
    /// Spawn; its load is its squadron's (`parts`).
    pub fn for_entity(id: usize, e: &Entity) -> Option<Self> {
        if e.class() != CLASS {
            return None;
        }
        let flags = crate::npc_makers::flags(e);
        let angles = e.get("angles").and_then(modkit_core::parse_vec3);
        let mut pather = TrackPather::new(REACH, e.origin(), 0.);
        pather.target = text(e, "target");
        let numbered = |first: &str, others: &str| {
            std::array::from_fn(|i| match i {
                0 => text(e, first),
                i => text(e, &format!("{others}{}", i + 1)),
            })
        };
        Some(Self {
            craft: Craft::new(flags),
            flight: Flight::at(Body {
                origin: e.origin(),
                angles: angles.unwrap_or(Vec3::ZERO),
                ..Body::default()
            }),
            pather,
            load: Load::of(e),
            carried: None,
            hold: Hold::of(Load::of(e)),
            activity: "",
            landing: Landing::No,
            gun: gun::Gun::default(),
            gun_range: number(e, "GunRange", 0.),
            enemy: None,
            last_seen: f64::NEG_INFINITY,
            invulnerable: number(e, "Invulnerable", 0.) != 0.,
            land_name: text(e, "LandTarget"),
            land_at: None,
            picking_up: None,
            last_troop: None,
            awaited: None,
            templates: numbered("NPCTemplate", "NPCTemplate"),
            dustoffs: numbered("Dustoff1", "Dustoff"),
            sounds: sounds::Sounds::default(),
            thrust: 1.,
            landing_speed: 0.,
            settle: (0., 0.),
            troops: Troops::default(),
            leave_crate: false,
            waits: flags & WAITS_FOR_DROPOFF != 0,
            take_off: None,
            dropped_off: false,
            door_open: false,
            blows: false,
            drift: Drift::default(),
            seed: 0x9e37_79b9_7f4a_7c15 ^ (id as u64 + 1).wrapping_mul(0x2545_f491_4f6c_dd1d),
        })
    }

    pub fn body(&self) -> &Body {
        &self.flight.body
    }

    /// Its box, which its load makes deeper.
    pub fn hull(&self) -> Hull {
        let low = if self.carried.is_some() { -60. } else { 0. };
        Hull {
            mins: Vec3::new(-40., -40., low),
            maxs: Vec3::splat(40.),
        }
    }

    /// Where its rotor blows, when it blows now.
    pub fn washes_from(&self) -> Option<Vec3> {
        let blows = self.blows && self.craft.washes();
        blows.then(|| self.body().origin - self.body().axes().0 * 64.)
    }

    /// GetMaxSpeed.
    fn top_speed(&self) -> f32 {
        match self.pather.path_speed {
            0. => flight::MAX_SPEED,
            speed => speed,
        }
    }

    /// Whether it has a gun: only under its own container.
    pub fn armed(&self) -> bool {
        self.carried.is_some() && self.load == Load::Soldiers
    }

    /// One think: PrescheduleThink, then Hunt. Returns the nodes it passed.
    pub fn think(&mut self, view: &View, facts: &Facts, out: &mut Vec<Command>) -> Vec<usize> {
        let since = self.craft.begin_think(view.now);
        self.blows = false;
        if !self.load.vehicle() {
            self.hold.settle();
        }
        self.phase(view, facts, since, out);
        let mut seed = self.seed;
        let mut roll = || super::roll(&mut seed);
        let round = self.gun.think(view.now, facts.sight.as_ref(), &mut roll);
        self.seed = seed;
        out.extend(round.map(Command::Shot));
        let passed = self.navigate(view, facts);
        self.steer(view, facts);
        passed
    }

    /// What it does by the phase of its landing.
    fn phase(&mut self, view: &View, facts: &Facts, since: f32, out: &mut Vec<Command>) {
        if matches!(self.landing, Landing::Touchdown | Landing::Unloading) {
            self.flight.body.rest();
        }
        match self.landing {
            Landing::No => {
                if facts.activity_done && !self.activity.starts_with("ACT_DROPSHIP_FLY_IDLE") {
                    self.set_activity(self.idle_activity(), out);
                }
                self.blows = true;
            }
            Landing::LevelOut | Landing::HoverLevelOut => self.level_out(),
            Landing::Descend | Landing::HoverDescend => self.descend(view.now, facts, since, out),
            Landing::Touchdown => self.touch_down(view.now, out),
            Landing::HoverTouchdown => {}
            Landing::Unloading => self.unload(view.now, facts, out),
            Landing::Liftoff => {
                if facts.altitude > LIFTED {
                    self.landing = Landing::No;
                    self.land_at = None;
                    self.dropped_off = true;
                    out.push(Command::Fire("OnFinishedDropoff"));
                }
                if std::mem::take(&mut self.door_open) && self.carried.is_some() {
                    out.push(Command::Container("close_idle"));
                }
            }
            Landing::Swooping => self.swoop(out),
        }
    }

    fn idle_activity(&self) -> &'static str {
        match self.carried.is_some() {
            true => "ACT_DROPSHIP_FLY_IDLE_CARGO",
            false => "ACT_DROPSHIP_FLY_IDLE_EXAGG",
        }
    }

    fn set_activity(&mut self, activity: &'static str, out: &mut Vec<Command>) {
        self.activity = activity;
        out.push(Command::Activity(activity));
    }

    /// It hangs this under itself.
    pub fn load_up(&mut self, load: Option<usize>, hold: Hold, out: &mut Vec<Command>) {
        self.carried = load;
        self.hold = hold;
        self.set_activity(self.idle_activity(), out);
    }

    /// Over its landing place and slow, it starts down.
    fn level_out(&mut self) {
        self.blows = true;
        let body = &self.flight.body;
        let speed = body.velocity.length();
        let there = self.pather.desired.distance(body.origin) < ABOVE_TARGET;
        if there && speed < ABOVE_TARGET_SPEED {
            self.landing_speed = speed;
            self.settle = (body.angles.x, body.angles.z);
            self.landing = match self.landing.hovers() {
                true => Landing::HoverDescend,
                false => Landing::Descend,
            };
        }
    }

    /// Down onto its landing place, slower near the ground, swaying a little until it is close; it
    /// touches down once it is turned the right way.
    fn descend(&mut self, now: f64, facts: &Facts, since: f32, out: &mut Vec<Command>) {
        self.blows = true;
        let hovers = self.landing.hovers();
        let bottom = self.hull().mins.z;
        let body = &mut self.flight.body;
        let altitude = match facts.land.filter(|_| hovers) {
            Some(spot) => body.origin.z - spot.origin.z,
            None => facts.altitude,
        };
        let way = self.pather.desired - body.origin;
        let yaw = facts
            .land
            .map_or(way.y.atan2(way.x).to_degrees(), |s| s.yaw);
        let turning = angle_diff(yaw, body.angles.y).abs() > TURNED;
        // The speed it came with carries it over the exact spot.
        body.velocity = way * (self.landing_speed / ABOVE_TARGET);
        body.velocity.z = (SINK.0 * (altitude / SINK_FROM).min(1.)).min(SINK.1);
        if altitude < LEVEL_BELOW {
            body.angles.x = approach(0., body.angles.x, 0.2);
            body.angles.z = approach(0., body.angles.z, 0.2);
        } else {
            self.settle.0 = approach(0., self.settle.0, 1.);
            self.settle.1 = approach(0., self.settle.1, 1.);
            let sway = |rate: f64| (now * rate).sin() as f32 * LAND_TILT;
            body.angles.x = self.settle.0 + sway(3.5);
            body.angles.z = self.settle.1 + sway(3.75);
        }
        let below = body.origin + Vec3::Z * (bottom - (altitude - 12.));
        out.push(Command::Danger(below));
        out.push(Command::Burn(below, 20. * since));
        if turning || altitude > TOUCHES && self.load != Load::Apc {
            return;
        }
        (body.angles.x, body.angles.z) = (0., 0.);
        if hovers {
            body.velocity = Vec3::ZERO;
            self.landing = Landing::HoverTouchdown;
        } else {
            self.landing = Landing::Touchdown;
        }
    }

    /// On the ground: the door opens for the soldiers, or it stands for a while.
    fn touch_down(&mut self, now: f64, out: &mut Vec<Command>) {
        if self.waits {
            return;
        }
        self.landing = Landing::Unloading;
        if self.troops.wanted > 0 && self.carried.is_some() {
            self.take_off = None;
            self.troops.next = 0.;
            self.troops.out = 0;
            self.door_open = true;
            out.push(Command::Container("open_idle"));
            self.next_troop(now, out);
        } else {
            let stands = match self.load.vehicle() {
                true => VEHICLE_STAND_TIME,
                false => STAND_TIME,
            };
            self.take_off = Some(now + stands);
        }
    }

    /// While soldiers come out its engines idle; then they run up and it leaves.
    fn unload(&mut self, now: f64, facts: &Facts, out: &mut Vec<Command>) {
        let Some(take_off) = self.take_off else {
            self.thrust = approach(IDLE_THRUST, self.thrust, 0.04);
            self.blows = self.thrust > IDLE_THRUST;
            if !facts.troop_leaving {
                if self.troops.out < self.troops.wanted {
                    self.next_troop(now, out);
                } else {
                    self.take_off = Some(now + LEAVE_DELAY);
                }
            }
            return;
        };
        if now <= take_off {
            if take_off - now < LEAVE_DELAY {
                self.thrust = approach(1., self.thrust, 0.1);
                self.blows = true;
            }
            return;
        }
        self.landing = Landing::Liftoff;
        self.set_activity("ACT_DROPSHIP_LIFTOFF", out);
        self.thrust = 1.;
        self.gun.firing = false;
        if self.leave_crate {
            let fall = self.flight.body.velocity.z.min(0.);
            let left = self.carried.take();
            out.extend(left.map(|load| Command::Release(load, Vec3::Z * fall)));
        }
    }

    /// LANDING_SWOOPING: down to what it picks up.
    fn swoop(&mut self, out: &mut Vec<Command>) {
        self.blows = true;
        let Some(wanted) = self.picking_up else {
            self.landing = Landing::No;
            return;
        };
        if self.pather.desired.distance(self.flight.body.origin) < GRAB_DISTANCE {
            self.carried = Some(wanted);
            self.picking_up = None;
            self.landing = Landing::No;
            out.push(Command::Grab(wanted));
            out.push(Command::Fire("OnFinishedPickup"));
        }
    }

    /// SpawnTroop: the next soldier, or time to leave.
    fn next_troop(&mut self, now: f64, out: &mut Vec<Command>) {
        let next = self.troops.out;
        let more = next < self.troops.wanted && self.templates[next].is_some();
        if self.carried.is_none() || !more {
            self.take_off = Some(now + LEAVE_DELAY);
            return;
        }
        self.last_troop = None;
        if self.troops.next <= now {
            out.push(Command::Troop(next));
        }
    }

    /// The soldier asked for is out, if there is one of him.
    pub fn troop_out(&mut self, npc: Option<usize>) {
        self.troops.out += 1;
        self.last_troop = npc;
    }

    /// Somebody stands where he would come out.
    pub fn troop_blocked(&mut self, now: f64) {
        self.troops.next = now + TROOP_RETRY;
    }

    /// Hunt's choice of where to fly: what it picks up, its landing place, or its path.
    fn navigate(&mut self, view: &View, facts: &Facts) -> Vec<usize> {
        if let Some(top) = facts.pickup.filter(|_| self.picking_up.is_some()) {
            self.pather.desired = top;
        } else if let Some(spot) = facts.land.filter(|_| self.land_at.is_some()) {
            self.pather.desired = spot.center + Vec3::Z * APPROACH_HEIGHT;
        } else if self.landing == Landing::No {
            return self.pather.update(view);
        }
        Vec::new()
    }

    /// Flight: one think of the flight model in the phases that fly, and its fins.
    fn steer(&mut self, view: &View, facts: &Facts) {
        let mut push = Push::default();
        if self.landing.flies() {
            let way = self.pather.desired - view.origin;
            let turned = matches!(self.landing, Landing::Descend | Landing::LevelOut)
                || self.landing.hovers();
            let facing = match facts.land.filter(|_| turned && self.land_at.is_some()) {
                Some(spot) => crate::physics::angles(Vec3::Y * spot.yaw) * Vec3::X,
                None => way.normalize_or_zero(),
            };
            let speed = self.flight.body.velocity.length();
            let reach = (speed + flight::ACCEL_RATE).min(self.top_speed());
            let point = match self.landing {
                Landing::Swooping => self.pather.desired,
                _ => {
                    let mut seed = self.seed;
                    let drift = self.drift.at(view.now, || super::roll(&mut seed));
                    self.seed = seed;
                    base_helicopter::target_position(&self.pather, view, reach) + drift
                }
            };
            let on_path = self.landing == Landing::No && self.pather.on_path();
            push = self.flight.fly(&Course {
                point,
                facing,
                path: on_path.then(|| self.pather.closest_point(view).1),
            });
        }
        let loaded = self.carried.is_some() || self.landing == Landing::Swooping;
        self.flight.pose(loaded, self.landing.tucks(), push);
    }

    /// Whether it still knows of an enemy out of its sight (3 s, m_flFreeKnowledgeDuration's
    /// default).
    pub fn remembers(&self, now: f64) -> bool {
        self.last_seen + 3. > now
    }

    /// One of `INPUTS`; false for another. `named` is what its parameter names.
    pub fn input(
        &mut self,
        view: &View,
        (input, parameter): (&str, &str),
        named: Option<Named>,
        out: &mut Vec<Command>,
    ) -> bool {
        let value = parameter.trim().parse::<f32>().unwrap_or(0.);
        match input {
            "landleavecrate" | "landtakecrate" => {
                self.count_soldiers(value as i32);
                self.leave_crate = input == "landleavecrate";
                if self.carried.is_some() {
                    self.land(Landing::LevelOut, named);
                }
            }
            "hover" => {
                self.land_name = Some(parameter.to_owned());
                self.land(Landing::HoverLevelOut, named);
            }
            "setlandtarget" => self.land_name = Some(parameter.to_owned()),
            "flytopathtrack" => {
                if self.landing.hovers() {
                    self.landing = Landing::No;
                    self.land_at = None;
                }
                return self.pather.input(view, input, parameter);
            }
            "pickup" => self.pick_up(named),
            "dropapc" => self.drop_apc(named, out),
            "setgunrange" => self.gun_range = value,
            "stopwaitingfordropoff" => self.waits = false,
            // The next one follows him at once.
            "npcfinishdustoff" => {
                if let Some(npc) = self.last_troop {
                    out.push(Command::Dustoff(npc, self.troops.out.saturating_sub(1)));
                    self.next_troop(view.now, out);
                }
            }
            "movetopspeed" => self.jump(view, self.top_speed()),
            "movespecifiedspeed" => self.jump(view, value),
            "setangles" => {
                let angles = modkit_core::parse_vec3(parameter);
                self.flight.body.angles = angles.unwrap_or(self.flight.body.angles);
            }
            "gunon" | "gunoff" => {}
            _ if self.pather.input(view, input, parameter) => {}
            _ => return self.craft.input(input, view.now),
        }
        true
    }

    fn jump(&mut self, view: &View, speed: f32) {
        let target = base_helicopter::target_position(&self.pather, view, self.top_speed());
        base_helicopter::jump_to_speed(&mut self.flight.body, target, speed);
    }

    /// CalculateSoldierCount.
    fn count_soldiers(&mut self, soldiers: i32) {
        let soldiers = soldiers.clamp(0, MAX_SOLDIERS as i32) as usize;
        self.troops.wanted = if self.load.vehicle() { 0 } else { soldiers };
    }

    /// LandCommon, on its way to `target` if the map has one.
    fn land(&mut self, landing: Landing, target: Option<Named>) {
        self.landing = landing;
        self.flight.body.spin = Vec3::ZERO;
        if self.land_name.is_some() && target.is_some() {
            self.land_at = target.map(|target| target.id);
        }
    }

    /// InputPickup.
    fn pick_up(&mut self, target: Option<Named>) {
        if let (None, Some(target)) = (self.carried, target) {
            self.picking_up = Some(target.id);
            self.dropped_off = false;
            self.landing = Landing::Swooping;
        }
    }

    /// InputDropAPC: one that still drives falls straight down, a wreck flies on. `car` is what
    /// it carries.
    fn drop_apc(&mut self, car: Option<Named>, out: &mut Vec<Command>) {
        let Some(car) = car.filter(|car| self.load == Load::Apc && self.carried == Some(car.id))
        else {
            return;
        };
        let velocity = match car.health > 0. {
            true => Vec3::ZERO,
            false => falling(self.flight.body.velocity),
        };
        self.carried = None;
        out.push(Command::Release(car.id, velocity));
        out.push(Command::Fire("OnFinishedDropoff"));
        self.landing = Landing::No;
        self.land_at = None;
    }

    /// DropSoldierContainer: its load was shot down. Which output says so, and how many soldiers
    /// were still inside.
    pub fn lose_container(&mut self) -> (&'static str, Option<f32>) {
        self.carried = None;
        self.landing = Landing::No;
        self.land_at = None;
        if self.dropped_off {
            return ("OnCrateShotDownAfterDropoff", None);
        }
        let left = self.troops.wanted.saturating_sub(self.troops.out);
        ("OnCrateShotDownBeforeDropoff", Some(left as f32))
    }

    /// Its velocity as something it lets go of has it.
    pub fn falls_with(&self) -> Vec3 {
        falling(self.flight.body.velocity)
    }

    /// Writes its legs and arms over its model's normalized pose parameters.
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        self.flight.fins.apply(rig, params);
    }
}

/// No faster up than it falls.
fn falling(velocity: Vec3) -> Vec3 {
    velocity.with_z(velocity.z.min(0.))
}
