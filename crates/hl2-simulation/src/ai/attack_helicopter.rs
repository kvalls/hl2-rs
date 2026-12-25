//! npc_helicopter, the hunter-chopper (SDK hl2/npc_attackchopper.cpp). It only pushes along its
//! own up axis and leans where it wants to go. `track_pather` picks its way, `chase` how far ahead
//! of its enemy it keeps, `gun`, `bombs` and `bullrush` what it does to him; `runtime::helicopters`
//! moves it in the world and carries out its commands.

use super::base_helicopter::{self, AvoidBox, AvoidSphere, Body, Drift};
use super::host::angle_diff;
use super::track_pather::{Reach, TrackPather, View};
use glam::Vec3;
use serde::Serialize;

pub mod bombs;
pub mod bullrush;
mod chase;
pub mod damage;
pub mod fleet;
pub mod gun;

pub const ROTORS: &str = "NPC_AttackHelicopter.Rotors";
pub const ROTORS_LOUD: &str = "NPC_AttackHelicopter.RotorsLoud";
pub const ROTOR_BLAST: &str = "NPC_AttackHelicopter.RotorBlast";
pub const FIRE_GUN: &str = "NPC_AttackHelicopter.FireGun";
const CHARGE_GUN: &str = "NPC_AttackHelicopter.ChargeGun";
const DROP_MINE: &str = "NPC_AttackHelicopter.DropMine";
const MEGABOMB_ALERT: &str = "NPC_AttackHelicopter.MegabombAlert";
const BADLY_DAMAGED: &str = "NPC_AttackHelicopter.BadlyDamagedAlert";
pub const EXPLODE: &str = "NPC_CombineGunship.Explode";
pub const SOUNDS: &[&str] = &[
    ROTORS,
    ROTORS_LOUD,
    ROTOR_BLAST,
    FIRE_GUN,
    CHARGE_GUN,
    DROP_MINE,
    MEGABOMB_ALERT,
    BADLY_DAMAGED,
    EXPLODE,
    crate::projectiles::chopper_bomb::PING,
];

/// The inputs `Helicopter::input` takes.
pub const INPUTS: &[&str] = &[
    "activate",
    "becomeindestructible",
    "choosefarthestpathpoint",
    "choosenearestpathpoint",
    "disablebombing",
    "disabledeadlyshooting",
    "disablepathvisibilitytests",
    "disablerotorsound",
    "disablerotorwash",
    "dropbomb",
    "dropbombattarget",
    "dropbombattargetalways",
    "dropbombdelay",
    "dropbombstraightdown",
    "enablebombing",
    "enabledeadlyshooting",
    "enablepathvisibilitytests",
    "enablerotorsound",
    "enablerotorwash",
    "flytopathtrack",
    "flytospecifictrackviapath",
    "gunoff",
    "gunon",
    "inputstartleading",
    "inputstopleading",
    "kill",
    "missileoff",
    "missileon",
    "movespecifiedspeed",
    "movetopspeed",
    "resetidletime",
    "selfdestruct",
    "setangles",
    "sethealthfraction",
    "settrack",
    "startalwaysleadingvehicle",
    "startbombexplodeoncontact",
    "startbombingvehicle",
    "startbreakablemovement",
    "startbullrushbehavior",
    "startcarpetbombing",
    "startcontinuousshooting",
    "startdefaultbehavior",
    "startfastshooting",
    "startlongcycleshooting",
    "startnormalshooting",
    "startpatrol",
    "startpatrolbreakable",
    "starttrailingvehicle",
    "stopbombexplodeoncontact",
    "stopbreakablemovement",
    "stopcarpetbombing",
    "stoppatrol",
];

/// CHOPPER_MAX_SPEED: 60 miles an hour.
pub const MAX_SPEED: f32 = 60. * 17.6;
/// GetMaxSpeed against an enemy in a vehicle.
const MAX_SPEED_VEHICLE: f32 = 3000.;
/// CHOPPER_ACCEL_RATE, nine times that after a vehicle.
const ACCELERATION: f32 = 500.;
const VEHICLE_ACCELERATION: f32 = 9.;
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
/// It forgets an enemy it has not seen for so long (AI_DEF_ENEMY_DISCARD_TIME).
const FORGETS_AFTER: f64 = 60.;
/// It faces its enemy this long after it saw him.
const FACES_FOR: f64 = 5.;

const LOUD_ROTOR: u32 = 0x10000;
const IGNORES_AVOIDANCE: u32 = 0x80000;
const AGGRESSIVE: u32 = 0x100000;

/// Its attachments in the world.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mounts {
    pub gun: Vec3,
    pub muzzle: Vec3,
    pub bomb: Vec3,
}

/// The vehicle its enemy drives.
#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub center: Vec3,
    pub velocity: Vec3,
    /// About its up axis, degrees a second.
    pub turning: f32,
    /// BoundingRadius.
    pub radius: f32,
}

/// Its enemy at one think.
#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub entity: usize,
    pub player: bool,
    /// WorldSpaceCenter, the eyes and the box of the body.
    pub center: Vec3,
    pub eyes: Vec3,
    pub bounds: (Vec3, Vec3),
    /// GetSmoothedVelocity: a driver's is his vehicle's.
    pub velocity: Vec3,
    /// In sight now.
    pub visible: bool,
    pub vehicle: Option<Vehicle>,
}

/// Around it at one think, beside its way.
pub struct Around<'a> {
    pub enemy: Option<Enemy>,
    pub mounts: Mounts,
    /// Its health and the most it had.
    pub health: (f32, f32),
    pub numbers: gun::Numbers,
    pub spheres: &'a [AvoidSphere],
    pub boxes: &'a [AvoidBox],
    /// The boxes of the props around a point, which its misses hit.
    pub props: &'a dyn Fn(Vec3) -> Vec<(Vec3, Vec3)>,
    /// CBombSuppressor::CanBomb.
    pub can_bomb: &'a dyn Fn(Vec3) -> bool,
}

/// One input with what it needs of the world.
pub struct Message<'a> {
    pub input: &'a str,
    pub parameter: &'a str,
    /// Where the entity is that the parameter names.
    pub named: Option<Vec3>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// EmitSound.
    Sound(&'static str),
    /// The loop of its firing goes on or off.
    GunLoop(bool),
    /// One round along each direction, with the muzzle's flash.
    Shots {
        from: Vec3,
        directions: Vec<Vec3>,
    },
    Flash,
    /// The bomb bay opens (ACT_HELICOPTER_DROP_BOMB).
    DropGesture,
    Bomb {
        velocity: Vec3,
        /// One of a row: it has no ping.
        mega: bool,
        /// It explodes on whatever it touches.
        contact: bool,
    },
    /// SetHealthFraction, of the most it had.
    SetHealth(f32),
    SelfDestruct,
}

/// What the map told it to do to its enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Attack {
    Default,
    Bomb,
    Trail,
    AlwaysLead,
    Bullrush,
}

#[derive(Clone, Debug, Serialize)]
pub struct Helicopter {
    pub flags: u32,
    pub body: Body,
    pub pather: TrackPather,
    /// Startup has run: it thinks, flies and sounds.
    pub started: bool,
    pub next_think: f64,
    last_think: f64,
    /// m_flMaxSpeed: PatrolSpeed or its own.
    max_speed: f32,
    /// m_flForce, the push along its up axis at each think.
    lift: f32,
    /// m_vecAngAcceleration.
    turning: Vec3,
    drift: Drift,
    /// m_vecDesiredFaceDir.
    face: Vec3,
    /// m_flCurrPathOffset.
    path_off: f32,
    /// m_vecTargetPosition: where it last saw its enemy.
    target: Vec3,
    last_seen: f64,
    /// When it saw him again after two seconds or more.
    seen_since: f64,
    /// GracePeriod: it does not charge sooner after that.
    grace: f64,
    /// Its enemy's entity, and whether he drives.
    pub enemy: Option<usize>,
    enemy_drives: bool,
    /// DisablePathVisibilityTests: any node will do.
    pub sees_from_everywhere: bool,
    pub attack: Attack,
    /// m_flNextAttack, of the gun and the bombs.
    next_attack: f64,
    pub gun: gun::Gun,
    pub bombs: bombs::Bombs,
    pub rush: bullrush::Rush,
    pub hurt: damage::Hurt,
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
    pub wash: base_helicopter::wash::Wash,
    /// Where its wash meets the ground or the water, if that is within its reach.
    pub wash_at: Option<Vec3>,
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
        let mut pather = TrackPather::new(reach, e.origin(), 0.);
        pather.target = e.get("target").map(str::to_owned);
        let angles = e.get("angles").and_then(modkit_core::parse_vec3);
        Some(Self {
            flags,
            body: Body {
                origin: e.origin(),
                angles: angles.unwrap_or(Vec3::ZERO),
                ..Default::default()
            },
            pather,
            started: false,
            next_think: 0.,
            last_think: 0.,
            max_speed: number("PatrolSpeed")
                .filter(|s| *s > 0.)
                .unwrap_or(MAX_SPEED),
            lift: 0.,
            turning: Vec3::ZERO,
            drift: Drift::default(),
            face: Vec3::ZERO,
            path_off: 0.,
            target: Vec3::ZERO,
            last_seen: f64::NEG_INFINITY,
            seen_since: f64::NEG_INFINITY,
            grace: f64::from(number("GracePeriod").unwrap_or(2.)),
            enemy: None,
            enemy_drives: false,
            sees_from_everywhere: false,
            attack: Attack::Default,
            next_attack: 0.,
            gun: gun::Gun::default(),
            bombs: bombs::Bombs::default(),
            rush: bullrush::Rush::default(),
            hurt: damage::Hurt::default(),
            placed: false,
            last_step: 0.,
            silent: false,
            gone_at: None,
            rotor_volume: None,
            wash: Default::default(),
            wash_at: None,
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
        self.last_think = now;
    }

    pub fn washes(&self) -> bool {
        self.started && self.flags & base_helicopter::NO_ROTOR_WASH == 0
    }

    pub fn rotor(&self) -> &'static str {
        if self.flags & LOUD_ROTOR != 0 {
            ROTORS_LOUD
        } else {
            ROTORS
        }
    }

    /// GetMaxSpeed: a node's own speed wins over the helicopter's.
    fn top_speed(&self) -> f32 {
        if self.attack == Attack::Bullrush && self.rush.bombs_past() {
            bullrush::BOMB_SPEED
        } else if self.enemy_drives {
            MAX_SPEED_VEHICLE
        } else if self.pather.path_speed != 0. {
            self.pather.path_speed
        } else {
            self.max_speed
        }
    }

    /// One of `INPUTS`; false for another.
    pub fn input(
        &mut self,
        view: &View,
        message: &Message,
        around: &Around,
        out: &mut Vec<Command>,
    ) -> bool {
        let Message {
            input, parameter, ..
        } = *message;
        if self.pather.input(view, input, parameter)
            || self.gun_input(input, view.now, out)
            || self.bomb_input(view, message, around, out)
        {
            return true;
        }
        match input {
            "movetopspeed" => self.jump(view, self.top_speed()),
            "movespecifiedspeed" => self.jump(view, parameter.trim().parse().unwrap_or(0.)),
            "setangles" => {
                let angles = modkit_core::parse_vec3(parameter);
                self.body.angles = angles.unwrap_or(self.body.angles);
            }
            "activate" if self.awaits_input() => self.start(view.now),
            // It has no missiles.
            "activate" | "missileon" | "missileoff" => {}
            "enablerotorwash" => self.flags &= !base_helicopter::NO_ROTOR_WASH,
            "disablerotorwash" => self.flags |= base_helicopter::NO_ROTOR_WASH,
            "enablerotorsound" => self.silent = false,
            "disablerotorsound" => self.silent = true,
            "disablepathvisibilitytests" => self.sees_from_everywhere = true,
            "enablepathvisibilitytests" => self.sees_from_everywhere = false,
            "startdefaultbehavior" => self.attack = Attack::Default,
            "startbombingvehicle" => self.attack_with(Attack::Bomb, 1500.),
            "starttrailingvehicle" => self.attack_with(Attack::Trail, -1500.),
            "startalwaysleadingvehicle" => self.attack_with(Attack::AlwaysLead, 0.),
            "startbullrushbehavior" if self.attack != Attack::Bullrush => {
                self.attack_with(Attack::Bullrush, 0.);
                self.rush.start(view.now);
            }
            "startbullrushbehavior" => {}
            "becomeindestructible" => self.hurt.indestructible = true,
            "selfdestruct" => out.push(Command::SelfDestruct),
            "sethealthfraction" => {
                let percent = parameter.trim().parse().unwrap_or(0f32);
                if percent > 0. {
                    out.push(Command::SetHealth(percent * 0.01));
                }
            }
            "kill" => {
                self.silent = true;
                self.gone_at = Some(view.now + base_helicopter::KILL_DELAY);
            }
            _ => return false,
        }
        true
    }

    fn attack_with(&mut self, attack: Attack, lead: f32) {
        self.attack = attack;
        self.pather.lead_distance = lead;
    }

    fn jump(&mut self, view: &View, speed: f32) {
        let reach = self.top_speed();
        let target = base_helicopter::target_position(&self.pather, view, reach);
        base_helicopter::jump_to_speed(&mut self.body, target, speed);
    }

    fn roll(&mut self) -> f32 {
        super::roll(&mut self.seed)
    }

    /// Hunt: one think. Returns the nodes it passed.
    pub fn think(&mut self, view: &View, around: &Around, out: &mut Vec<Command>) -> Vec<usize> {
        let since = (view.now - self.last_think) as f32;
        self.last_think = view.now;
        self.next_think = view.now + base_helicopter::THINK;
        self.note_enemy(view.now, around);
        self.pather.farthest_distance = self.firing_distance();
        if self.attack == Attack::Bullrush {
            self.update_rush(view, around, out);
        }
        self.update_lead(view, around, since);
        let passed = self.pather.update(view);
        self.fly(view, around, since);
        if self.gun.on {
            self.fire_gun(view, around, out);
        } else if self.bombs.carpet {
            self.row_of_bombs(view.now, around, out);
        }
        passed
    }

    /// Whether it still knows of an enemy out of its sight; told to see from everywhere, it does
    /// not forget him.
    pub fn remembers(&self, now: f64) -> bool {
        self.sees_from_everywhere || self.last_seen + FORGETS_AFTER > now
    }

    /// UpdateEnemy: where it last saw him, or where it goes without an enemy.
    fn note_enemy(&mut self, now: f64, around: &Around) {
        self.enemy_drives = around.enemy.is_some_and(|e| e.vehicle.is_some());
        let Some(enemy) = around.enemy else {
            self.enemy = None;
            self.target = self.pather.desired;
            return;
        };
        let new = self.enemy.replace(enemy.entity) != Some(enemy.entity);
        if new || enemy.visible && self.last_seen < now - 2. {
            self.seen_since = now;
        }
        if new || enemy.visible {
            self.last_seen = now;
        }
        if enemy.visible || self.flags & AGGRESSIVE != 0 {
            self.target = enemy.center;
        }
    }

    /// FireGun: its bombs or its gun, whichever is due.
    fn fire_gun(&mut self, view: &View, around: &Around, out: &mut Vec<Command>) {
        let now = view.now;
        let rushing = self.attack == Attack::Bullrush;
        if self.gun.state == gun::State::Idle && !rushing && !self.bombs.carpet {
            // Not while he is out of sight, nor so soon after it saw him.
            if self.last_seen + 1. <= now || self.seen_since + self.grace > now {
                return;
            }
        }
        if self.bombs.carpet {
            self.row_of_bombs(now, around, out);
        } else if self.drops_bombs(view, around) {
            self.drop_bombs(view, around, out);
        } else if !rushing || self.rush_shoots(now, around, out) {
            self.work_gun(now, around, out);
        }
    }

    /// Flight.
    fn fly(&mut self, view: &View, around: &Around, since: f32) {
        let enemy = around.enemy.as_ref();
        let limit = self.pather.max_distance(view);
        let bombs = enemy.is_some() && self.drops_bombs(view, around);
        let off = self.path_offset(view, enemy, (bombs, limit), since);
        let faster = if self.enemy_drives {
            VEHICLE_ACCELERATION
        } else {
            1.
        };
        let reach = self.body.velocity.length() + ACCELERATION * faster;
        let reach = reach.min(self.top_speed());
        let mut drift = self.drift;
        let offset = drift.at(view.now, || self.roll());
        self.drift = drift;
        let leads = self.pather.is_leading();
        let mut target = if leads && enemy.is_some() && self.pather.on_path() {
            self.pather.point_along(view, reach, off)
        } else {
            base_helicopter::target_position(&self.pather, view, reach)
        } + offset;
        let height = if self.attack == Attack::Bullrush {
            self.rush.height.clamp(0., limit)
        } else {
            0.
        };
        target.z += height;
        self.turn_to(view.now, target, bombs);
        let mut wanted = self.acceleration(target);
        let pipe = leads.then(|| Pipe::new(self, view, (off.abs(), limit), height));
        if let Some(pipe) = &pipe {
            wanted += pipe.pull();
        }
        if self.flags & IGNORES_AVOIDANCE == 0 {
            let (center, velocity) = (view.center, self.body.velocity);
            let sphere = |s: &AvoidSphere| s.push(center, velocity, AVOID_RADIUS, AVOID_AHEAD);
            let boxed = |b: &AvoidBox| b.push(center, velocity, AVOID_RADIUS, AVOID_AHEAD);
            wanted += around.spheres.iter().map(sphere).sum::<Vec3>();
            wanted += around.boxes.iter().map(boxed).sum::<Vec3>();
        }
        let wanted = self.push(wanted, target.z - self.body.origin.z, pipe.as_ref());
        self.lean(wanted);
    }

    /// UpdateFacingDirection: its enemy while he was seen lately, else the way it goes.
    fn turn_to(&mut self, now: f64, target: Vec3, bombs: bool) {
        let origin = self.body.origin;
        let recent = self.flags & AGGRESSIVE != 0 || self.last_seen + FACES_FOR > now;
        let rushing = self.attack == Attack::Bullrush;
        let to_enemy = self.target - origin;
        if self.enemy.is_some() && !rushing {
            if self.pather.is_leading() {
                let bombs = bombs || self.bombs.carpet;
                self.face = if bombs { target - origin } else { to_enemy };
            } else if recent {
                self.face = to_enemy;
            }
            return;
        }
        let way = target - origin;
        let far = way.truncate().length();
        self.face = if far > 50. {
            way
        } else if far > 1. && recent && self.rush.shoots_idle_player() {
            to_enemy.with_z(0.)
        } else {
            self.body.axes().0
        };
    }

    /// The acceleration that would bring it to `target` in one second, holding it up as well.
    fn acceleration(&self, target: Vec3) -> Vec3 {
        2. * (target - self.body.origin - self.body.velocity) + Vec3::Z * GRAVITY
    }

    /// ComputeVelocity: the lift for what it wants and one think's impulse along its up axis.
    /// Returns what it wants once limited, which it then leans into.
    fn push(&mut self, mut wanted: Vec3, below: f32, pipe: Option<&Pipe>) -> Vec3 {
        // Never falling faster than 0.2 g nor climbing faster than 2 g.
        wanted.z = wanted.z.clamp(GRAVITY * 0.2, GRAVITY * 2.);
        let mut sideways = (wanted.x.abs() + wanted.y.abs()) * 0.1;
        // Far over its path it keeps from going sideways, to come down.
        let limited = sideways + (2.5 * GRAVITY * 0.2 - sideways) * ramp(-below, 500., 1000.);
        let share = if limited != 0. && sideways != 0. {
            limited / sideways
        } else {
            1.
        };
        if share < 1. {
            wanted.x *= share;
            wanted.y *= share;
            sideways = limited;
        }
        let up = self.body.axes().2;
        let kept = if self.enemy_drives {
            LIFT_KEPT_VEHICLE
        } else {
            LIFT_KEPT
        };
        self.lift = self.lift * kept + (wanted.z + sideways) * DT * (1. - kept);
        self.body.drag();
        let mut impulse = up * self.lift - Vec3::Z * GRAVITY * DT;
        if let Some(pipe) = pipe {
            pipe.hold(&mut impulse, self.body.velocity);
        }
        self.body.velocity += impulse;
        wanted
    }

    /// ComputeAngularVelocity: it leans so that its up axis points where it wants to accelerate,
    /// and turns to its facing, each no faster than its mechanics allow.
    fn lean(&mut self, wanted: Vec3) {
        const REACHES_IN: f32 = 0.6;
        const LIMIT: Vec3 = Vec3::new(300., 120., 300.);
        let up = wanted.normalize_or(Vec3::Z);
        let (forward, right, _) = self.body.axes();
        let pitch = (forward.dot(up).asin().to_degrees() * 0.75).clamp(-30., 45.);
        // A blast's roll counts in radians: the whole 45 degrees until it has eased off.
        let struck = self.ease_roll();
        let roll = (right.dot(up).asin() + struck)
            .to_degrees()
            .clamp(-45., 45.);
        let yaw = if self.face.truncate().length() < 1e-3 {
            self.body.angles.y
        } else {
            self.face.y.atan2(self.face.x).to_degrees()
        };
        let goal = Vec3::new(pitch, yaw, roll);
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

    /// The model's weapon_pitch, weapon_yaw and rudder, degrees.
    pub fn pose(&self) -> [f32; 3] {
        let rudder = -1.5 * self.body.spin.y.clamp(-30., 30.);
        [-self.gun.pitch, self.gun.yaw, rudder]
    }
}

/// While it leads, the space around its path it is held in (ComputeVelocity's segment distances).
struct Pipe {
    /// Toward the path, and how far off it is.
    inward: Vec3,
    off: f32,
    /// It is let be this far off, and pulled back from beyond the second.
    inner: f32,
    outer: f32,
}

impl Pipe {
    fn new(h: &Helicopter, view: &View, (off, limit): (f32, f32), height: f32) -> Self {
        let (mut inner, mut outer) = (off + 100., off + 200.);
        if limit != 0. {
            (inner, outer) = (inner.min(limit - 200.), outer.min(limit - 100.));
        }
        let mut point = h.pather.closest_point(view).1;
        // Up to its extra height it is over the path, not off it.
        point.z = view.origin.z.clamp(point.z, point.z + height);
        let way = point - view.origin;
        Self {
            inward: way.normalize_or_zero(),
            off: way.length(),
            inner,
            outer,
        }
    }

    fn pull(&self) -> Vec3 {
        if self.outer == 0. {
            return Vec3::ZERO;
        }
        self.inward * (self.off - self.outer).clamp(0., 200.)
    }

    /// Outside it takes back a tenth of what goes farther out, of the impulse and of the speed.
    fn hold(&self, impulse: &mut Vec3, velocity: Vec3) {
        if self.inner == 0. || self.off <= self.inner {
            return;
        }
        for outward in [impulse.dot(self.inward), velocity.dot(self.inward)] {
            *impulse -= self.inward * (outward.min(0.) * 0.1);
        }
    }
}

/// SimpleSpline.
fn spline(x: f32) -> f32 {
    x * x * (3. - 2. * x)
}

/// ClampSplineRemapVal onto 0..1.
fn ramp(value: f32, from: f32, to: f32) -> f32 {
    spline(((value - from) / (to - from)).clamp(0., 1.))
}

/// RandomInt.
fn pick(roll: f32, least: i32, most: i32) -> i32 {
    least + (roll * (most - least + 1) as f32) as i32
}

#[cfg(test)]
mod tests;
