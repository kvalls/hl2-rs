//! npc_turret_floor and npc_turret_ceiling (Source SDK server/hl2/npc_turret_floor.cpp and
//! npc_turret_ceiling.cpp): closed until somebody it dislikes comes into view, then it opens,
//! sweeps and pings, turns its gun and fires; it closes again when it has seen nobody for a while.
//! A floor turret that lies on its side thrashes, fires wildly and shuts down until it stands
//! again. Decisions only. The caller supplies senses and attachment poses and executes commands.

use super::memory::Enemies;
use super::relationships::Class;
use super::scanner::flash::Eye;
use crate::projectile_visuals::eyes::dimmed;
use crate::view_control::angles_toward;
use glam::{Mat4, Vec3};
use serde::Serialize;

pub const FLOOR: &str = "npc_turret_floor";
pub const CEILING: &str = "npc_turret_ceiling";
pub const GLOW_SPRITE: &str = "sprites/glow1";
/// The attachment the gun fires and looks from, and the one its glow sits on.
pub const MUZZLE: &str = "eyes";
pub const LIGHT: &str = "light";

const PING: [&str; 2] = ["NPC_FloorTurret.Ping", "NPC_CeilingTurret.Ping"];
const ALERT: [&str; 2] = ["NPC_FloorTurret.Alert", "NPC_CeilingTurret.Alert"];
const DEPLOY: [&str; 2] = ["NPC_FloorTurret.Deploy", "NPC_CeilingTurret.Deploy"];
const RETIRE: [&str; 2] = ["NPC_FloorTurret.Retire", "NPC_CeilingTurret.Retire"];
const MOVE: [&str; 2] = ["NPC_FloorTurret.Move", "NPC_CeilingTurret.Move"];
const ACTIVATE: [&str; 2] = ["NPC_FloorTurret.Activate", "NPC_CeilingTurret.Active"];
const SHOTS: [&str; 2] = ["NPC_FloorTurret.ShotSounds", "NPC_CeilingTurret.ShotSounds"];
const DIE: [&str; 2] = ["NPC_FloorTurret.Die", "NPC_CeilingTurret.Die"];
const DRY_FIRE: &str = "NPC_FloorTurret.DryFire";
// The ceiling turret uses Active on acquisition, Activate for an empty gun.
const DRY_ACTIVATE: [&str; 2] = [ACTIVATE[0], "NPC_CeilingTurret.Activate"];
const RETRACT: &str = "NPC_FloorTurret.Retract";
const ALARM: &str = "NPC_FloorTurret.Alarm";
const ALARM_PING: &str = "NPC_FloorTurret.AlarmPing";
const DESTRUCT: &str = "NPC_FloorTurret.Destruct";
pub const SOUNDS: &[&str] = &[
    PING[0],
    PING[1],
    ALERT[0],
    ALERT[1],
    DEPLOY[0],
    DEPLOY[1],
    RETIRE[0],
    RETIRE[1],
    MOVE[0],
    MOVE[1],
    ACTIVATE[0],
    ACTIVATE[1],
    SHOTS[0],
    SHOTS[1],
    DIE[0],
    DIE[1],
    DRY_FIRE,
    RETRACT,
    DRY_ACTIVATE[1],
    ALARM,
    ALARM_PING,
    DESTRUCT,
];

const AUTO_ACTIVATE: u32 = 0x20;
const START_INACTIVE: u32 = 0x40;
/// SF_FLOOR_TURRET_FASTRETIRE; the ceiling turret's bit is NEVERRETIRE.
const FAST_OR_NEVER_RETIRE: u32 = 0x80;
const OUT_OF_AMMO: u32 = 0x100;

const TICK: f64 = modkit_core::movement::TICK as f64;
/// FLOOR_TURRET_MAX_WAIT and CEILING_TURRET_MAX_WAIT, then FLOOR_TURRET_SHORT_WAIT.
const MAX_WAIT: f64 = 5.;
const SHORT_WAIT: f64 = 2.;
const PING_EVERY: f64 = 1.;
/// DOT_10DEGREE: how far off its aim it still fires, and at arm's length (45 degrees).
const AIM_SLOP: f32 = 0.9848;
// The close-range test uses the four-decimal cutoff, including a shot just over 45°.
const CLOSE_SLOP: f32 = 7071. / 10000.;
const CLOSE_RANGE: f32 = 60.;
/// SELF_DESTRUCT_DURATION and the beeps' delays and pitches from first to last.
const DESTRUCT_TIME: f64 = 4.;
const BEEP_DELAY: (f64, f64) = (0.75, 0.1);
const BEEP_PITCH: (f32, f32) = (100., 225.);
/// The up axis' height below which a turret lies on its side (OnSide).
const UPRIGHT: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Kind {
    Floor,
    Ceiling,
}
impl Kind {
    pub fn for_class(class: &str) -> Option<Self> {
        match class {
            FLOOR => Some(Self::Floor),
            CEILING => Some(Self::Ceiling),
            _ => None,
        }
    }
    /// FLOOR_TURRET_RANGE, CEILING_TURRET_RANGE.
    pub fn range(self) -> f32 {
        [1200., 1500.][self as usize]
    }
    /// m_flFieldOfView.
    pub fn field_of_view(self) -> f32 {
        [0.4, 0.][self as usize]
    }
    /// How far its gun turns in one think: MaxYawSpeed 360 over 0.05 s and 0.1 s.
    fn turn_speed(self) -> f32 {
        [18., 36.][self as usize]
    }
    fn activity(self, pose: Pose) -> &'static str {
        match (self, pose) {
            (Self::Floor, Pose::Closed) => "ACT_FLOOR_TURRET_CLOSED_IDLE",
            (Self::Floor, Pose::Opening) => "ACT_FLOOR_TURRET_OPEN",
            (Self::Floor, Pose::Open) => "ACT_FLOOR_TURRET_OPEN_IDLE",
            (Self::Floor, Pose::Firing) => "ACT_FLOOR_TURRET_FIRE",
            (Self::Floor, Pose::Closing) => "ACT_FLOOR_TURRET_CLOSE",
            (Self::Ceiling, Pose::Closed) => "ACT_CEILING_TURRET_CLOSED_IDLE",
            (Self::Ceiling, Pose::Opening) => "ACT_CEILING_TURRET_OPEN",
            (Self::Ceiling, Pose::Open) => "ACT_CEILING_TURRET_OPEN_IDLE",
            (Self::Ceiling, Pose::Firing) => "ACT_CEILING_TURRET_FIRE",
            (Self::Ceiling, Pose::Closing) => "ACT_CEILING_TURRET_CLOSE",
        }
    }
}

/// The activity its body plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Pose {
    Closed,
    Opening,
    Open,
    Firing,
    Closing,
}

/// Its think function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Mode {
    /// AutoSearchThink: closed, it waits for somebody to walk into its view.
    Watching,
    Deploying,
    Searching,
    Active,
    /// SuppressThink: it fires where it saw its enemy last.
    Suppressing,
    Retiring,
    /// DisabledThink: off until it is enabled.
    Off,
    /// TippedThink: on its side, it thrashes and fires.
    Tipped,
    /// InactiveThink: it lies there, dead until it stands again.
    Down,
    SelfDestructing,
    /// BreakThink.
    Breaking,
    /// The ceiling turret's DeathThink.
    Dying,
    Gone,
}

/// The eye's glow: color, the sprite's scale and its brightness of 255.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Glow([u8; 3], f32, f32);
/// eyeState_t: the glow it goes to, and how long that takes (SetEyeState).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Look {
    SeesTarget,
    Seeking,
    Dormant,
    Dead,
    Disabled,
    Alarm,
}
impl Look {
    fn glow(self, lit: bool) -> (Glow, f64) {
        const RED: [u8; 3] = [255, 0, 0];
        const GREEN: [u8; 3] = [0, 255, 0];
        const ORANGE: [u8; 3] = [255, 128, 0];
        match (self, lit) {
            (Self::SeesTarget, _) => (Glow(RED, 0.4, 164.), 0.1),
            (Self::Seeking, true) => (Glow(ORANGE, 0.25, 164.), 0.1),
            (Self::Seeking, false) => (Glow(ORANGE, 0.2, 64.), 0.1),
            (Self::Dormant, _) => (Glow(GREEN, 0.1, 64.), 0.5),
            (Self::Dead, _) => (Glow(RED, 0.1, 0.), 3.),
            (Self::Disabled, _) => (Glow(GREEN, 0.1, 0.), 1.),
            (Self::Alarm, true) => (Glow(RED, 0.75, 192.), 0.05),
            (Self::Alarm, false) => (Glow(RED, 0.25, 64.), 0.25),
        }
    }
}

/// The enemy it would choose now (BestEnemy).
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub entity: usize,
    pub class: Class,
    /// BodyTarget, WorldSpaceCenter and the origin.
    pub body: Vec3,
    pub center: Vec3,
    pub origin: Vec3,
    /// FInViewCone; FVisible, with nothing between the turret's middle and its muzzle.
    pub in_view: bool,
    pub visible: bool,
}

/// The world at one of its thinks.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub now: f64,
    /// Its body, and the frame of the `MUZZLE` attachment.
    pub body: Mat4,
    pub muzzle: Mat4,
    pub eye: Vec3,
    pub target: Option<Target>,
    /// Its running animation is over.
    pub finished: bool,
    /// The player holds it.
    pub carried: bool,
    /// The caller's motor would make no further move toward the body's facing.
    pub at_rest: bool,
}
impl Facts {
    /// Its body's pitch and yaw (GetAbsAngles).
    fn ahead(&self) -> (f32, f32) {
        angles_toward(self.body.x_axis.truncate())
    }
    fn aim(&self) -> Vec3 {
        self.muzzle.x_axis.truncate().normalize_or(Vec3::X)
    }
}

fn on_side(body: Mat4) -> bool {
    body.z_axis.z < UPRIGHT
}

/// One bullet: from the muzzle along `direction`, spread over a cone (CShotManipulator).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub origin: Vec3,
    pub direction: Vec3,
    pub spread: f32,
    pub bias: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collision {
    Normal,
    Debris,
    DebrisTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activator {
    None,
    Turret,
    Inflictor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// A sound script entry, with a pitch of its own if one is given.
    Sound(&'static str, Option<i32>),
    StopSound(&'static str),
    Play(&'static str),
    Fire(&'static str, Activator),
    /// Requested world pitch and yaw, and maximum movement on either axis in degrees.
    Face {
        goal: (f32, f32),
        step: f32,
    },
    Shoot(Shot),
    Collision(Collision),
    /// Smoke and sparks somewhere on it (the ceiling turret's DeathThink).
    Smoke,
    /// ExplosionCreate without damage.
    Explode,
    /// BreakThink: a small blast, its pieces, and it is gone.
    Break,
}

#[derive(Clone, Debug, Serialize)]
pub struct Turret {
    pub kind: Kind,
    flags: u32,
    /// `minhealthdmg`: hits below it do nothing to a ceiling turret.
    pub min_damage: f32,
    pub mode: Mode,
    pub pose: Pose,
    pub enabled: bool,
    auto_start: bool,
    /// It is open and looks for targets (m_bActive).
    pub active: bool,
    pub alive: bool,
    pub next_think: f64,
    shot_time: f64,
    last_sight: f64,
    thrash_until: f64,
    ping_time: f64,
    next_activate: f64,
    destruct_start: f64,
    /// m_vecEnemyLKP.
    last_known: Vec3,
    /// Updated by the caller when it senses and chooses enemies.
    pub memories: Enemies,
    pub enemy: Option<usize>,
    goal: (f32, f32),
    look: Look,
    lit: bool,
    glow: Glow,
    last_glow: Glow,
    glow_since: f64,
    glow_fade: f64,
}

/// SetNextThink rounds to ticks.
fn ticks(seconds: f64) -> f64 {
    (0.5 + seconds / TICK).floor() * TICK
}
fn between((low, high): (f64, f64), roll: f32) -> f64 {
    low + (high - low) * f64::from(roll)
}

type Out<'a> = &'a mut Vec<Command>;
/// Random numbers from 0 to 1.
pub type Roll<'a> = &'a mut dyn FnMut() -> f32;

impl Turret {
    pub fn for_entity(e: &modkit_core::Entity, body: Mat4, now: f64, roll: Roll) -> Option<Self> {
        let kind = Kind::for_class(e.class())?;
        let mut flags = crate::npc_makers::flags(e);
        if kind == Kind::Floor {
            // Spawn sets it whatever the map says.
            flags |= AUTO_ACTIVATE;
        }
        let enabled = flags & START_INACTIVE == 0;
        let auto_start = flags & AUTO_ACTIVATE != 0;
        let watches = auto_start && enabled && !(kind == Kind::Floor && on_side(body));
        let look = if watches {
            Look::Dormant
        } else {
            Look::Disabled
        };
        let glow = look.glow(false).0;
        Some(Self {
            kind,
            flags,
            min_damage: crate::entities::number(e, "minhealthdmg", 0.).trunc(),
            mode: if watches { Mode::Watching } else { Mode::Off },
            pose: Pose::Closed,
            enabled,
            auto_start,
            active: false,
            alive: true,
            next_think: now + ticks(between((0.1, 0.3), roll())),
            shot_time: 0.,
            last_sight: 0.,
            thrash_until: 0.,
            ping_time: 0.,
            next_activate: 0.,
            destruct_start: 0.,
            last_known: Vec3::ZERO,
            memories: Enemies::default(),
            enemy: None,
            goal: (0., 0.),
            look,
            lit: false,
            glow,
            last_glow: glow,
            glow_since: now,
            glow_fade: 1.,
        })
    }

    pub fn has_ammo(&self) -> bool {
        self.flags & OUT_OF_AMMO == 0
    }
    /// DepleteAmmo and RestoreAmmo.
    pub fn set_ammo(&mut self, has: bool) {
        if self.kind == Kind::Floor {
            self.flags = self.flags & !OUT_OF_AMMO | if has { 0 } else { OUT_OF_AMMO };
        }
    }
    /// Classify and CanBeAnEnemyOf, before the observer's relationship check.
    pub fn counts(&self, observer: Class, body: Mat4) -> bool {
        self.enabled
            && self.alive
            && (self.kind != Kind::Floor
                || (!on_side(body) && (self.has_ammo() || observer != Class::PlayerAllyVital)))
    }

    /// Enable, Disable and Toggle.
    pub fn switch(&mut self, on: Option<bool>, body: Mat4, now: f64) {
        let on_side = on_side(body);
        let toggled = on.is_none() && self.kind == Kind::Floor && (on_side || !self.alive);
        if toggled || matches!(self.mode, Mode::Dying | Mode::Gone) {
            return;
        }
        if on.unwrap_or(!self.enabled) {
            self.enable(on_side, now);
        } else {
            self.disable(on_side, now);
        }
    }
    fn destructing(&self) -> bool {
        matches!(self.mode, Mode::SelfDestructing | Mode::Breaking)
    }
    fn enable(&mut self, on_side: bool, now: f64) {
        if self.destructing() {
            return;
        }
        self.enabled = true;
        if self.kind == Kind::Floor && (on_side || !self.alive) {
            return;
        }
        self.auto_start |= self.flags & AUTO_ACTIVATE != 0;
        self.go(Mode::Deploying, now + ticks(0.05));
    }
    fn disable(&mut self, on_side: bool, now: f64) {
        if self.kind == Kind::Floor {
            if on_side || !self.alive || self.destructing() {
                return;
            }
            if !self.enabled {
                self.mode = Mode::Off;
                return;
            }
        }
        self.enabled = false;
        self.auto_start = false;
        self.enemy = None;
        self.go(Mode::Retiring, now + ticks(0.1));
    }
    fn go(&mut self, mode: Mode, at: f64) {
        self.mode = mode;
        self.next_think = at;
    }

    /// InputSelfDestruct.
    pub fn self_destruct(&mut self, now: f64) {
        if self.kind != Kind::Floor || self.mode == Mode::Gone {
            return;
        }
        self.destruct_start = now;
        self.ping_time = now;
        self.go(Mode::SelfDestructing, now + ticks(0.1));
    }
    /// OnTakeDamage: it searches longer, and a closed one opens and looks around in anger.
    pub fn provoked(&mut self, now: f64) {
        if self.kind != Kind::Floor {
            return;
        }
        self.last_sight = now + MAX_WAIT;
        let idle = self.alive && self.enabled && self.auto_start && self.pose == Pose::Closed;
        if idle && !self.destructing() {
            self.mode = Mode::Deploying;
        }
    }
    /// Ceiling damage is scaled before checking minhealthdmg. Health belongs to the caller.
    pub fn ceiling_damage(&self, damage: f32) -> f32 {
        let scaled = if self.active { damage } else { damage * 0.1 };
        if self.kind == Kind::Ceiling
            && !matches!(self.mode, Mode::Dying | Mode::Gone)
            && scaled >= self.min_damage
        {
            scaled
        } else {
            0.
        }
    }
    /// On lethal damage the ceiling turret blows up and shuts.
    pub fn die(&mut self, now: f64) -> Vec<Command> {
        if self.kind != Kind::Ceiling || matches!(self.mode, Mode::Dying | Mode::Gone) {
            return Vec::new();
        }
        self.go(Mode::Dying, now + ticks(0.1));
        vec![
            Command::Explode,
            Command::StopSound(ALERT[1]),
            Command::Fire("OnDamaged", Activator::Inflictor),
        ]
    }
    /// Whether it looks for anybody in its next think.
    pub fn senses(&self) -> bool {
        matches!(
            self.mode,
            Mode::Watching | Mode::Searching | Mode::Active | Mode::Suppressing
        )
    }

    pub fn due(&self, now: f64) -> bool {
        now + TICK * 0.5 >= self.next_think
    }

    pub fn think(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.next_think = f64::INFINITY;
        if self.senses() {
            self.enemy = f.target.map(|t| t.entity);
        }
        if self.kind == Kind::Floor && self.tips(f, roll, out) {
            return;
        }
        match self.mode {
            Mode::Watching => self.watch(f, roll, out),
            Mode::Deploying => self.deploy(f, out),
            Mode::Searching => self.search(f, out),
            Mode::Active if self.kind == Kind::Ceiling => self.engage_from_above(f, roll, out),
            Mode::Active => self.engage(f, roll, out),
            Mode::Suppressing => self.suppress(f, roll, out),
            Mode::Retiring => self.retire(f, out),
            Mode::Off => self.stay_off(f, out),
            Mode::Tipped => self.thrash(f, roll, out),
            Mode::Down => self.lie(f, out),
            Mode::SelfDestructing => self.count_down(f, roll, out),
            Mode::Breaking => {
                out.push(Command::Sound(DESTRUCT, None));
                out.push(Command::Break);
                self.mode = Mode::Gone;
            }
            Mode::Dying => self.shut_down(f, out),
            Mode::Gone => {}
        }
    }

    /// The floor turret's PreThink: once it lies on its side it is out of the fight.
    fn tips(&mut self, f: &Facts, roll: Roll, out: Out) -> bool {
        let stands = matches!(
            self.mode,
            Mode::Watching
                | Mode::Deploying
                | Mode::Searching
                | Mode::Active
                | Mode::Suppressing
                | Mode::Retiring
        );
        if !stands || f.carried || !on_side(f.body) {
            return false;
        }
        self.alive = false;
        self.enemy = None;
        if self.has_ammo() {
            self.thrash_until = f.now + between((2., 2.5), roll());
            self.go(Mode::Tipped, f.now + ticks(0.05));
            self.set_look(Look::SeesTarget, f.now);
            out.push(Command::Sound(ALARM, None));
        } else {
            // Its next think is never set: it stays down.
            self.mode = Mode::Down;
            self.set_look(Look::Dead, f.now);
        }
        true
    }

    fn sound(&self, names: [&'static str; 2], out: Out) {
        out.push(Command::Sound(names[self.kind as usize], None));
    }
    /// SetActivity: a running one goes on.
    fn play(&mut self, pose: Pose, out: Out) {
        if self.pose != pose {
            self.pose = pose;
            out.push(Command::Play(self.kind.activity(pose)));
        }
    }

    fn watch(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.next_think = f.now + ticks(between((0.2, 0.4), roll()));
        if f.target.is_some() {
            self.mode = Mode::Deploying;
            self.sound(ALERT, out);
        }
    }

    /// How long this kind's Deploy, Retire and DeathThink wait.
    fn step(&self) -> f64 {
        [ticks(0.05), 0.][self.kind as usize]
    }

    fn deploy(&mut self, f: &Facts, out: Out) {
        self.goal = f.ahead();
        self.next_think = f.now + self.step();
        self.set_look(Look::SeesTarget, f.now);
        if self.pose != Pose::Opening {
            self.active = true;
            self.play(Pose::Opening, out);
            self.sound(DEPLOY, out);
            out.push(Command::Fire("OnDeploy", Activator::None));
        } else if f.finished {
            self.play(Pose::Open, out);
            self.shot_time = f.now + 1.;
            self.mode = Mode::Searching;
            self.sound(MOVE, out);
        }
        self.last_sight = self.patience(f.now);
    }
    /// SetLastSightTime: how long it searches before it closes.
    fn patience(&self, now: f64) -> f64 {
        if self.kind == Kind::Ceiling && self.flags & FAST_OR_NEVER_RETIRE != 0 {
            return f64::INFINITY;
        }
        now + MAX_WAIT
    }

    fn search(&mut self, f: &Facts, out: Out) {
        self.next_think = f.now + ticks(0.05);
        self.play(Pose::Open, out);
        if let Some(target) = f.target {
            // A moment of grace for the player.
            let grace = if target.class == Class::Player {
                0.5
            } else {
                0.1
            };
            self.shot_time = f.now + grace;
            self.last_sight = 0.;
            self.mode = Mode::Active;
            self.set_look(Look::SeesTarget, f.now);
            if self.kind == Kind::Ceiling || f.now > self.next_activate {
                self.sound(ACTIVATE, out);
                self.next_activate = f.now + 3.;
            }
            return;
        }
        if f.now > self.last_sight {
            self.last_sight = 0.;
            self.mode = Mode::Retiring;
            return;
        }
        let (pitch, yaw) = f.ahead();
        let now = f.now as f32;
        self.goal = match self.kind {
            Kind::Floor => (pitch + now.sin() * 15., yaw + (now * 2.).sin() * 60.),
            Kind::Ceiling => (15., yaw + (now * 2.).sin() * 45.),
        };
        self.face(out);
        if self.ping_time <= f.now {
            self.ping_time = f.now + PING_EVERY;
            self.sound(PING, out);
            self.set_look(Look::Seeking, f.now);
        }
    }

    /// Its enemy is gone: it looks for another.
    fn lose(&mut self, f: &Facts, until: f64) {
        if let Some(enemy) = self.enemy.take() {
            self.memories.forget(Some(enemy));
        }
        self.last_sight = until;
        self.mode = Mode::Searching;
        self.goal = f.ahead();
    }
    /// The floor turret's wait after it lost somebody who hid.
    fn short_patience(&self, now: f64) -> f64 {
        let fast = self.flags & FAST_OR_NEVER_RETIRE != 0;
        now + if fast { SHORT_WAIT } else { MAX_WAIT }
    }

    /// The floor turret's ActiveThink.
    fn engage(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.next_think = f.now + ticks(0.1);
        let Some(target) = f.target.filter(|_| self.active) else {
            self.enemy = None;
            self.last_sight = f.now + MAX_WAIT;
            self.mode = Mode::Searching;
            self.goal = f.ahead();
            return;
        };
        self.last_known = target.body;
        let to = target.body - f.eye;
        let distance = to.length();
        if !target.in_view {
            let until = self.short_patience(f.now);
            self.lose(f, until);
            return;
        }
        if !target.visible || distance > self.kind.range() {
            self.lose(f, f.now + SHORT_WAIT);
            self.mode = Mode::Suppressing;
            return;
        }
        if self.shot_time < f.now {
            let (to, aim) = (to / distance.max(1e-6), f.aim());
            let flat = |v: Vec3| v.truncate().normalize_or_zero();
            let near = distance < CLOSE_RANGE;
            let may = !near || flat(to).dot(flat(aim)) >= AIM_SLOP;
            let off = to.dot(aim);
            if may && !self.has_ammo() {
                self.dry_fire(f.now, roll, out);
            } else if may && off >= if near { CLOSE_SLOP } else { AIM_SLOP } {
                self.fire(
                    f,
                    (off >= AIM_SLOP).then_some(target),
                    Some(target.class),
                    out,
                );
            }
        } else {
            self.play(Pose::Open, out);
        }
        self.goal = angles_toward(target.center - f.eye);
        self.face(out);
    }

    /// SuppressThink. Its enemy was forgotten, so without another one it looks around again.
    fn suppress(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.next_think = f.now + ticks(0.1);
        let Some(target) = f.target else {
            self.mode = Mode::Active;
            return;
        };
        if f.now > self.last_sight {
            let until = self.short_patience(f.now);
            self.lose(f, until);
            return;
        }
        let to = self.last_known - f.eye;
        if self.shot_time >= f.now {
            self.play(Pose::Open, out);
        } else if to.dot(f.aim()) >= AIM_SLOP {
            if self.has_ammo() {
                self.fire(f, Some(target), Some(target.class), out);
            } else {
                self.dry_fire(f.now, roll, out);
            }
        }
        self.goal = angles_toward(to);
        self.face(out);
    }

    /// The ceiling turret's ActiveThink: it measures to the enemy's feet, and forgets it at once
    /// when it is out of sight.
    fn engage_from_above(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.next_think = f.now + ticks(0.1);
        let Some(target) = f.target.filter(|_| self.active) else {
            self.enemy = None;
            self.last_sight = self.patience(f.now);
            self.mode = Mode::Searching;
            self.goal = f.ahead();
            return;
        };
        let to = target.origin - f.eye;
        let seen = target.in_view && target.visible && to.length() <= self.kind.range();
        if !seen {
            if self.last_sight == 0. {
                let until = self.patience(f.now);
                self.lose(f, until);
                return;
            }
            self.last_sight = f.now + 0.5;
        }
        if self.shot_time >= f.now {
            self.play(Pose::Open, out);
        } else if to.normalize_or_zero().dot(f.aim()) >= AIM_SLOP {
            if self.has_ammo() {
                self.fire(f, Some(target), None, out);
            } else {
                out.push(Command::Play("ACT_CEILING_TURRET_DRYFIRE"));
                self.dry_fire(f.now, roll, out);
            }
        }
        if seen {
            self.goal = angles_toward(target.center - f.eye);
        }
        self.face(out);
    }

    /// Shoot: at the enemy once the gun points at it, else where the gun points.
    fn fire(&mut self, f: &Facts, at: Option<Target>, against: Option<Class>, out: Out) {
        self.pose = Pose::Firing;
        out.push(Command::Play(self.kind.activity(Pose::Firing)));
        let origin = f.muzzle.w_axis.truncate();
        let aim = f.aim();
        // ai_spread_pattern_focus_time: its first shots at somebody go wider.
        let since = at
            .and_then(|t| self.memories.find(Some(t.entity)))
            .map(|k| k.time_valid);
        let focus = since.map_or(1., |since| ((f.now - since) / 0.8).clamp(0., 1.) as f32);
        out.push(Command::Shoot(Shot {
            origin,
            direction: at.map_or(aim, |t| (t.body - origin).normalize_or(aim)),
            spread: self.spread(against),
            bias: focus,
        }));
        self.sound(SHOTS, out);
    }

    /// GetAttackSpread: ten degrees at average proficiency, better against some; the ceiling
    /// turret's five.
    fn spread(&self, against: Option<Class>) -> f32 {
        if self.kind == Kind::Ceiling {
            return crate::npc_weapons::vector_cone(5.);
        }
        let scale = match against {
            Some(Class::Player | Class::Antlion | Class::Zombie) => 1.,
            Some(Class::Combine) => 1.25,
            _ => 2.,
        };
        crate::npc_weapons::vector_cone(10.) * scale
    }

    fn dry_fire(&mut self, now: f64, roll: Roll, out: Out) {
        out.push(Command::Sound(DRY_FIRE, None));
        self.sound(DRY_ACTIVATE, out);
        let (share, pause) = [(0.5, (1., 2.5)), (0.7, (0.5, 1.5))][self.kind as usize];
        self.shot_time = now;
        if roll() > share {
            self.shot_time += between(pause, roll());
        }
    }

    fn retire(&mut self, f: &Facts, out: Out) {
        self.goal = f.ahead();
        self.next_think = f.now + self.step();
        if self.pose != Pose::Closing {
            self.set_look(Look::Dormant, f.now);
            self.play(Pose::Open, out);
            self.face(out);
            if f.at_rest {
                self.play(Pose::Closing, out);
                self.sound(RETIRE, out);
                out.push(Command::Fire("OnRetire", Activator::None));
            }
        } else if f.finished {
            self.active = false;
            self.last_sight = 0.;
            self.play(Pose::Closed, out);
            if self.auto_start {
                self.go(Mode::Watching, f.now + ticks(0.05));
            } else {
                self.set_look(Look::Disabled, f.now);
                self.mode = Mode::Off;
            }
        }
    }

    /// DisabledThink: even one that is off notices that it fell. A ceiling turret does nothing.
    fn stay_off(&mut self, f: &Facts, out: Out) {
        if self.kind == Kind::Ceiling {
            return;
        }
        self.next_think = f.now + ticks(0.5);
        if on_side(f.body) {
            out.push(Command::Fire("OnTipped", Activator::Turret));
            self.set_look(Look::Dead, f.now);
            out.push(Command::Collision(Collision::Debris));
            self.next_think = f64::INFINITY;
        }
    }

    fn thrash(&mut self, f: &Facts, roll: Roll, out: Out) {
        self.enemy = None;
        self.next_think = f.now + ticks(0.05);
        if !on_side(f.body) {
            self.revive(f, out);
            return;
        }
        let (pitch, yaw) = f.ahead();
        if f.now < self.thrash_until {
            if self.shot_time < f.now {
                if self.has_ammo() {
                    self.fire(f, None, None, out);
                } else {
                    self.dry_fire(f.now, roll, out);
                }
                self.shot_time = f.now + 0.05;
            }
            let mut off = || roll() * 120. - 60.;
            self.goal = (pitch + off(), yaw + off());
            self.face(out);
            return;
        }
        self.goal = (pitch, yaw);
        if self.pose != Pose::Closing {
            self.play(Pose::Open, out);
            self.face(out);
            if f.at_rest {
                self.sound(DIE, out);
                self.play(Pose::Closing, out);
                out.push(Command::Sound(RETRACT, None));
                out.push(Command::Fire("OnDeath", Activator::Turret));
            }
        } else if f.finished {
            self.active = false;
            self.last_sight = 0.;
            self.play(Pose::Closed, out);
            self.face(out);
            if f.at_rest {
                out.push(Command::Fire("OnTipped", Activator::Turret));
                self.set_look(Look::Dead, f.now);
                out.push(Command::Collision(Collision::DebrisTrigger));
                self.go(Mode::Down, f.now + ticks(1.));
            }
        }
    }

    fn lie(&mut self, f: &Facts, out: Out) {
        self.next_think = f.now + ticks(1.);
        if !on_side(f.body) && self.enabled {
            self.revive(f, out);
        }
    }
    /// ReturnToLife: it was set upright again.
    fn revive(&mut self, f: &Facts, out: Out) {
        self.thrash_until = 0.;
        self.alive = true;
        out.push(Command::Collision(Collision::Normal));
        self.enable(false, f.now);
    }

    fn count_down(&mut self, f: &Facts, roll: Roll, out: Out) {
        let since = f.now - self.destruct_start;
        if since >= DESTRUCT_TIME {
            self.go(Mode::Breaking, f.now + ticks(0.1));
            return;
        }
        let share = (since / DESTRUCT_TIME).clamp(0., 1.);
        let delay = BEEP_DELAY.0 + (BEEP_DELAY.1 - BEEP_DELAY.0) * share;
        if f.now > self.ping_time + delay {
            let share = share as f32;
            let pitch = BEEP_PITCH.0 + (BEEP_PITCH.1 - BEEP_PITCH.0) * share;
            out.push(Command::StopSound(ALARM_PING));
            out.push(Command::Sound(ALARM_PING, Some(pitch.floor() as i32)));
            self.set_look(Look::Alarm, f.now);
            self.ping_time = f.now;
            let (pitch, yaw) = f.ahead();
            let mut off = || (roll() * 120. - 60.) * share;
            self.goal = (pitch + off(), yaw + off());
        }
        self.face(out);
        self.next_think = f.now + ticks(0.05);
    }

    /// The ceiling turret's DeathThink.
    fn shut_down(&mut self, f: &Facts, out: Out) {
        self.goal = f.ahead();
        self.next_think = f.now;
        if std::mem::replace(&mut self.alive, false) {
            self.sound(DIE, out);
            self.play(Pose::Closing, out);
            out.push(Command::Smoke);
            return;
        }
        out.push(Command::Smoke);
        if f.finished {
            self.face(out);
            if f.at_rest {
                self.go(Mode::Gone, f64::INFINITY);
            }
        }
    }

    /// Ask for one UpdateFacing step. The caller owns attachment and pose limits.
    fn face(&self, out: Out) {
        out.push(Command::Face {
            goal: self.goal,
            step: self.kind.turn_speed(),
        });
    }

    fn set_look(&mut self, look: Look, now: f64) {
        if matches!(look, Look::Seeking | Look::Alarm) {
            self.lit = !self.lit;
        }
        self.look = look;
        let (glow, fade) = look.glow(self.lit);
        if glow != self.glow {
            self.last_glow = self.glow_at(now);
            (self.glow, self.glow_fade, self.glow_since) = (glow, fade, now);
        }
    }
    fn glow_at(&self, now: f64) -> Glow {
        let share = ((now - self.glow_since) / self.glow_fade).clamp(0., 1.) as f32;
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let (from, to) = (self.last_glow, self.glow);
        Glow(to.0, mix(from.1, to.1), mix(from.2, to.2))
    }
    /// The glow on its eye, while it is lit.
    pub fn eye(&self, now: f64) -> Option<Eye> {
        let Glow(color, scale, brightness) = self.glow_at(now);
        let color = dimmed(color, brightness / 255.);
        (color != [0; 3]).then_some(Eye { color, scale })
    }
}

/// GetAttackDamageScale: a floor turret does twice the damage to antlions and the Combine.
pub fn damage_scale(shooter: &str, victim: Class) -> f32 {
    let double = shooter == FLOOR && matches!(victim, Class::Antlion | Class::Combine);
    if double {
        2.
    } else {
        1.
    }
}

#[cfg(test)]
mod tests;
