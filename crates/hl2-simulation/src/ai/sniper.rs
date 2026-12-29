//! Isolated sniper decisions and bullet flight (Source SDK game/server/hl2/proto_sniper.cpp).
//! The caller supplies targets, traces and observations. The scene does not run this module yet.
use crate::entities::number;
use crate::npc_makers::flags;
use crate::view_control::angles_toward;
use glam::{Quat, Vec3};
use serde::Serialize;
use std::f32::consts::PI;

pub mod bullet;
mod schedule;
use schedule::{cond, Schedule, Step};

/// No model, and nothing but a blast in his nest or fire hurts him.
pub const SF_HIDDEN: u32 = 1 << 16;
/// He only sees the player near his laser.
pub const SF_VIEWCONE: u32 = 1 << 17;
pub const SF_NO_CORPSE: u32 = 1 << 18;
pub const SF_START_DISABLED: u32 = 1 << 19;
/// Paints NPCs in three quarters of the time, and his bullets fly 2.5 times as fast.
pub const SF_FAST: u32 = 1 << 20;
/// Paints on from where his laser is, and leaves decoys alone.
pub const SF_NO_SWEEP: u32 = 1 << 21;

/// info_snipertarget's spawnflags.
pub mod mark {
    pub const SHOOT_ME: u32 = 1;
    pub const NO_INTERRUPT: u32 = 2;
    pub const SNAP_SHOT: u32 = 4;
    pub const RESUME: u32 = 8;
    pub const SNAP_TO: u32 = 16;
}

const FIRE: &str = "NPC_Sniper.FireBullet";
const RELOAD: &str = "NPC_Sniper.Reload";
const HEAR_DANGER: &str = "NPC_Sniper.HearDanger";
pub const DIE: &str = "NPC_Sniper.Die";
pub const SONIC_BOOM: &str = "NPC_Sniper.SonicBoom";
pub const SOUNDS: &[&str] = &[FIRE, RELOAD, HEAR_DANGER, DIE, SONIC_BOOM];

/// A blast further off than 15 feet leaves the sniper alone.
pub const HEALTH: f32 = 10.;
const BLAST_REACH: f32 = 180.;
/// m_flFieldOfView.
pub const FIELD_OF_VIEW: f32 = 0.2;
/// Maximum distance from the laser to the player's eyes under SF_VIEWCONE.
const VIEW_DISTANCE: f32 = 35.;
/// Default aim duration and variation, overridden by PaintInterval and PaintIntervalVariance.
const PAINT: f32 = 1.;
const PAINT_VARIANCE: f32 = 0.75;
/// SNIPER_SUBSEQUENT_PAINT_TIME, within SNIPER_FASTER_ATTACK_PERIOD of the last shot at the player.
const PAINT_AGAIN: f32 = 0.4;
const AGAIN_WITHIN: f64 = 3.;
const PAINT_IN_FOG: f32 = 0.25;
const PAINT_BESIDE: f32 = 1.;
const PAINT_NO_SHOT: f32 = 0.7;
const PAINT_DEAD_PLAYER: f32 = 4.;
const FAST_PAINT: f32 = 0.75;
/// SNIPER_DECOY_RADIUS.
const DECOY_RADIUS: f32 = 256.;
/// How long after a shot he takes a decoy, and then shoots beside an enemy he cannot see.
const TAKES_DECOY_AFTER: f64 = 2.;
const SHOOTS_BESIDE_AFTER: f64 = 2.5;
/// SNIPER_SNAP_SHOT_VELOCITY.
const SNAP_SHOT_SPEED: f32 = 125.;
/// Think intervals rounded to the nearest tick. The laser requests 20 ms on activation
/// and 30 ms thereafter. An unlit sniper requests 100 ms.
const TICK: f64 = modkit_core::movement::TICK as f64;
const IDLE_THINK: f64 = 7. * TICK;
const LASER_THINK: f64 = 2. * TICK;
const FIRST_LASER_THINK: f64 = TICK;
const HALF_TICK: f64 = TICK * 0.5;

/// Whom he fights, as he knows them at one of his thinks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enemy {
    pub entity: usize,
    pub player: bool,
    pub bullseye: bool,
    /// A vital player ally who sees the sniper receives a warning about the laser.
    pub warned: bool,
    pub dead: bool,
    /// COND_SEE_ENEMY, and COND_ENEMY_OCCLUDED.
    pub seen: bool,
    pub occluded: bool,
    /// VerifyShot.
    pub clear: bool,
    /// DesiredBodyTarget.
    pub body: Vec3,
    pub eye: Vec3,
    pub forward: Vec3,
    /// What LeadTarget reckons with, and GetSmoothedVelocity's length.
    pub velocity: Vec3,
    pub speed: f32,
    /// Between the origins, flat.
    pub distance: f32,
}

/// The world at one of his thinks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub now: f64,
    /// GetBulletOrigin.
    pub muzzle: Vec3,
    pub enemy: Option<Enemy>,
    /// COND_HEAR_DANGER, and whether he sees where it comes from (he screams at a grenade).
    pub danger: Option<bool>,
    pub player_dead: bool,
}

/// An info_snipertarget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec3,
    /// Time in seconds for the laser to reach the mark, from `speed`.
    pub seconds: f32,
    pub flags: u32,
    /// The next mark named by `target`.
    pub next: Option<usize>,
}

/// What he looks up in the world while he acts.
pub trait Range {
    /// The laser endpoint under MASK_SHOT.
    fn lands(&self, from: Vec3, direction: Vec3) -> Vec3;
    /// A point beside the enemy's last known place that he can see lit up (FindFrustratedShot).
    fn beside(&self, roll: &mut dyn FnMut() -> f32) -> Vec3;
    /// Something light near the enemy that he can hit (FindDecoyObject).
    fn decoy(&self, radius: f32, roll: &mut dyn FnMut() -> f32) -> Option<Vec3>;
    fn mark(&self, id: usize) -> Option<Mark>;
    /// The dead player, or something beside him (PickDeadPlayerTarget).
    fn remains(&self, first: bool, roll: &mut dyn FnMut() -> f32) -> Vec3;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    /// A bullet toward a point, and whether it was meant for the enemy.
    Fire {
        toward: Vec3,
        direct: bool,
    },
    /// SOUND_DANGER at the ear of the enemy he paints.
    Warn(usize),
}

/// The lit laser extends from the muzzle to this point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Laser {
    pub end: Vec3,
}

#[derive(Clone, Debug, Serialize)]
pub struct Sniper {
    pub flags: u32,
    pub enabled: bool,
    /// The `radius` key restricts the first shot to a nearby target.
    patience: Option<f32>,
    /// The `misses` key counts how often he aims over the target's head.
    misses: u32,
    pub decoy_radius: f32,
    paint_interval: f32,
    paint_variance: f32,
    loaded: bool,
    schedule: Option<Schedule>,
    step: usize,
    started: bool,
    #[serde(skip)]
    conditions: u32,
    enemy: Option<usize>,
    wait_until: f64,
    paint_time: f32,
    paint_start: Vec3,
    /// Where his laser last landed.
    pub cursor: Vec3,
    laser: Option<Laser>,
    warned: bool,
    snap: bool,
    pub sweep: Option<usize>,
    pub group: Vec<usize>,
    pub highest_priority: bool,
    decoy: Option<Vec3>,
    beside: Vec3,
    last_shot: f64,
    shot_at_player: f64,
    pub killed_player: bool,
    next_think: f64,
}

/// The ease of PaintTarget's sweep at `share` of its time (GetPositionParameter).
fn ease(share: f32) -> f32 {
    ((1. + (PI * share - PI / 2.).sin()) / 2.).clamp(0., 1.)
}
/// Hand movement fades at both ends of a sweep.
fn shake(share: f32) -> f32 {
    const THRESHOLD: f32 = 0.8;
    if share >= THRESHOLD {
        1. - (share - THRESHOLD) / (1. - THRESHOLD)
    } else {
        (share / (1. - THRESHOLD)).min(1.)
    }
}
/// The direction from `muzzle` a `share` of the turn from `start` to `goal` (GetPaintAim).
fn turned(muzzle: Vec3, start: Vec3, goal: Vec3, share: f32) -> Vec3 {
    let aim = |at: Vec3| {
        let (pitch, yaw) = angles_toward(at - muzzle);
        Quat::from_rotation_z(yaw.to_radians()) * Quat::from_rotation_y(pitch.to_radians())
    };
    aim(start).slerp(aim(goal), share) * Vec3::X
}

/// Only fire and a nearby lethal blast can hurt an enabled sniper.
pub fn shrugs_off(enabled: bool, amount: f32, kind: u32, distance: f32, health: f32) -> bool {
    use crate::player_damage::{DMG_BLAST, DMG_BURN};
    let burns = kind & DMG_BURN != 0;
    let blast = kind & DMG_BLAST != 0;
    !enabled || !(blast || burns) || (blast && amount < health) || distance > BLAST_REACH
}

/// SF_VIEWCONE tests how near the player's eyes are to the laser.
pub fn near_laser(eye: Vec3, cursor: Vec3, player_eye: Vec3) -> bool {
    let along = (cursor - eye).normalize_or_zero();
    let reach = (player_eye - eye).dot(along).clamp(0., 8192.);
    (eye + along * reach).distance(player_eye) <= VIEW_DISTANCE
}

impl Sniper {
    /// `muzzle` is GetBulletOrigin, `forward` where he looks.
    pub fn for_entity(e: &modkit_core::Entity, muzzle: Vec3, forward: Vec3) -> Option<Self> {
        if !matches!(e.class(), "npc_sniper" | "proto_sniper") {
            return None;
        }
        let flags = flags(e);
        let radius = number(e, "radius", 0.);
        Some(Self {
            flags,
            enabled: flags & SF_START_DISABLED == 0,
            patience: (radius != 0.).then_some(radius),
            misses: number(e, "misses", 0.) as u32,
            decoy_radius: DECOY_RADIUS,
            paint_interval: number(e, "PaintInterval", PAINT),
            paint_variance: number(e, "PaintIntervalVariance", PAINT_VARIANCE),
            loaded: true,
            schedule: None,
            step: 0,
            started: false,
            conditions: 0,
            enemy: None,
            wait_until: 0.,
            paint_time: 0.,
            paint_start: Vec3::ZERO,
            cursor: muzzle + forward * 1024.,
            laser: None,
            warned: false,
            snap: false,
            sweep: None,
            group: Vec::new(),
            highest_priority: false,
            decoy: None,
            beside: Vec3::ZERO,
            last_shot: 0.,
            shot_at_player: 0.,
            killed_player: false,
            next_think: 0.,
        })
    }

    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    pub fn laser(&self) -> Option<Laser> {
        self.laser
    }
    /// GetBulletSpeed.
    pub fn bullet_speed(&self) -> f32 {
        if self.has(SF_FAST) {
            bullet::SPEED * bullet::FAST_SHARE
        } else {
            bullet::SPEED
        }
    }
    pub fn due(&self, now: f64) -> bool {
        now + HALF_TICK >= self.next_think
    }

    /// EnableSniper and DisableSniper.
    pub fn enable(&mut self, on: bool) {
        let (now, before) = if on {
            (cond::ENABLED, cond::DISABLED)
        } else {
            (cond::DISABLED, cond::ENABLED)
        };
        self.conditions = self.conditions & !before | now;
        self.enabled = on;
    }
    /// Sweep one target and its chain. Highest priority can interrupt everything except a reload.
    pub fn sweep_target(&mut self, target: Option<usize>, highest: bool) {
        self.group.clear();
        self.sweep = target;
        if highest {
            self.highest_priority = true;
            if self.schedule != Some(Schedule::Reload) {
                self.schedule = None;
            }
        }
    }
    /// SweepGroupRandomly.
    pub fn sweep_group(&mut self, targets: Vec<usize>, roll: f32) {
        self.sweep = targets.get(pick(roll, targets.len())).copied();
        self.group = targets;
    }
    pub fn stop_sweeping(&mut self) {
        self.sweep = None;
        self.schedule = None;
    }
    /// SetPaintInterval and SetPaintIntervalVariance.
    pub fn set_paint(&mut self, interval: Option<f32>, variance: Option<f32>) {
        self.paint_interval = interval.unwrap_or(self.paint_interval);
        self.paint_variance = variance.unwrap_or(self.paint_variance);
    }

    /// Gather conditions before advancing the schedule.
    pub fn think(
        &mut self,
        f: &Facts,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Command>,
    ) {
        let was_lit = self.laser.is_some();
        self.gather(f, range, roll);
        self.maintain(f, range, roll, out);
        self.next_think = f.now
            + match (self.laser.is_some(), was_lit) {
                (false, _) => IDLE_THINK,
                (true, false) => FIRST_LASER_THINK,
                (true, true) => LASER_THINK,
            };
    }

    fn set(&mut self, condition: u32, on: bool) {
        if on {
            self.conditions |= condition;
        } else {
            self.conditions &= !condition;
        }
    }
    fn met(&self, conditions: u32) -> bool {
        self.conditions & conditions != 0
    }

    /// GatherConditions with RangeAttack1Conditions, and PrescheduleThink.
    fn gather(&mut self, f: &Facts, range: &impl Range, roll: &mut dyn FnMut() -> f32) {
        let enemy = f.enemy;
        self.set(
            cond::NEW_ENEMY,
            enemy.is_some_and(|e| self.enemy != Some(e.entity)),
        );
        self.enemy = enemy.map(|e| e.entity);
        self.set(cond::ENEMY_DEAD, enemy.is_some_and(|e| e.dead));
        self.set(cond::SEE_ENEMY, enemy.is_some_and(|e| e.seen && !e.dead));
        self.set(cond::OCCLUDED, enemy.is_some_and(|e| e.occluded && !e.dead));
        self.set(cond::HEAR_DANGER, f.danger.is_some());
        self.set(cond::CAN_SHOOT, false);
        if let Some(enemy) = enemy.filter(|e| !e.dead) {
            self.attack_conditions(&enemy, f.now, range, roll);
        }
        if self.sweep.is_none() {
            self.set(cond::SWEEP, false);
        } else if self.highest_priority || !self.met(cond::CAN_SHOOT | cond::NO_SHOT) {
            self.set(cond::SWEEP, true);
        }
        if f.danger.is_some() {
            self.set(cond::SUPPRESSED, true);
        }
    }

    fn attack_conditions(
        &mut self,
        enemy: &Enemy,
        now: f64,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
    ) {
        if enemy.seen && !enemy.occluded {
            self.set(cond::NO_SHOT, !enemy.clear);
            let near = self.patience.is_none_or(|radius| enemy.distance <= radius);
            self.set(cond::CAN_SHOOT, enemy.clear && near);
            return;
        }
        let frustrated = now - self.last_shot;
        if frustrated < TAKES_DECOY_AFTER || self.patience.is_some() {
            return;
        }
        if !self.has(SF_NO_SWEEP) && self.decoy.is_none() {
            self.decoy = range.decoy(self.decoy_radius, roll);
            if self.decoy.is_some() {
                self.set(cond::CAN_DECOY, true);
                return;
            }
        }
        self.set(cond::FRUSTRATED, frustrated >= SHOOTS_BESIDE_AFTER);
    }

    /// SelectSchedule.
    fn select(&mut self, f: &Facts, range: &impl Range, out: &mut Vec<Command>) -> Schedule {
        if !self.loaded {
            return Schedule::Reload;
        }
        if f.player_dead && self.killed_player {
            return Schedule::PlayerDead;
        }
        if self.met(cond::HEAR_DANGER) {
            if f.danger == Some(true) {
                out.push(Command::Sound(HEAR_DANGER));
            }
            return Schedule::Suppressed;
        }
        if !self.enabled {
            return Schedule::DisabledWait;
        }
        if self.met(cond::SWEEP) {
            let flags = self.sweep.and_then(|id| range.mark(id)).map(|m| m.flags);
            let on = flags.is_some_and(|flags| flags & mark::NO_INTERRUPT != 0);
            return if on || self.highest_priority {
                Schedule::SweepOn
            } else {
                Schedule::Sweep
            };
        }
        let Some(enemy) = f.enemy.filter(|_| !self.met(cond::ENEMY_DEAD)) else {
            self.enemy = None;
            return Schedule::Scan;
        };
        if self.met(cond::FRUSTRATED) {
            Schedule::Beside
        } else if self.met(cond::CAN_DECOY) {
            Schedule::Decoy
        } else if self.met(cond::NO_SHOT) {
            Schedule::NoClearShot
        } else if !self.met(cond::CAN_SHOOT) {
            Schedule::Camp
        } else if self.sweep.is_some() && self.snap && snaps(&enemy) {
            Schedule::SnapShot
        } else {
            Schedule::Attack
        }
    }

    /// A change of schedule turns off the laser and clears the old conditions.
    fn maintain(
        &mut self,
        f: &Facts,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Command>,
    ) {
        for _ in 0..10 {
            let running = self
                .schedule
                .filter(|s| !self.met(s.interrupts()) && self.step < s.steps().len());
            let schedule = running.unwrap_or_else(|| {
                self.laser = None;
                let next = self.select(f, range, out);
                self.conditions = 0;
                (self.step, self.started) = (0, false);
                next
            });
            self.schedule = Some(schedule);
            let step = schedule.steps()[self.step];
            let mut ended = false;
            if !std::mem::replace(&mut self.started, true) {
                ended = self.start(step, f, range, roll, out);
            }
            if !ended && !self.run(step, f, range, roll, out) {
                return;
            }
            self.step += 1;
            self.started = false;
        }
    }

    /// CAI_BaseNPC::SetWait rounds task durations up to tenths of a second.
    fn wait(&mut self, seconds: f32, now: f64) {
        let tenths = (seconds * 10.).ceil();
        self.wait_until = now + f64::from(tenths) / 10.;
    }

    /// Start at the last cursor or near the supplied position.
    fn light(&mut self, from: Option<(Vec3, f32)>, roll: &mut dyn FnMut() -> f32) {
        let mut spread = |by: f32| by * (roll() * 2. - 1.);
        self.paint_start = match from {
            None => self.cursor,
            Some((at, by)) => at + Vec3::new(spread(by), spread(by), spread(by)),
        };
        self.laser = Some(Laser {
            end: self.paint_start,
        });
    }

    /// Return true if the task completes immediately.
    fn start(
        &mut self,
        step: Step,
        f: &Facts,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Command>,
    ) -> bool {
        match step {
            Step::Wait(seconds) => self.wait(seconds, f.now),
            Step::PaintEnemy => {
                let Some(enemy) = f.enemy else {
                    return self.fail();
                };
                self.paint_enemy(&enemy, f.now, range, roll);
            }
            Step::PaintDecoy => {
                self.paint_time = 2.;
                self.wait(self.paint_time, f.now);
                self.light(self.decoy.map(|at| (at, 64.)), roll);
            }
            Step::PaintBeside | Step::PaintNoShot => {
                self.paint_time = if step == Step::PaintNoShot {
                    PAINT_NO_SHOT
                } else {
                    PAINT_BESIDE * (1. + roll())
                };
                self.wait(self.paint_time, f.now);
                self.beside = range.beside(roll);
                self.light(None, roll);
            }
            Step::Sweep => {
                let Some(mark) = self.sweep.and_then(|id| range.mark(id)) else {
                    self.sweep = None;
                    return self.fail();
                };
                self.wait(mark.seconds, f.now);
                if mark.flags & mark::SNAP_TO != 0 {
                    self.cursor = mark.at;
                }
                self.light(None, roll);
            }
            Step::Remains => {
                self.beside = range.remains(true, roll);
                self.wait(PAINT_DEAD_PLAYER, f.now);
                self.light(None, roll);
            }
            Step::Reload => {
                out.push(Command::Sound(RELOAD));
                self.loaded = true;
                return true;
            }
            Step::Watch
            | Step::FireEnemy
            | Step::FireCursor
            | Step::FireDecoy
            | Step::FireBeside => {}
        }
        false
    }

    /// End the schedule after a failed task.
    fn fail(&mut self) -> bool {
        self.step = usize::MAX - 1;
        true
    }

    /// TASK_SNIPER_PAINT_ENEMY's start.
    fn paint_enemy(
        &mut self,
        enemy: &Enemy,
        now: f64,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
    ) {
        self.warned = false;
        let resumes = |id: usize| range.mark(id).is_some_and(|m| m.flags & mark::RESUME != 0);
        if self.sweep.is_some_and(|id| !resumes(id)) {
            self.group.clear();
            self.sweep = None;
        }
        if self.has(SF_VIEWCONE) {
            self.wait(PAINT_IN_FOG, now);
            self.light(None, roll);
            return;
        }
        self.paint_time = if !enemy.player {
            let noise = self.paint_variance.max(0.) * roll();
            let share = if self.has(SF_FAST) { FAST_PAINT } else { 1. };
            (self.paint_interval + noise) * share
        } else if now - self.shot_at_player <= AGAIN_WITHIN {
            PAINT_AGAIN
        } else {
            self.paint_interval
        };
        self.wait(self.paint_time, now);
        // Start in front of the enemy's eyes.
        let front = (enemy.eye + enemy.forward * 300., 16.);
        self.light((!self.has(SF_NO_SWEEP)).then_some(front), roll);
    }

    /// Return true when the task finishes.
    fn run(
        &mut self,
        step: Step,
        f: &Facts,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Command>,
    ) -> bool {
        // IsWaitFinished compares the actual time. Only think scheduling rounds to ticks.
        let over = f.now >= self.wait_until;
        match step {
            Step::Watch => false,
            Step::Wait(_) => over,
            Step::Reload => true,
            Step::PaintEnemy => {
                let Some(enemy) = f.enemy else {
                    return self.fail();
                };
                let goal = self.lead(&enemy, f.muzzle);
                self.warn(&enemy, f.now, out);
                self.paint(goal, self.paint_time, f, range);
                over
            }
            Step::PaintDecoy => {
                self.paint(self.decoy.unwrap_or(self.cursor), self.paint_time, f, range);
                over
            }
            Step::PaintBeside | Step::PaintNoShot => {
                if over && step == Step::PaintNoShot {
                    self.set(cond::NO_SHOT, false);
                }
                self.paint(self.beside, self.paint_time, f, range);
                over
            }
            Step::Sweep => self.sweeps(over, f, range, roll, out),
            Step::Remains => {
                if over {
                    self.beside = range.remains(false, roll);
                    self.paint_start = self.cursor;
                    self.wait(PAINT_DEAD_PLAYER, f.now);
                } else {
                    self.paint(self.beside, PAINT_DEAD_PLAYER, f, range);
                }
                false
            }
            Step::FireEnemy => {
                let Some(enemy) = f.enemy else {
                    return self.fail();
                };
                let toward = self.lead(&enemy, f.muzzle);
                self.fire(toward, true, f.now, out);
                if enemy.player {
                    self.shot_at_player = f.now;
                }
                true
            }
            Step::FireCursor => {
                self.fire(self.cursor, true, f.now, out);
                true
            }
            Step::FireDecoy => {
                let Some(at) = self.decoy else {
                    return self.fail();
                };
                self.fire(at, false, f.now, out);
                true
            }
            Step::FireBeside => {
                self.fire(self.beside, false, f.now, out);
                true
            }
        }
    }

    /// Continue along the chain or group when the current sweep finishes.
    fn sweeps(
        &mut self,
        over: bool,
        f: &Facts,
        range: &impl Range,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Command>,
    ) -> bool {
        let lookup = |id| range.mark(id).map(|mark| (id, mark));
        let Some((id, mark)) = self.sweep.and_then(lookup) else {
            self.sweep = None;
            return self.fail();
        };
        if !over {
            self.snap |= mark.flags & mark::SNAP_SHOT != 0;
            self.paint(mark.at, mark.seconds, f, range);
            return false;
        }
        let shoots = mark.flags & mark::SHOOT_ME != 0;
        if shoots {
            self.fire(mark.at, false, f.now, out);
        }
        let next = if self.group.is_empty() {
            mark.next
        } else {
            let mut others = self.group.iter().copied().filter(|t| *t != id);
            let index = pick(roll(), others.clone().count());
            others.nth(index).or(Some(id))
        };
        let Some((next, to)) = next.and_then(lookup) else {
            self.sweep = None;
            self.laser = None;
            return true;
        };
        self.cursor = mark.at;
        self.paint_start = mark.at;
        self.sweep = Some(next);
        self.wait(to.seconds, f.now);
        shoots
    }

    /// Aim for the enemy's predicted position at impact. Each deliberate miss aims overhead.
    fn lead(&mut self, enemy: &Enemy, muzzle: Vec3) -> Vec3 {
        if self.misses > 0 && !enemy.bullseye {
            self.misses -= 1;
            return enemy.body + Vec3::Z * 16.;
        }
        let flight = enemy.body.distance(muzzle) / self.bullet_speed();
        enemy.body + enemy.velocity * flight
    }

    fn share(&self, seconds: f32, now: f64) -> f32 {
        let seconds = seconds.max(1e-6);
        ease(1. - ((self.wait_until - now) as f32 / seconds).max(0.))
    }

    fn warn(&mut self, enemy: &Enemy, now: f64, out: &mut Vec<Command>) {
        let early = self.share(self.paint_time, now) <= 0.25;
        if early || self.warned || enemy.player || !enemy.seen {
            return;
        }
        self.warned = true;
        if enemy.warned {
            out.push(Command::Warn(enemy.entity));
        }
    }

    /// Swing the laser toward `goal` with a little hand movement.
    fn paint(&mut self, goal: Vec3, seconds: f32, f: &Facts, range: &impl Range) {
        let share = self.share(seconds, f.now);
        let now = f.now as f32;
        let wobble = Vec3::new(
            (3. * PI * now).sin(),
            (2. * PI * now + 0.5 * PI).sin(),
            (1.5 * PI * now + PI).sin(),
        );
        let aim = turned(f.muzzle, self.paint_start, goal, share) + wobble * 0.0006 * shake(share);
        self.cursor = range.lands(f.muzzle, aim.normalize_or(Vec3::X));
        self.laser = Some(Laser { end: self.cursor });
    }

    /// A shot ends patience and requires a reload.
    fn fire(&mut self, toward: Vec3, direct: bool, now: f64, out: &mut Vec<Command>) {
        out.push(Command::Sound(FIRE));
        out.push(Command::Fire { toward, direct });
        self.loaded = false;
        self.patience = None;
        self.last_shot = now;
        self.snap = false;
        self.highest_priority = false;
        self.cursor = toward;
        self.decoy = None;
    }
}

/// Snap shots apply to NPCs and to a running player.
fn snaps(enemy: &Enemy) -> bool {
    !enemy.player || enemy.speed >= SNAP_SHOT_SPEED
}
/// RandomInt(0, count - 1).
fn pick(roll: f32, count: usize) -> usize {
    ((roll * count as f32) as usize).min(count.saturating_sub(1))
}

#[cfg(test)]
mod tests;
