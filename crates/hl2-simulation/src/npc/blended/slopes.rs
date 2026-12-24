//! The speed an NPC keeps on slopes and stairs (Source SDK `game/server/ai_blended_movement.cpp`
//! BuildVelocityScript under `npc_height_adjust`, `ai_localnavigator.cpp` MoveCalcDirect,
//! `ai_planesolver.cpp` CalcProbeDist; retail server.dll carries the ConVar). Every move interval
//! the motor plans with the lower of two shares of the ideal speed: of the ground just walked,
//! over three intervals and smoothed, and of the ground up to a second's walk ahead, looked at
//! every 0.25 s. Natively d1_trainstation_01's passengers come down the platform's stairs at
//! 67.2 of their 84 u/s and get back 75.6, 79.8 and 81.9 below it. Ours takes the walked ground
//! at an interval's start, 0.1 s later than the SDK's think, both into a slope and out of it, and
//! does not look again before the 0.25 s when something stood in the way.
use super::super::{links, Actor, Goal};
use super::MOVE_INTERVAL;
use crate::npc_probe::{self, NpcCollisionWorld, Query};
use glam::Vec3;

/// TIME_DELAY_FULL_DIRECT_PROBE (AIStrongOpt off).
const LOOK_DELAY: f32 = 0.25;
/// MAX_PROBE_DIST (AIStrongOpt off).
const MAX_LOOK: f32 = 120.;

/// The ground a goal's walk has come over and sees ahead.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slope {
    /// Seconds to the next move interval and until the ground ahead may be looked at again.
    interval_in: f32,
    look_in: f32,
    /// Where the last three intervals began, the oldest first.
    trail: Option<[Vec3; 3]>,
    /// The waypoint of the last look.
    towards: Vec3,
    walked: f32,
    ahead: f32,
}
impl Default for Slope {
    fn default() -> Self {
        Self {
            interval_in: 0.,
            look_in: 0.,
            trail: None,
            towards: Vec3::INFINITY,
            walked: 1.,
            ahead: 1.,
        }
    }
}
impl Slope {
    /// The share of the ideal speed to plan with.
    pub(super) fn share(&self) -> f32 {
        self.walked.min(self.ahead)
    }
    /// A move interval begins at `feet`: slowing down counts at once, speeding up by halves.
    fn note(&mut self, feet: Vec3) {
        let trail = self.trail.get_or_insert([feet; 3]);
        let now = share_between(trail[0], feet);
        *trail = [trail[1], trail[2], feet];
        let taken = if now < self.walked { 0.8 } else { 0.5 };
        self.walked += (now - self.walked) * taken;
    }
}

/// The share for the ground from `a` to `b`: all of the speed up to a slope of a tenth, less the
/// steeper it is, at least half uphill and four fifths downhill.
fn share_between(a: Vec3, b: Vec3) -> f32 {
    let length = (b - a).truncate().length();
    let slope = if length > 0. {
        (b.z - a.z) / length
    } else {
        0.
    };
    (1.1 - slope.abs()).clamp(if slope > 0. { 0.5 } else { 0.8 }, 1.)
}

/// Counts the walk's intervals and, at each, takes the ground's shares. `speed` is the ideal one.
pub(super) fn tick<W: NpcCollisionWorld>(
    world: &W,
    actor: &Actor,
    goal: &mut Goal,
    query: Query<'_>,
    (speed, dt): (f32, f32),
) {
    let slope = &mut goal.motor.slope;
    slope.interval_in -= dt;
    slope.look_in -= dt;
    let Some(&target) = goal.route.feet.get(goal.next) else {
        return;
    };
    if slope.interval_in > 0. {
        return;
    }
    slope.interval_in = (slope.interval_in + MOVE_INTERVAL).max(0.);
    slope.note(goal.feet);
    if slope.look_in > 0. && target.distance(slope.towards) < 0.1 {
        return;
    }
    let hull = actor.ground.hull;
    let way = (target - goal.feet) * Vec3::new(1., 1., 0.);
    let mut distance = speed.max(hull.maxs.x - hull.mins.x).min(MAX_LOOK);
    // Past a waypoint it looks straight on; the goal (or a jump, a ladder) ends the look.
    if goal.next + 1 >= links::ground_end(&goal.route, goal.next) {
        distance = distance.min(way.length());
    }
    // Within the last interval's reach there is nothing further ahead.
    if distance <= speed * MOVE_INTERVAL {
        return;
    }
    (slope.look_in, slope.towards) = (LOOK_DELAY, target);
    let end = goal.feet + way.normalize_or_zero() * distance;
    let seen = npc_probe::ground_ahead(world, goal.feet, end, actor.ground, query);
    slope.ahead = share_between(goal.feet, seen);
}
