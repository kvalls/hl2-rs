//! The strider's minigun (CStriderMinigun): it looks around without a target, turns to one within
//! its arc, and fires bursts that begin beside the target and are led onto it.

use crate::attention::approach;
use crate::view_control::angles_toward;
use glam::{Mat4, Vec3};
use serde::Serialize;
use std::time::Duration;

/// The gun's arc, degrees to each side.
const YAW: f32 = 90.;
const PITCH: f32 = 45.;
/// This close to the end of its arc it is pegged and holds its fire, except when it points up.
const PEG: f32 = 1.;
/// STRIDER_DEFAULT_SHOOT_DURATION, _VARIATION, _DOWNTIME and _ON_TARGET_TIME, seconds.
const BURST: f32 = 2.5;
const VARIATION: f32 = 1.;
pub const DOWNTIME: f64 = 1.;
const ON_TARGET: f64 = 0.5;
/// STRIDER_SUBSEQUENT_TARGET_DURATION: what a burst has left when it changes targets.
const NEXT_TARGET: f32 = 1.5;
/// The base game's default rate is five rounds a second.
const BETWEEN_ROUNDS: Duration = Duration::from_millis(200);
/// Ammo StriderMinigun, an NPC's: hits this hard on whomever it strikes.
pub const DAMAGE: f32 = 15.;
pub const AMMO: &str = "StriderMinigun";
/// A burst begins only at somebody within 45 degrees of where it faces.
const AHEAD: f32 = 0.707;
/// CBasePlayer's field of view.
const PLAYER_SEES: f32 = 0.766;

/// Whom the gun can shoot at, as it needs him.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub entity: usize,
    pub player: bool,
    pub origin: Vec3,
    /// WorldSpaceCenter and BodyTarget.
    pub center: Vec3,
    pub aim: Vec3,
    pub eye: Vec3,
    /// Where he looks, and his right.
    pub look: Vec3,
    pub right: Vec3,
    /// The gun has a free line to him.
    pub clear: bool,
}

/// The gun and its strider at one think.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub now: f64,
    pub dt: f32,
    /// The frame of the `MiniGunBase` attachment.
    pub mount: Mat4,
    pub eye: Vec3,
    pub facing: Vec3,
    /// Its enemy, and what it was told to shoot at.
    pub enemy: Option<Target>,
    pub ordered: Option<Target>,
}

/// One axis: where it is, where it goes and how fast (StriderMinigunAnimController_t).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct Axis {
    now: f32,
    goal: f32,
    rate: f32,
}
impl Axis {
    fn step(&mut self, dt: f32) {
        self.now = approach(self.goal, self.now, self.rate * dt);
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Minigun {
    /// Off by DisableMinigun, and while a script has the strider.
    enabled: bool,
    pub shooting: bool,
    /// While it shoots, when the burst ends; else when the next may begin.
    until: f64,
    length: f32,
    next_round: f64,
    next_twitch: f64,
    sweeps_yaw: bool,
    yaw: Axis,
    pitch: Axis,
    target: Option<usize>,
    /// ShootAtTarget: a map's target, rather than its enemy.
    ordered: bool,
    /// Where the burst begins.
    anchor: Option<Vec3>,
    /// Rounds on the target in a row.
    pub on_target: u32,
}

impl Minigun {
    pub fn new(now: f64) -> Self {
        let axis = |rate| Axis {
            rate,
            ..Axis::default()
        };
        Self {
            enabled: true,
            shooting: false,
            until: now,
            length: BURST,
            next_round: f64::MAX,
            next_twitch: now,
            sweeps_yaw: false,
            yaw: axis(360.),
            pitch: axis(180.),
            target: None,
            ordered: false,
            anchor: None,
            on_target: 0,
        }
    }
    /// The model's miniGunYaw and miniGunPitch.
    pub fn aim(&self) -> (f32, f32) {
        (self.yaw.now, self.pitch.now)
    }
    pub fn target(&self) -> Option<usize> {
        self.target
    }
    /// Whom a map told it to shoot at.
    pub fn order(&self) -> Option<usize> {
        self.target.filter(|_| self.ordered)
    }
    /// Enable: a gun that is switched off looks straight ahead.
    pub fn enable(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            for axis in [&mut self.yaw, &mut self.pitch] {
                (axis.now, axis.goal) = (0., 0.);
            }
        }
    }
    /// StopShootingForSeconds.
    pub fn hold(&mut self, now: f64, seconds: f64, roll: &mut dyn FnMut() -> f32) {
        self.shooting = false;
        self.until = now + seconds;
        self.next_round = f64::MAX;
        self.on_target = 0;
        self.next_twitch = now + f64::from(between(2., 4., roll));
    }
    /// ShootAtTarget: at once and for `seconds` (4 to 8 when a map gives none), whoever else is
    /// its enemy.
    pub fn shoot_at(
        &mut self,
        target: &Target,
        seconds: f32,
        now: f64,
        roll: &mut dyn FnMut() -> f32,
    ) {
        let seconds = if seconds > 0. {
            seconds
        } else {
            between(4., 8., roll)
        };
        self.enabled = true;
        self.take(Some(target.entity), true);
        self.begin(target, seconds, (now, target.eye), roll);
    }

    fn take(&mut self, target: Option<usize>, ordered: bool) {
        (self.target, self.ordered) = (target, ordered);
        self.on_target = 0;
    }

    /// One think. Returns where it fires a round, if it does.
    pub fn think(&mut self, facts: &Facts, roll: &mut dyn FnMut() -> f32) -> Option<Vec3> {
        // A missing or replaced target also cancels an order during a hold.
        // Leave an existing cooldown alone when no burst is active.
        if self.ordered && facts.ordered.map(|t| t.entity) != self.target {
            self.take(None, false);
            if self.shooting {
                self.hold(facts.now, DOWNTIME, roll);
            }
            return None;
        }
        if !self.enabled {
            return None;
        }
        let enemy = facts.enemy.as_ref();
        let current = if self.ordered {
            facts.ordered.as_ref()
        } else {
            self.follow_enemy(facts, roll);
            enemy
        };
        match current {
            Some(target) => self.turn_to(target.aim, facts.mount),
            None => self.look_around(facts.now, roll),
        }
        self.yaw.step(facts.dt);
        self.pitch.step(facts.dt);
        self.start_or_stop(current, facts, roll);
        self.fire(current, facts)
    }

    /// Takes its strider's enemy. A burst goes on from the old one to the new.
    fn follow_enemy(&mut self, facts: &Facts, roll: &mut dyn FnMut() -> f32) {
        let enemy = facts.enemy.map(|e| e.entity);
        if self.target == enemy {
            return;
        }
        self.take(enemy, false);
        if self.shooting {
            self.length = NEXT_TARGET + between(0., 0.5, roll);
            self.until = facts.now + f64::from(self.length);
        }
    }

    /// Without a target it swings one axis to a random angle and turns the other the other way,
    /// so that it sweeps across its view.
    fn look_around(&mut self, now: f64, roll: &mut dyn FnMut() -> f32) {
        if self.next_twitch > now {
            return;
        }
        self.sweeps_yaw = !self.sweeps_yaw;
        if self.sweeps_yaw {
            self.yaw.goal = between(-YAW, YAW, roll);
            self.yaw.rate = between(360., 720., roll);
            self.pitch.goal = -self.pitch.goal;
        } else {
            self.pitch.goal = between(-PITCH, PITCH, roll);
            self.pitch.rate = between(270., 360., roll);
            self.yaw.goal = -self.yaw.goal;
        }
        self.next_twitch = now + f64::from(between(0.3, 2., roll));
    }

    /// AimAtPoint: half of what it is off by, each think.
    fn turn_to(&mut self, point: Vec3, mount: Mat4) {
        let local = mount.inverse().transform_point3(point);
        let (off_pitch, off_yaw) = angles_toward(local);
        self.pitch.goal = (self.pitch.goal + 0.5 * off_pitch).clamp(-PITCH, PITCH);
        self.yaw.goal = (self.yaw.goal - 0.5 * off_yaw).clamp(-YAW, YAW);
    }

    fn start_or_stop(
        &mut self,
        current: Option<&Target>,
        facts: &Facts,
        roll: &mut dyn FnMut() -> f32,
    ) {
        if self.shooting {
            if facts.now > self.until || current.is_none() {
                if self.ordered {
                    self.take(None, false);
                }
                self.hold(facts.now, DOWNTIME, roll);
            }
            return;
        }
        let Some(target) = current else {
            return;
        };
        let across = (target.center - facts.eye).truncate().normalize_or_zero();
        let ahead = across.dot(facts.facing.truncate().normalize_or_zero()) > AHEAD;
        if facts.now >= self.until && ahead && (self.ordered || target.clear) {
            let seconds = BURST + between(0., VARIATION, roll);
            self.begin(target, seconds, (facts.now, facts.eye), roll);
        }
    }

    /// StartShooting. The burst begins 60 to 120 units beside the target and 80 to 200 under it;
    /// at a player who does not see the strider, where he looks or over his head.
    fn begin(
        &mut self,
        target: &Target,
        seconds: f32,
        (now, eye): (f64, Vec3),
        roll: &mut dyn FnMut() -> f32,
    ) {
        self.shooting = true;
        self.next_round = now;
        self.length = seconds;
        self.until = now + f64::from(seconds);
        self.next_twitch = f64::MAX;
        let to_me = (eye - target.eye).truncate().normalize_or_zero();
        let look = target.look.truncate().normalize_or_zero();
        let anchor = if !target.player || to_me.dot(look) > PLAYER_SEES || eye == target.eye {
            let side = between(60., 120., roll) * if roll() < 0.5 { -1. } else { 1. };
            target.center + target.right * side - Vec3::Z * between(80., 200., roll)
        } else if to_me.dot(look) > -0.95 {
            target.eye + target.look * 320.
        } else {
            let over = Vec3::Z * between(160., 240., roll);
            target.eye + over + target.right * between(-100., 100., roll)
        };
        self.anchor = Some(anchor);
    }

    /// Is the gun turned as far as it can go? Straight up does not count.
    fn pegged(&self) -> bool {
        let up = self.pitch.now <= PEG - PITCH;
        let down = self.pitch.now >= PITCH - PEG;
        !up && (down || self.yaw.now.abs() >= YAW - PEG)
    }

    /// The next round: led from the anchor to the enemy over the burst, and on him for its last
    /// half second.
    fn fire(&mut self, current: Option<&Target>, facts: &Facts) -> Option<Vec3> {
        if self.next_round > facts.now || self.pegged() {
            return None;
        }
        let target = current?;
        // Schedule from this shot. Adding 0.2 in floating point can put a deadline
        // just past a think that falls exactly on the next 200 ms boundary.
        let fired = Duration::try_from_secs_f64(facts.now).ok()?;
        self.next_round = fired.checked_add(BETWEEN_ROUNDS)?.as_secs_f64();
        if self.ordered {
            return Some(target.origin);
        }
        let left = (self.until - facts.now - ON_TARGET) as f32;
        let share = (left / self.length).max(0.);
        let anchor = self.anchor.unwrap_or(target.aim);
        let at = target.aim + (anchor - target.aim) * share;
        if share == 0. {
            self.anchor = Some(at);
            self.on_target += 1;
        }
        Some(at)
    }
}

/// A random number from `low` to `high`; `roll` gives 0 to 1.
pub(super) fn between(low: f32, high: f32, roll: &mut dyn FnMut() -> f32) -> f32 {
    low + (high - low) * roll()
}

impl Minigun {
    /// OnStateChange: silent while a script has the strider, and as a map left it afterwards.
    pub(super) fn enable_unless_scripted(&mut self, armed: bool, scripted: bool) {
        let on = armed && !scripted;
        if self.enabled != on && self.order().is_none() {
            self.enable(on);
        }
    }
}
