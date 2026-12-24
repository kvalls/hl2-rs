//! CAI_Navigator::SimplifyPath for ground routes (Source SDK `game/server/ai_navigator.cpp`:
//! SimplifyPathForward, SimplifyPathForwardScan, SimplifyPathQuick,
//! SimplifyPathInsertSimplification). A walker heads straight for the farthest point of its path
//! it can walk to: it looks a short way out at every think and far out every half second. Not
//! modeled: SimplifyPathBacktrack.
use super::{blended::MOVE_INTERVAL, links, steer, Actor, Goal};
use crate::npc_probe::{self, Hull, NpcCollisionWorld, Query};
use glam::Vec3;

/// ROUTE_SIMPLIFY_TIME_DELAY (in the PVS, AIStrongOpt off).
const FULL_DELAY: f32 = 0.5;
/// MIN_ANGLE_COS_SIMPLIFY: 40 degrees left or right of the current heading.
const MIN_ANGLE_COS: f32 = 0.766;
/// Only points this near are looked at.
const RADIUS: f32 = 12. * 12.;
const MAX_SAMPLES: usize = 4;

/// SimplifyForwardScanParams.
struct Scan {
    /// How far to go out along the path, in steps of `increment`.
    distance: f32,
    increment: f32,
    /// How many points to try, from the farthest.
    samples: usize,
}
const FULL: Scan = Scan {
    distance: 32. * 12.,
    increment: 3. * 12.,
    samples: MAX_SAMPLES,
};
const QUICK: Scan = Scan {
    distance: RADIUS - 0.1,
    increment: 0.5 * 12.,
    samples: 1,
};

/// When a goal's path is looked at again, as seconds left.
#[derive(Default)]
pub(super) struct Timer {
    think_in: f32,
    /// m_flNextSimplifyTime.
    full_in: f32,
    /// The path had its first look (bFirstForPath), which may turn the walker anywhere.
    begun: bool,
}

/// CAI_Navigator::SimplifyPath at each of the walker's thinks, for every ground goal: AI goals,
/// scripted and scene moves alike (the SDK's navigator simplifies any reducible path; native
/// d1_trainstation_01's passengers cut the corners out of the car).
pub(super) fn tick<W: NpcCollisionWorld>(
    world: &W,
    actor: &Actor,
    goal: &mut Goal,
    query: Query<'_>,
    dt: f32,
) {
    let timer = &mut goal.simplify;
    timer.think_in -= dt;
    timer.full_in -= dt;
    if timer.think_in > 0. {
        return;
    }
    timer.think_in = MOVE_INTERVAL;
    let forced = !std::mem::replace(&mut timer.begun, true);
    // Neither the goal nor a jump's or climb's waypoint is reducible.
    let end = links::ground_end(&goal.route, goal.next);
    if goal.next + 1 >= end {
        return;
    }
    let full = goal.simplify.full_in <= 0.;
    if full {
        goal.simplify.full_in = FULL_DELAY;
    }
    let look = Look {
        world,
        actor,
        query: steer::simplify_query(goal, query),
        forced,
        end,
    };
    if !(full && look.forward(goal)) {
        look.scan(goal, &QUICK);
    }
}

/// One look along a walker's path.
struct Look<'a, W> {
    world: &'a W,
    actor: &'a Actor,
    query: Query<'a>,
    forced: bool,
    /// Where the waypoints it may leave out end.
    end: usize,
}

fn flat(v: Vec3) -> Vec3 {
    v * Vec3::new(1., 1., 0.)
}

impl<W: NpcCollisionWorld> Look<'_, W> {
    /// ShouldAttemptSimplifyTo: within 40 degrees of the current heading, or anywhere for a
    /// path's first look.
    fn attempts(&self, goal: &Goal, point: Vec3) -> bool {
        let toward = |p: Vec3| flat(p - goal.feet).normalize_or_zero();
        self.forced || toward(point).dot(toward(goal.route.feet[goal.next])) > MIN_ANGLE_COS
    }

    /// ShouldSimplifyTo: the eyes see the point (AIMLF_QUICK_REJECT) and the feet can walk there.
    fn reaches(&self, goal: &Goal, point: Vec3) -> bool {
        let line = Hull {
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let seen = self.actor.view_offset.is_none_or(|view| {
            let eyes = goal.feet + view;
            let sight = self.world.npc_trace_hull(eyes, point, line, self.query);
            sight.trace.fraction > 0.99
        });
        let ground = self.actor.ground;
        seen && npc_probe::walks_to(self.world, goal.feet, point, ground, self.query)
    }

    /// SimplifyPathForward: the full scan, else the waypoint after the next one when it is nearer
    /// than the scan goes.
    fn forward(&self, goal: &mut Goal) -> bool {
        if self.scan(goal, &FULL) {
            return true;
        }
        let after = goal.next + 1;
        let point = goal.route.feet[after];
        let near = flat(point - goal.feet).length() < FULL.distance;
        let taken = near && self.attempts(goal, point) && self.reaches(goal, point);
        if taken {
            head_for(goal, after, point);
        }
        taken
    }

    /// SimplifyPathForwardScan: goes out along the path and tries the farthest points first.
    /// The goal itself is not reducible.
    fn scan(&self, goal: &mut Goal, scan: &Scan) -> bool {
        let points = &goal.route.feet[..self.end];
        let mut at = points[goal.next];
        let mut segment = goal.next;
        let mut left = scan.distance - flat(at - goal.feet).length();
        // The last points found that are worth a try, with the waypoint each one follows.
        let mut found = [(Vec3::ZERO, 0); MAX_SAMPLES];
        let mut count = 0;
        while left > 0. && segment + 1 < points.len() {
            let to_next = flat(points[segment + 1] - at).length();
            if to_next < scan.increment * 1.1 {
                segment += 1;
                at = points[segment];
                left -= to_next;
            } else {
                let leg = points[segment + 1] - points[segment];
                at += leg.normalize_or_zero() * scan.increment;
                left -= scan.increment;
            }
            if flat(at - goal.feet).length() <= RADIUS + 0.1 && self.attempts(goal, at) {
                found[count % MAX_SAMPLES] = (at, segment);
                count += 1;
            }
        }
        for back in 1..=count.min(scan.samples) {
            let (point, segment) = found[(count - back) % MAX_SAMPLES];
            if self.reaches(goal, point) {
                head_for(goal, segment, point);
                return true;
            }
        }
        false
    }
}

/// SimplifyPathInsertSimplification: `point` replaces the waypoints up to `segment`.
fn head_for(goal: &mut Goal, segment: usize, point: Vec3) {
    goal.route.feet[segment] = point;
    if let Some(door) = goal.route.doors.get_mut(segment) {
        *door = None;
    }
    goal.next = segment;
}

#[cfg(test)]
mod tests;
