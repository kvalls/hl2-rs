//! Stepping around what stands in a walker's way (Source SDK `game/server/ai_localnavigator.cpp`
//! MoveCalcDirect and MoveCalcSteer, `ai_planesolver.cpp`; retail server.dll keeps their
//! `ai_no_steer` and `ai_debug_directnavprobe`). At its thinks a walker looks as far ahead as it
//! goes in a second. When something stands there, everyone near counts as a circle, looks to the
//! front and the sides tell where the world is in the way, and `vote` picks the direction until
//! the next think. Whom that does not get past, `steer` handles at the contact.
//!
//! Not modeled: the look every think over just this interval's way (the steps make it), and the
//! navigator's own obstacles (CAI_LocalNavigator::AddObstacle).
use super::{blended::MOVE_INTERVAL, links, Actor, Controller, Goal};
use crate::npc_probe::{self, Hull, NpcCollisionWorld, Query, CONTENTS_MONSTER, PLAYER};
use glam::{Vec2, Vec3};
use std::collections::BTreeSet;
use vote::Arc;

mod vote;

/// TIME_DELAY_FULL_DIRECT_PROBE: seconds between two looks while the way is free.
const LOOK_DELAY: f32 = 0.25;
/// MAX_PROBE_DIST: the farthest look.
const FARTHEST: f32 = 10. * 12.;
/// NUM_PROBES and DEGREES_POSITIVE_ARC: looks to each side of the one ahead, and the degrees all
/// of them share; more when the obstruction is closer than a unit.
const SIDE_LOOKS: usize = 2;
const SPREAD: f32 = 270.;
const SPREAD_CLOSE: f32 = 340.;
const CLOSE: f32 = 1.;
/// DetectUnsolvable: a walker that gets no nearer to its waypoint for so long looks for no way
/// around until it has another waypoint.
const PATIENCE: f32 = 0.75;
/// How much speaks against a direction (g_AI_MoveSuggWeights): at most, for what stands there;
/// for a direction nobody looked at; for turning back.
const IN_THE_WAY: f32 = -0.25;
const UNKNOWN: f32 = -1.;
const BACK: f32 = -0.6;
/// The arc that someone takes away whose circle the walker stands in.
const INSIDE: f32 = 210.;
/// AI_EPS_CASTS.
const EPSILON: f32 = 0.1;
/// A waypoint nearer than this counts as reached where something stands just before it.
const NEAR_WAYPOINT: f32 = 4. * 12.;
/// The cosine of a turn too small for a waypoint that is near (COS_HALF_30).
const SMALL_TURN: f32 = 0.966;

/// Someone on a walk, for the others.
#[derive(Clone, Copy, Debug)]
pub(super) struct Walker {
    pub entity: usize,
    pub velocity: Vec2,
}

impl Controller {
    /// Who walks in this tick, and how fast.
    pub(super) fn note_walking(&mut self) {
        self.walking.clear();
        let walking = self.goals.iter().filter(|(_, g)| g.state.is_moving());
        self.walking.extend(walking.map(|(key, goal)| Walker {
            entity: key.actor,
            velocity: goal.motor.velocity(),
        }));
    }
    /// Whether the actor walked somewhere in the last tick (CAI_BaseNPC::IsMoving).
    pub fn is_walking(&self, entity: usize) -> bool {
        self.walking.iter().any(|walker| walker.entity == entity)
    }
}

/// Everyone and everything a walker makes a difference for.
pub(super) struct Crowd<'a> {
    /// Whom its walk passes: itself, and whom it was told to overlook.
    pub apart: &'a [usize],
    pub walking: &'a [Walker],
    /// The doors, and what hangs on them.
    pub doors: (&'a BTreeSet<usize>, &'a BTreeSet<usize>),
}

impl Crowd<'_> {
    pub fn velocity(&self, entity: usize) -> Option<Vec2> {
        let walker = self.walking.iter().find(|w| w.entity == entity)?;
        Some(walker.velocity)
    }
    fn is_door(&self, entity: usize) -> bool {
        self.doors.0.contains(&entity) || self.doors.1.contains(&entity)
    }
}

/// What a walk keeps of this from one think to the next.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sidestep {
    /// Seconds until the next think, and until the next look while the way is free.
    think_in: f32,
    look_in: f32,
    /// The waypoint and the direction of the last look, when it met nothing.
    free: Option<(Vec2, Vec2)>,
    /// Where the last look met something.
    met: Option<Vec2>,
    /// The way around it; shorter than 1 while the walker turns.
    way: Option<Vec2>,
    /// The waypoint of the last way around, and its yaw if there was one.
    waypoint: Option<Vec2>,
    yaw: Option<f32>,
    /// The nearest the walker came to that waypoint, seconds since then, and whether it gave up.
    nearest: f32,
    since: f32,
    given_up: bool,
}

impl Sidestep {
    /// Where a step goes that would go `ahead`, and the share of its length.
    pub fn step(&self, ahead: Vec3) -> (Vec3, f32) {
        let share = self.way.map_or(1., Vec2::length);
        (self.direction()).map_or((ahead, 1.), |to| (to.extend(0.), share))
    }

    /// The direction of the way around.
    pub fn direction(&self) -> Option<Vec2> {
        self.way.and_then(Vec2::try_normalize)
    }
    pub fn is_aside(&self) -> bool {
        self.way.is_some()
    }
    /// How far it is to what stands in the way.
    pub fn distance(&self, feet: Vec3) -> Option<f32> {
        self.met.map(|at| at.distance(feet.truncate()))
    }
    /// DetectUnsolvable.
    fn gives_up(&mut self, leg: &Leg) -> bool {
        if self.waypoint != Some(leg.waypoint) {
            (self.waypoint, self.yaw) = (Some(leg.waypoint), None);
            (self.nearest, self.since) = (leg.distance, 0.);
            self.given_up = false;
        } else if leg.distance < self.nearest && !self.given_up {
            (self.nearest, self.since) = (leg.distance, 0.);
        } else if self.since > PATIENCE {
            self.given_up = true;
        }
        self.given_up
    }
}

/// What a think says about the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Way {
    /// Nothing is there, or nothing that keeps it from going on.
    Free,
    /// Around it (`Sidestep::step`).
    Around,
    Closed,
}

/// The way to the walk's next waypoint.
struct Leg {
    feet: Vec3,
    waypoint: Vec2,
    direction: Vec2,
    distance: f32,
    /// The walk ends there.
    goal: bool,
    /// The last one on the ground: the goal, or where a jump or a climb begins.
    last: bool,
    speed: f32,
    /// How far it looks: not past its goal, nor past where it jumps or climbs.
    reach: f32,
}

impl Leg {
    /// OnObstructionPreSteer (AdvancePath): a walker who can go `toward` far is as good as at a
    /// waypoint that is near when that is within half its width of it.
    fn is_reached(&self, toward: f32, half_width: f32) -> bool {
        !self.last && self.distance < NEAR_WAYPOINT && self.distance - toward < half_width
    }

    /// MoveCalcSteer: a small turn waits until the walker is past a waypoint that is near, when
    /// what stands there, `toward` away, is still far.
    fn turns_later(&self, toward: f32, way: Vec2) -> bool {
        let far = self.speed.min(FARTHEST);
        way.dot(self.direction) > SMALL_TURN && self.distance < far / 3. && toward > far * 2. / 3.
    }

    fn of(actor: &Actor, goal: &Goal) -> Option<Self> {
        let waypoint = goal.route.feet.get(goal.next)?.truncate();
        let to = waypoint - goal.feet.truncate();
        let speed = goal.motor.ideal;
        let direction = to.try_normalize().filter(|_| speed > 0.)?;
        let distance = to.length();
        let hull = actor.ground.hull;
        let far = speed.min(FARTHEST).max(hull.maxs.x - hull.mins.x);
        let last = goal.next + 1 >= links::ground_end(&goal.route, goal.next);
        Some(Self {
            feet: goal.feet,
            waypoint,
            direction,
            distance,
            goal: goal.next + 1 >= goal.route.feet.len(),
            last,
            speed,
            reach: if last { far.min(distance) } else { far },
        })
    }
}

/// Lets a walk's time go by, and looks ahead when it is time to.
pub(super) fn tick<W: NpcCollisionWorld>(
    world: &W,
    actor: &Actor,
    goal: &mut Goal,
    (query, crowd): (Query<'_>, &Crowd),
    dt: f32,
) -> Way {
    let state = &mut goal.sidestep;
    state.think_in -= dt;
    state.look_in -= dt;
    state.since += dt;
    if state.think_in > 0. {
        return Way::Free;
    }
    let same = |leg: Leg| {
        (goal.sidestep.free).is_some_and(|(waypoint, direction)| {
            waypoint.abs_diff_eq(leg.waypoint, 0.1) && direction.abs_diff_eq(leg.direction, 0.1)
        })
    };
    if goal.sidestep.look_in > 0. && Leg::of(actor, goal).is_some_and(same) {
        goal.sidestep.think_in = MOVE_INTERVAL;
        return Way::Free;
    }
    think(world, actor, goal, (query, crowd))
}

/// Looks ahead, and finds the way around what is there.
pub(super) fn think<W: NpcCollisionWorld>(
    world: &W,
    actor: &Actor,
    goal: &mut Goal,
    (query, crowd): (Query<'_>, &Crowd),
) -> Way {
    let state = &mut goal.sidestep;
    (state.think_in, state.look_in) = (MOVE_INTERVAL, LOOK_DELAY);
    (state.way, state.met, state.free) = (None, None, None);
    let Some(leg) = Leg::of(actor, goal) else {
        return Way::Free;
    };
    let look = Look {
        world,
        actor,
        query,
        crowd,
        target: goal.request.target_entity,
        velocity: goal.motor.velocity(),
        leg: &leg,
    };
    let Some(met) = look.ahead() else {
        goal.sidestep.free = Some((leg.waypoint, leg.direction));
        return Way::Free;
    };
    goal.sidestep.met = Some(leg.feet.truncate() + met.toward);
    if look.goes_on(&met, goal.tolerance) {
        return Way::Free;
    }
    let hull = actor.ground.hull;
    if leg.is_reached(met.toward.length(), (hull.maxs.x - hull.mins.x) * 0.5) {
        goal.next += 1;
        return Way::Free;
    }
    goal.sidestep.way = look.around(&mut goal.sidestep, &met);
    if (goal.sidestep.direction()).is_some_and(|way| leg.turns_later(met.toward.length(), way)) {
        goal.sidestep.way = None;
        return Way::Free;
    }
    [Way::Closed, Way::Around][usize::from(goal.sidestep.is_aside())]
}

/// What a look along the ground met.
#[derive(Clone, Copy, Debug)]
struct Met {
    /// From the feet to where the walker would stand.
    toward: Vec2,
    normal: Vec2,
    /// The player counts as PLAYER; None is the world.
    who: Option<usize>,
}

impl Met {
    /// GenerateSuggestionFromTrace: what this speaks against within its look's arc, in thirds. The
    /// side that the surface leads to has less against it.
    fn against(&self, reach: f32, (center, span): (f32, f32)) -> impl Iterator<Item = Arc> {
        let cut = 1. - self.toward.length() / reach;
        let weight = match cut {
            _ if cut > 0.9 => 1.,
            _ if cut < 0.1 => 0.,
            _ => ((cut - 0.1) / 0.8).powi(2),
        };
        let third = span * (cut * 2.).min(1.) / 3.;
        let turn = self.toward.perp_dot(self.normal);
        let on = move |side: f32| {
            if side * turn > 0. {
                weight * cut
            } else {
                weight
            }
        };
        [-1., 0., 1.]
            .into_iter()
            .filter(move |_| weight >= 0.001)
            .map(move |side| Arc {
                center: center + side * third,
                span: third,
                weight: IN_THE_WAY * on(side),
            })
    }
}

/// One walker's look around.
struct Look<'a, W> {
    world: &'a W,
    actor: &'a Actor,
    query: Query<'a>,
    crowd: &'a Crowd<'a>,
    /// Whom the walk is to.
    target: usize,
    velocity: Vec2,
    leg: &'a Leg,
}

impl<W: NpcCollisionWorld> Look<'_, W> {
    /// What a walk of the look's length in `direction` meets; its steps within `stands` need a
    /// place to stand.
    fn probe(&self, direction: Vec2, query: Query<'_>, stands: f32) -> Option<Met> {
        let feet = self.leg.feet;
        let end = feet + (direction * self.leg.reach).extend(0.);
        let ground = self.actor.ground;
        let seen = npc_probe::ground_look(self.world, (feet, end), ground, query, stands);
        let player = (seen.transient && seen.blocker.is_none()).then_some(PLAYER);
        (!seen.completed).then(|| Met {
            toward: (seen.end - feet).truncate(),
            normal: seen.normal.truncate(),
            who: seen.blocker.or(player),
        })
    }

    /// The look at the waypoint; whom the walk is to is not in its way.
    fn ahead(&self) -> Option<Met> {
        let met = self.probe(self.leg.direction, self.query, self.leg.reach * 0.5)?;
        (met.who != Some(self.target)).then_some(met)
    }

    /// OnObstructionPreSteer: the waypoint comes first, or it is a door, which will be opened, or
    /// the goal is within its tolerance and nobody just walks past.
    fn goes_on(&self, met: &Met, tolerance: f32) -> bool {
        let leg = self.leg;
        let is_door = met.who.is_some_and(|id| self.crowd.is_door(id));
        let passing = met.who.and_then(|id| self.crowd.velocity(id)).is_some();
        let there = leg.goal && !passing && leg.distance + EPSILON < tolerance;
        is_door || there || met.toward.length() > leg.distance
    }

    fn is_npc(&self, met: &Met) -> bool {
        let is = |id| self.query.transients.iter().any(|t| t.entity == Some(id));
        met.who.is_some_and(is)
    }

    /// CAI_PlaneSolver::Solve: the way around what was met, if there is one and this think's part
    /// of it is free.
    fn around(&self, state: &mut Sidestep, met: &Met) -> Option<Vec2> {
        if state.gives_up(self.leg) {
            return None;
        }
        let before = state.yaw.take();
        let close = met.toward.length() < CLOSE;
        let span = if close { SPREAD_CLOSE } else { SPREAD };
        let center = self.leg.direction.to_angle().to_degrees();
        let mut against = self.circles();
        self.look_around(met, (center, span), &mut against);
        if let Some(yaw) = before.filter(|_| !close) {
            against.push(Arc {
                center: yaw + 180.,
                span: 180.,
                weight: BACK,
            });
        }
        let wish = Arc {
            center,
            span,
            weight: 1.,
        };
        let yaw = vote::best(wish, self.is_npc(met), &against)?;
        let turn = before.map_or(0., |before| (yaw - before).rem_euclid(360.));
        if turn > 165. && turn < 195. {
            return None;
        }
        // The walker keeps some of where it is going.
        let kept = if before.is_some() { 0.1 } else { 0.2 };
        let new = Vec2::from_angle(yaw.to_radians());
        let old = self.velocity.try_normalize().unwrap_or(new);
        let way = old * kept + new * (1. - kept);
        let feet = self.leg.feet;
        let next = feet + (way * self.leg.speed * MOVE_INTERVAL).extend(0.);
        let ground = self.actor.ground;
        let free = npc_probe::ground_move(self.world, feet, next, ground, self.query).completed;
        state.yaw = free.then_some(yaw);
        free.then_some(way)
    }

    /// GenerateObstacleSuggestions: what the world speaks against. The looks to a side end with
    /// the first that is free; nobody knows the directions beyond.
    fn look_around(&self, met: &Met, (center, span): (f32, f32), against: &mut Vec<Arc>) {
        let world = Query {
            contents_mask: self.query.contents_mask & !CONTENTS_MONSTER,
            transients: &[],
            ..self.query
        };
        let reach = self.leg.reach;
        let stands = self.leg.speed * MOVE_INTERVAL;
        let look = |yaw: f32| self.probe(Vec2::from_angle(yaw.to_radians()), world, stands);
        let span = span / (2 * SIDE_LOOKS + 1) as f32;
        let front = if self.is_npc(met) {
            look(center)
        } else {
            Some(*met)
        };
        against.extend(front.iter().flat_map(|m| m.against(reach, (center, span))));
        for side in [span, -span] {
            let mut free = false;
            for i in 1..=SIDE_LOOKS {
                let center = center + side * i as f32;
                if free {
                    against.push(Arc {
                        center,
                        span,
                        weight: UNKNOWN,
                    });
                } else if let Some(met) = look(center - side * 0.5) {
                    against.extend(met.against(reach, (center, span)));
                } else {
                    free = true;
                }
            }
        }
    }

    /// GenerateObstacleNpcs and GenerateCircleObstacleSuggestions: everyone near stands in a
    /// circle around his hull's corners, with room for the walker's own; the player's is twice as
    /// wide.
    fn circles(&self) -> Vec<Arc> {
        let own = self.actor.ground.hull;
        let middle = |feet: Vec3, hull: Hull| feet.z + (hull.mins.z + hull.maxs.z) * 0.5;
        let height = |hull: Hull| hull.maxs.z - hull.mins.z;
        let radius = |hull: Hull| (hull.maxs - hull.mins).truncate().length() * 0.5;
        let feet = self.leg.feet;
        let circle = |other: &npc_probe::ActorHull| {
            let id = other.entity.unwrap_or(PLAYER);
            let above = middle(other.feet, other.hull) - middle(feet, own);
            let level = above.abs() <= (height(other.hull) + height(own)) * 0.5;
            if !level || id == self.target || self.crowd.apart.contains(&id) {
                return None;
            }
            let wide = if id == PLAYER { 2. } else { 1. };
            let to = (other.feet - feet).truncate();
            let mut arc = circle(to, radius(own) + radius(other.hull) * wide, self.leg)?;
            if let Some(velocity) = self.crowd.velocity(id) {
                arc.weight = ahead_of(arc.weight, self.velocity, velocity);
            }
            arc.weight *= IN_THE_WAY;
            Some(arc)
        };
        self.query.transients.iter().filter_map(circle).collect()
    }
}

/// The arc that a circle around `to` takes away, and its weight: 1 when the walker is in it, 0 at
/// the end of its look. What lies behind it does not count.
fn circle(to: Vec2, radius: f32, leg: &Leg) -> Option<Arc> {
    let distance = to.length();
    let center = to.to_angle().to_degrees();
    if distance * distance < 0.001 || distance >= radius + leg.reach {
        return None;
    }
    if distance <= radius {
        return Some(Arc {
            center,
            span: INSIDE,
            weight: 1.,
        });
    }
    let weight = 1. - (distance - radius) / leg.reach;
    let near = ((weight - 0.75) / 0.25).max(0.);
    let span = 2. * (radius / distance).asin().to_degrees() * (1. + 0.5 * near);
    (to.dot(leg.direction) >= 0.).then_some(Arc {
        center,
        span,
        weight,
    })
}

/// AdjustRegulationWeight: someone who walks the same way, and no slower, is hardly in the way.
fn ahead_of(weight: f32, own: Vec2, other: Vec2) -> f32 {
    let along = own.normalize_or_zero().dot(other.normalize_or_zero());
    if along <= 0. || other.length() < own.length() * 0.9 {
        return weight;
    }
    match along {
        _ if along > 0.86 => 0.,
        _ if along > 0.7 => weight.powi(3),
        _ => weight.powi(2),
    }
}

#[cfg(test)]
mod tests;
