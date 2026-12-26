//! apc_missile (SDK weapon_rpg.cpp CAPCMissile) and info_apc_missile_hint: the APC's rocket rises,
//! levels out and homes on whom the APC's laser dot rests on, or on the target of a hint whose box
//! that one is about to cross. The airboat's gun shoots it down.

use crate::player_damage::DMG_AIRBOAT;
use crate::weapon_rpg::RPG_HOMING_SPEED;
use glam::{Vec3, Vec3Swizzles};
use serde::Serialize;
use std::sync::Arc;

/// sk_apc_missile_damage, which skill.cfg does not set, and DoExplosion's radius.
pub const DAMAGE: f32 = 15.;
pub const RADIUS: f32 = 100.;
/// CMissile::Spawn's health; it spins away once 25 of it are gone (CAPCMissile::AugerHealth).
const HEALTH: f32 = 100.;
const SPINS_BELOW: f32 = 75.;
/// IgniteDelay: nothing stops it until then.
const IGNITES_AFTER: f64 = 0.3;
/// ShotDown's m_flAugerTime.
const SHOT_DOWN_SPINS: f64 = 1.5;
/// AugerThink: every 0.05 s it turns by up to 20 degrees to a side and by 1 up to 8 down.
const SPIN_EVERY: f64 = 0.05;
const SPIN_SPEED: f32 = 1000.;
/// APC_LAUNCH_HOMING_SPEED, APC_HOMING_SPEED: the share of the way to its goal it turns a tick.
const LAUNCH_HOMING: f32 = 0.1;
const HOMING: f32 = 0.025;
/// What is left of it close to the target: it can be dodged there.
const CLOSE_HOMING: f32 = 0.01;
/// The share right after it reached the target's height, and how long it takes to lose it.
const LEVELING: f32 = 0.2;
const CORRECTION_TIME: f64 = 0.2;
/// HOMING_SPEED_ACCEL, toward a bullseye.
const HOMING_GAIN: f32 = 0.01;
/// DOWNWARD_BLEND_TIME_START, and from when on it flies past those it is close to.
const LEVELS_AFTER: f64 = 0.2;
const LOOSENS_AFTER: f64 = 0.6;
/// MIN_ and MAX_HOMING_DISTANCE, and the NEAR ones until it has reached the target's height.
const LOOSE: (f32, f32) = (1250., 2250.);
const LOOSE_RISING: (f32, f32) = (1000., 1750.);
/// MIN_ and MAX_HEIGHT_DIFFERENCE: above this it first heads for a point 2000 units ahead.
const HIGH: (f32, f32) = (250., 550.);
const AHEAD: f32 = 2000.;
/// HINT_PREDICTION_TIME, and the cosine a hint's target may lie beside the enemy.
const HINT_TIME: f32 = 3.;
const HINT_CONE: f32 = 0.866;

/// What becomes of a rocket.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Plan {
    /// IgniteDelay.
    Homes,
    /// AugerDelay: it flies on for a while, then spins for as long as `lasts`.
    Spins { after: f32, lasts: f32 },
    /// ExplodeDelay.
    Explodes { after: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub velocity: Vec3,
    pub plan: Plan,
    /// AimAtSpecificTarget.
    pub target: Option<usize>,
    pub hints: Arc<[Hint]>,
}

/// An info_apc_missile_hint: rockets at somebody who is about to enter its box fly to its target.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Hint {
    pub mins: Vec3,
    pub maxs: Vec3,
    pub target: usize,
}

/// Whom a rocket flies to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Mark {
    /// BodyTarget: a player's eyes.
    pub body: Vec3,
    /// WorldSpaceCenter.
    pub center: Vec3,
    pub velocity: Vec3,
    pub bullseye: bool,
}

/// An APC's laser dot (`MovingParts::apc_lasers`): it rests on the driver's enemy.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Laser {
    pub mark: Mark,
    /// The APC's WorldSpaceCenter.
    pub shooter: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
enum Flight {
    Rises,
    Homes,
    /// Without a laser dot it keeps its way.
    Straight,
    SpinsAt(f64, f64),
    Spins {
        until: f64,
        next: f64,
    },
    ExplodesAt(f64),
}

/// How it steers this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Steering {
    Keep,
    /// Its new velocity.
    Turn(Vec3),
    Explode,
}

#[derive(Clone, Debug, Serialize)]
pub struct Guidance {
    flight: Flight,
    /// m_flIgnitionTime: the end of its harmless rise.
    pub ignites: f64,
    /// m_flReachedTargetTime: since when it is no longer high above its target.
    level_since: Option<f64>,
    /// m_flLastHomingSpeed.
    homing: f32,
    pub target: Option<usize>,
    #[serde(skip)]
    hints: Arc<[Hint]>,
    health: f32,
}

/// SimpleSpline between two values.
fn ease(part: f32, from: f32, to: f32) -> f32 {
    let part = part.clamp(0., 1.);
    from + (to - from) * part * part * (3. - 2. * part)
}

/// ComputeLeadingPosition: where the target gets, on level ground, until a rocket is there.
pub fn lead(from: Vec3, speed: f32, mark: &Mark) -> Vec3 {
    let pace = mark.velocity.with_z(0.);
    let away = from - mark.body;
    let a = pace.length_squared() - speed * speed;
    let b = -2. * away.dot(pace);
    let c = away.length_squared();
    let root = b * b - 4. * a * c;
    if a.abs() < 1e-3 || root < 0. {
        return mark.body;
    }
    let time = |root: f32| (-b + root) / (2. * a);
    let soonest = time(root.sqrt()).max(time(-root.sqrt()));
    mark.body + pace * soonest.max(0.)
}

impl Hint {
    /// Where the way of an enemy enters and leaves the box within the next 3 s, as shares of
    /// that time; -1 when it starts inside.
    fn crossed(&self, at: Vec3, velocity: Vec3) -> Option<(f32, f32)> {
        let way = velocity * HINT_TIME;
        let (mut enter, mut leave, mut inside) = (-1_f32, 1_f32, true);
        for axis in 0..3 {
            for (from, step) in [
                (at[axis] - self.maxs[axis], way[axis]),
                (self.mins[axis] - at[axis], -way[axis]),
            ] {
                let to = from + step;
                if from > 0. && to > 0. {
                    return None;
                }
                inside &= from <= 0.;
                if from > 0. && to <= 0. {
                    enter = enter.max(from / (from - to));
                } else if from <= 0. && to > 0. {
                    leave = leave.min(from / (from - to));
                }
            }
        }
        (inside || (enter < leave && enter >= 0.)).then_some((enter, leave))
    }

    /// CInfoAPCMissileHint::FindAimTarget for this hint: its target lies about where the enemy
    /// does, and the rocket gets there while the enemy is in the box.
    fn fits(&self, rocket: (Vec3, f32), target: Vec3, enemy: &Mark) -> bool {
        let (at, speed) = rocket;
        let (to_target, to_enemy) = (target - at, enemy.body - at);
        let beside = to_target
            .normalize_or_zero()
            .dot(to_enemy.normalize_or_zero());
        let Some((enter, leave)) = (beside >= HINT_CONE)
            .then(|| self.crossed(enemy.body, enemy.velocity))
            .flatten()
        else {
            return false;
        };
        let time = to_target.length() / speed.max(1e-3) / HINT_TIME;
        (enter * enter..=leave * leave).contains(&time)
    }
}

impl Guidance {
    pub fn new(launch: &Launch, now: f64) -> Self {
        let (flight, ignites) = match launch.plan {
            Plan::Homes => (Flight::Rises, now + IGNITES_AFTER),
            Plan::Spins { after, lasts } => {
                let at = now + f64::from(after);
                (Flight::SpinsAt(at, at + f64::from(lasts)), now)
            }
            Plan::Explodes { after } => (Flight::ExplodesAt(now + f64::from(after)), now),
        };
        Self {
            flight,
            ignites,
            level_since: None,
            homing: HOMING,
            target: launch.target,
            hints: launch.hints.clone(),
            health: HEALTH,
        }
    }

    /// OnTakeDamage_Alive: only the airboat's gun touches it, and a gunship's missile defense,
    /// which ours do not have yet. True when this hit sends it spinning (ShotDown).
    pub fn hurt(&mut self, amount: f32, kind: u32, now: f64) -> bool {
        if kind & DMG_AIRBOAT == 0 {
            return false;
        }
        let spun = self.health <= SPINS_BELOW;
        self.health -= amount;
        let down = !spun && self.health <= SPINS_BELOW;
        if down {
            self.flight = Flight::Spins {
                until: now + SHOT_DOWN_SPINS,
                next: now,
            };
        }
        down
    }

    /// Whether it flies out of control (its trail thins: RocketTrail m_bDamaged).
    pub fn spins(&self) -> bool {
        matches!(self.flight, Flight::Spins { .. })
    }

    /// Its think. `center_of` tells where a hint's or FireMissileAt's target is.
    pub fn steer(
        &mut self,
        (at, velocity): (Vec3, Vec3),
        laser: Option<&Laser>,
        center_of: &dyn Fn(usize) -> Option<Mark>,
        now: f64,
        dt: f32,
        roll: &mut dyn FnMut() -> f32,
    ) -> Steering {
        match self.flight {
            Flight::Rises if now + 1e-6 < self.ignites => Steering::Keep,
            Flight::Rises | Flight::Homes => {
                self.flight = Flight::Homes;
                let Some(laser) = laser else {
                    self.flight = Flight::Straight;
                    return Steering::Turn(velocity.normalize_or(Vec3::Z) * super::ROCKET_SPEED);
                };
                self.follow((at, velocity), laser, center_of, now, dt)
            }
            Flight::Straight => Steering::Keep,
            Flight::SpinsAt(start, until) => {
                if now + 1e-6 >= start {
                    self.flight = Flight::Spins { until, next: now };
                }
                Steering::Keep
            }
            Flight::Spins { until, .. } if until < now => Steering::Explode,
            Flight::Spins { until, next } => {
                if now + 1e-6 < next {
                    return Steering::Keep;
                }
                self.flight = Flight::Spins {
                    until,
                    next: now + SPIN_EVERY,
                };
                Steering::Turn(spin(velocity, roll) * SPIN_SPEED)
            }
            Flight::ExplodesAt(end) if now + 1e-6 >= end => Steering::Explode,
            Flight::ExplodesAt(_) => Steering::Keep,
        }
    }

    /// CMissile::SeekThink: it turns a share of the way to its goal.
    fn follow(
        &mut self,
        (at, velocity): (Vec3, Vec3),
        laser: &Laser,
        center_of: &dyn Fn(usize) -> Option<Mark>,
        now: f64,
        dt: f32,
    ) -> Steering {
        let speed = velocity.length();
        if self.target.is_none() {
            let fits = |hint: &&Hint| {
                center_of(hint.target)
                    .is_some_and(|mark| hint.fits((at, speed), mark.center, &laser.mark))
            };
            self.target = self.hints.iter().rev().find(fits).map(|hint| hint.target);
        }
        let mark = self.target.and_then(center_of).unwrap_or(laser.mark);
        let (goal, share) = self.goal((at, speed), &mark, laser.shooter, now, dt);
        let toward = (goal - at).normalize_or_zero();
        let along = velocity.normalize_or_zero();
        let next = (toward * share + along * (1. - share)).try_normalize();
        Steering::Turn(next.unwrap_or(toward) * speed)
    }

    /// CAPCMissile::ComputeActualDotPosition: where it heads, and the share it turns.
    fn goal(
        &mut self,
        (at, speed): (Vec3, f32),
        mark: &Mark,
        shooter: Vec3,
        now: f64,
        dt: f32,
    ) -> (Vec3, f32) {
        if mark.bullseye {
            let step = HOMING_GAIN * dt;
            self.homing += (RPG_HOMING_SPEED - self.homing).clamp(-step, step);
            return (mark.center, self.homing);
        }
        let mut goal = lead(at, speed, mark);
        let mut share = LAUNCH_HOMING;
        let mut loose = LOOSE;
        let flown = now - self.ignites;
        if flown > LEVELS_AFTER {
            if let Some(since) = self.level_since {
                let part = ((now - since) / CORRECTION_TIME) as f32;
                share = ease(part, LEVELING, HOMING);
                loose.0 = ease(part, LOOSE_RISING.0, LOOSE.0);
                loose.1 = ease(part, LOOSE_RISING.1, LOOSE.1);
            } else {
                loose = LOOSE_RISING;
                goal = self.descend(at, goal, now);
            }
            if flown > LOOSENS_AFTER {
                let (near, far) = loose;
                let part = (far - at.distance(mark.center)) / (far - near);
                share = ease(part, share, CLOSE_HOMING);
            }
        }
        // It flew past the target, seen from the APC.
        if (shooter - mark.body).xy().dot((at - mark.body).xy()) < 0. {
            share = 0.;
        }
        self.homing = share;
        (goal, share)
    }

    /// High above a far target it first heads for the target's height 2000 units ahead.
    fn descend(&mut self, at: Vec3, goal: Vec3, now: f64) -> Vec3 {
        let over = at - goal;
        if over.z <= HIGH.0 {
            self.level_since = Some(now);
            return goal;
        }
        let flat = over.with_z(0.);
        if flat.length() <= AHEAD {
            return goal;
        }
        let ahead = (at - flat.normalize() * AHEAD).with_z(goal.z);
        goal.lerp(ahead, ease((over.z - HIGH.0) / (HIGH.1 - HIGH.0), 0., 1.))
    }
}

/// AugerThink: one lurch of a rocket out of control.
fn spin(velocity: Vec3, roll: &mut dyn FnMut() -> f32) -> Vec3 {
    let (pitch, yaw) = crate::view_control::angles_toward(velocity);
    let yaw = (yaw + roll() * 40. - 20.).to_radians();
    let pitch = (pitch + roll() * 9. - 1.).to_radians();
    Vec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        -pitch.sin(),
    )
}
