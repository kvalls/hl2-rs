//! The blended motor's speed plan for ground moves (Source SDK `game/server/ai_blended_movement.cpp`
//! CAI_BlendedMotor::BuildVelocityScript, InsertSlowdown and GetMoveScriptDist; `ai_motor.cpp`
//! DeltaV; `baseanimating.cpp` GetIdealAccel). HL2's humanoids (CAI_BaseHumanoid: citizens,
//! vortigaunts, Barney, metrocops, soldiers...), zombies, antlions and striders neither start nor
//! stop at full speed. Every move their motor lays a script along the path ahead: the current
//! speed where the NPC stands, the point one move interval ahead, every waypoint at the ideal
//! speed scaled by how sharply the path turns there (the dot of its two legs plus 0.2, clamped to
//! 0..1), the arrival speed at the end (an idle arrival: 0) and, when the move stops short of
//! its goal (an arrival distance), 1 u/s there. The speeds are then limited by the acceleration
//! forward and backward, the stretches where the ideal speed is reached get its nodes, and this
//! tick's distance is read off the script. Retail server.dll carries the same three `ai_path_*`
//! cvars (their defaults, 1, are assumed). Slopes and stairs lower the ideal speed (`slopes`).
//! The body turns ahead of the path's corners (`turns`).
//! Not modeled: the companions' doubled acceleration when stepping out of the player's way, and
//! the idle layer the motor blends in by 1 - speed/ideal (ours slows the move's cycle instead).
use super::{Actor, Goal, GoalBlockReason, GoalKey};
use crate::npc_probe::{NpcCollisionWorld, Query};
use glam::{Vec2, Vec3};
use modkit_core::animation::RootMotion;

mod slopes;
mod turns;

/// GetIdealAccel per class (speed change per second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accel {
    /// CBaseAnimating: the ideal speed + 50.
    PlusFifty,
    /// CNPC_MetroPolice and CNPC_Antlion: twice the ideal speed.
    Twice,
    /// CNPC_Strider: the ideal speed.
    Same,
}

impl Accel {
    /// The blended motor's classes (CAI_BlendingHost: CAI_BaseHumanoid and everything under
    /// CAI_BaseActor, CNPC_BaseZombie and its kin, CNPC_Antlion, CAI_BlendedNPC's antlion
    /// guard, CNPC_Strider); every other ground NPC moves at full speed at once (CAI_Motor).
    pub fn for_class(class: &str) -> Option<Self> {
        match class {
            "npc_metropolice" | "npc_antlion" => Some(Self::Twice),
            "npc_strider" => Some(Self::Same),
            "npc_citizen" | "npc_barney" | "npc_alyx" | "npc_vortigaunt" | "npc_fisherman"
            | "npc_kleiner" | "npc_eli" | "npc_breen" | "npc_mossman" | "npc_gman" | "npc_monk"
            | "npc_magnusson" | "npc_dog" | "npc_hunter" | "npc_combine_s" | "npc_antlionguard" => {
                Some(Self::PlusFifty)
            }
            _ if crate::ai::zombie::is_zombie_class(class) => Some(Self::PlusFifty),
            _ => None,
        }
    }

    fn of(self, ideal: f32) -> f32 {
        match self {
            Self::PlusFifty => ideal + 50.,
            Self::Twice => ideal * 2.,
            Self::Same => ideal,
        }
    }
}

/// The AI's move interval: the navigator expects one interval of travel at the ground speed
/// (MoveCalcBaseGoal's curExpectedDist).
pub(super) const MOVE_INTERVAL: f32 = 0.1;
/// Added to a turn's dot before it scales the ideal speed.
const TURN_DOT_BIAS: f32 = 0.2;
/// The speed of a slowdown point, and how far behind an obstruction ahead it lies.
const SLOWDOWN_SPEED: f32 = 1.;
const PAST_OBSTRUCTION: f32 = 16.;
/// Accelerations below this are treated as none (a still actor).
const MIN_ACCEL: f32 = 0.001;

/// What the motor keeps between a goal's ticks.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motor {
    speed: f32,
    /// The speed it would like to go at.
    pub(super) ideal: f32,
    /// The direction of the last ground step, whichever way the actor faces.
    pub(super) heading: Vec2,
    /// Seconds the rest of the walk takes (GetTimeToNavGoal).
    pub(super) time_left: Option<f32>,
    /// It brakes for the goal, and does until the walk ends (IsDeceleratingToGoal).
    slowing: bool,
    /// Where this tick turns the body, when that is not along the path (`turns`).
    pub(super) facing: Option<f32>,
    /// Where the walk's path was asked for: without a direction of its own it arrives facing
    /// from there to the goal (CAI_Navigator::SetGoal).
    asked_at: Vec2,
    slope: slopes::Slope,
}
impl Motor {
    pub fn velocity(&self) -> Vec2 {
        self.heading * self.speed
    }
}

/// A move's state as the motor sees it.
pub(super) struct Plan<'a> {
    pub feet: Vec3,
    /// The current velocity's direction (zero when still).
    pub heading: Vec2,
    pub speed: f32,
    /// The waypoints left, the goal last.
    pub waypoints: &'a [Vec3],
    pub ideal: f32,
    /// The share of the ideal speed the ground allows (`slopes`).
    pub share: f32,
    pub accel: f32,
    /// Distance short of the goal where the move ends (0: at the goal).
    pub arrival_distance: f32,
    /// How far it is to what stands in the way.
    pub obstruction: Option<f32>,
    /// Where it steps when that is not at the waypoint.
    pub aside: Option<Vec2>,
    /// The body's yaw now.
    pub body: f32,
    /// The yaw to arrive with (None: the last leg's).
    pub arrival: Option<f32>,
}

/// One tick of the script.
pub(super) struct Step {
    pub distance: f32,
    /// The speed at its end.
    pub speed: f32,
    /// The seconds the whole rest of the walk takes.
    pub left: f32,
    /// Stopping at the goal takes more than the usual braking from here on.
    pub slowing: bool,
    pub facing: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Node {
    at: Vec2,
    speed: f32,
    /// One of the path's waypoints, or its goal.
    waypoint: bool,
}

impl Node {
    /// A node the motor adds between the waypoints.
    fn between(at: Vec2, speed: f32) -> Self {
        Self {
            at,
            speed,
            waypoint: false,
        }
    }
}

/// A tick starts where the actor stands, with no turn planned yet.
pub(super) fn begin(goal: &mut Goal, pose: &super::ActorPose) {
    goal.feet = pose.feet;
    goal.yaw = pose.yaw_degrees;
    goal.motor.facing = None;
}

/// A cancelled moving goal leaves its motor on the actor: the AI cancels and re-requests in
/// the same tick when it re-paths, and the motor's velocity outlives the path (only MoveStop,
/// at arrival or a failure, zeroes it).
pub(super) fn carry(actor: Option<&mut Actor>, goal: &Goal, clock: f64) {
    if let Some(actor) = actor.filter(|_| goal.state == super::GoalState::Moving) {
        actor.carried = Some((goal.motor, clock));
    }
}

/// A new goal's motor: the one it replaces if that is moving, else the one carried from a goal
/// cancelled on this clock, else at rest.
pub(super) fn starting(
    previous: Option<&Goal>,
    actor: Option<&mut Actor>,
    clock: f64,
    feet: Vec3,
) -> Motor {
    let moving = previous.filter(|g| g.state == super::GoalState::Moving);
    let motor = moving.map(|goal| goal.motor).or_else(|| {
        let (motor, at) = actor?.carried.take()?;
        (at == clock).then_some(motor)
    });
    Motor {
        asked_at: feet.truncate(),
        slowing: false,
        ..motor.unwrap_or_default()
    }
}

impl super::Controller {
    /// Whether this actor's walk brakes for its goal.
    /// SetArrivalDirection: the walk of `key` turns to this yaw at its end.
    pub fn arrive_facing(&mut self, key: GoalKey, yaw: f32) {
        if let Some(goal) = self.goals.get_mut(&key) {
            goal.request.arrival_yaw = Some(yaw);
        }
    }
    pub fn slows_for_goal(&self, entity: usize) -> bool {
        self.goals
            .iter()
            .any(|(key, goal)| key.actor == entity && goal.state.is_moving() && goal.motor.slowing)
    }
}

/// The yaw `goal` arrives with (GetArrivalDirection).
fn arrival_yaw(goal: &Goal, waypoints: &[Vec3]) -> Option<f32> {
    goal.request.arrival_yaw.or_else(|| {
        let straight = waypoints.last()?.truncate() - goal.motor.asked_at;
        (straight != Vec2::ZERO).then(|| straight.y.atan2(straight.x).to_degrees())
    })
}

/// How fast the played sequence carries its actor.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pace {
    /// Straight ahead.
    forward: f32,
    /// The share of that in the direction the actor walks in (`tracks::ground_ratio`).
    ratio: f32,
}

/// The speed the walk would like to go at now (MoveCalcBaseGoal): the directional ground speed.
/// Updates the goal's motor.
pub(super) fn pace(
    actor: &Actor,
    goal: &mut Goal,
    track: &RootMotion,
) -> Result<Pace, GoalBlockReason> {
    let ratio = super::tracks::ground_ratio(actor, goal, track);
    let duration = track
        .duration()
        .map_err(|e| GoalBlockReason::RootMotion(e.to_string()))?;
    let cycle = track
        .movement(0., 1.)
        .map_err(|e| GoalBlockReason::RootMotion(e.to_string()))?
        .position
        .x;
    let forward = cycle * actor.scale * actor.playback_rate / duration;
    goal.motor.ideal = forward * ratio;
    Ok(Pace { forward, ratio })
}

/// The root motion's time this tick covers: `dt` at the playback rate, less what the motor holds
/// back (nothing for an actor without the blended motor). Updates the goal's motor.
pub(super) fn motion_time<W: NpcCollisionWorld>(
    (world, query): (&W, Query<'_>),
    actor: &Actor,
    goal: &mut Goal,
    Pace { forward, ratio }: Pace,
    dt: f32,
) -> f32 {
    let full = dt * actor.playback_rate;
    let ideal = goal.motor.ideal;
    if !ideal.is_finite() || ideal <= 0. || dt <= 0. {
        return full;
    }
    let waypoints = goal.route.feet.get(goal.next..).unwrap_or(&[]);
    let Some(rule) = actor.accel else {
        let legs = std::iter::once(&goal.feet).chain(waypoints).zip(waypoints);
        let path: f32 = legs.map(|(a, b)| a.truncate().distance(b.truncate())).sum();
        goal.motor.time_left = Some(path / ideal);
        goal.motor.speed = ideal;
        return full * ratio;
    };
    slopes::tick(world, actor, goal, query, (ideal, dt));
    let current = goal.motor.speed;
    let waypoints = goal.route.feet.get(goal.next..).unwrap_or(&[]);
    let plan = Plan {
        feet: goal.feet,
        heading: goal.motor.heading * if current > 0. { 1. } else { 0. },
        speed: current,
        waypoints,
        ideal,
        share: goal.motor.slope.share(),
        accel: rule.of(ideal),
        arrival_distance: goal.request.event_distance,
        obstruction: goal.sidestep.distance(goal.feet),
        aside: goal.sidestep.direction(),
        body: goal.yaw,
        arrival: arrival_yaw(goal, waypoints),
    };
    let step = step(&plan, dt);
    goal.motor.speed = step.speed;
    goal.motor.time_left = Some(step.left);
    goal.motor.slowing |= step.slowing;
    goal.motor.facing = step.facing;
    full * (step.distance / (forward * dt)).clamp(0., ratio.max(1.))
}

/// Lays the script and reads this tick off it.
pub(super) fn step(plan: &Plan, dt: f32) -> Step {
    let mut nodes = waypoint_nodes(plan);
    let ideal = plan.ideal * plan.share;
    let total: f32 = nodes.windows(2).map(|w| w[0].at.distance(w[1].at)).sum();
    if nodes.len() < 2 || plan.accel < MIN_ACCEL {
        return Step {
            distance: ideal * dt,
            speed: ideal,
            left: total / ideal,
            slowing: false,
            facing: None,
        };
    }
    let slowing = plan.speed.powi(2) > 2. * plan.accel * total;
    if let Some(distance) = plan.obstruction {
        insert_slowdown(&mut nodes, distance + PAST_OBSTRUCTION);
    }
    if plan.arrival_distance > 0. {
        insert_slowdown(&mut nodes, total - plan.arrival_distance);
    }
    // The current speed, by how far the path's first leg turns from the velocity.
    let first = (nodes[1].at - nodes[0].at).normalize_or_zero();
    nodes[0].speed *= first.dot(plan.heading).clamp(0., 1.);
    clamp_speeds(&mut nodes, plan.accel);
    insert_ideal_nodes(&mut nodes, ideal, plan.accel);
    let left = total_time(&mut nodes, plan.arrival_distance);
    let facing = turns::facing(&mut nodes, plan, dt);
    let (distance, speed) = integrate(&mut nodes, dt);
    Step {
        distance,
        speed,
        left,
        slowing,
        facing,
    }
}

/// The seconds of the script's leg `i`; one between two standstills creeps.
fn leg_time(nodes: &mut [Node], i: usize) -> f32 {
    if nodes[i].speed <= 0. && nodes[i + 1].speed <= 0. {
        nodes[i + 1].speed = SLOWDOWN_SPEED;
    }
    let (v0, v1) = (nodes[i].speed.max(0.), nodes[i + 1].speed.max(0.));
    nodes[i].at.distance(nodes[i + 1].at) / (0.5 * (v0 + v1))
}

/// The seconds to the script's end (GetMoveScriptTotalTime). An arrival distance ends it at the
/// node before the legs that cover the distance; the goal's own node counts as an empty leg.
fn total_time(nodes: &mut [Node], arrival_distance: f32) -> f32 {
    let mut end = nodes.len() - 1;
    let mut inside = arrival_distance;
    while end > 0 && inside > 1. {
        if end + 1 < nodes.len() {
            inside -= nodes[end].at.distance(nodes[end + 1].at);
        }
        end -= 1;
    }
    (0..end).map(|i| leg_time(nodes, i)).sum()
}

/// The script's nodes: here, one move interval ahead, each waypoint by its turn, the goal at
/// the arrival speed (0: an idle arrival). Waypoints under a unit before the next are dropped.
fn waypoint_nodes(plan: &Plan) -> Vec<Node> {
    let here = plan.feet.truncate();
    let mut nodes = vec![Node::between(here, plan.speed)];
    let Some(first) = plan.waypoints.first().map(|w| w.truncate()) else {
        return nodes;
    };
    // The step itself comes first (ai_path_adjust_speed_on_immediate_turns).
    let to = (plan.aside).unwrap_or_else(|| (first - here).normalize_or_zero());
    let ahead = to * (plan.ideal * MOVE_INTERVAL).min(here.distance(first));
    let points: Vec<Vec2> = std::iter::once(here + ahead)
        .chain(plan.waypoints.iter().map(|w| w.truncate()))
        .collect();
    for (i, &at) in points.iter().enumerate() {
        let speed = match points.get(i + 1) {
            Some(&next) => {
                if at.distance(next) < 1. {
                    continue;
                }
                let out = (next - at).normalize_or_zero();
                let into = (at - nodes[nodes.len() - 1].at).normalize_or_zero();
                plan.ideal * plan.share * (out.dot(into) + TURN_DOT_BIAS).clamp(0., 1.)
            }
            // The arrival sequence's entry speed: the actors' arrivals here are idles.
            None => 0.,
        };
        nodes.push(Node {
            at,
            speed,
            waypoint: i > 0,
        });
    }
    nodes
}

/// A point `distance` along the script where the speed falls to 1 u/s.
fn insert_slowdown(nodes: &mut Vec<Node>, mut distance: f32) {
    if distance <= 0. {
        return;
    }
    for i in 0..nodes.len() - 1 {
        let length = nodes[i].at.distance(nodes[i + 1].at);
        if length > 0. && distance < length {
            let at = nodes[i].at.lerp(nodes[i + 1].at, distance / length);
            nodes.insert(i + 1, Node::between(at, SLOWDOWN_SPEED));
            return;
        }
        distance -= length;
    }
}

/// Speeds the acceleration cannot reach over a leg are lowered: forward from the start, then
/// backward from the end (deceleration).
fn clamp_speeds(nodes: &mut [Node], accel: f32) {
    let reachable = |from: f32, length: f32| (from * from + 2. * accel * length).sqrt();
    for i in 0..nodes.len() - 1 {
        let length = nodes[i].at.distance(nodes[i + 1].at);
        nodes[i + 1].speed = nodes[i + 1].speed.min(reachable(nodes[i].speed, length));
    }
    for i in (1..nodes.len()).rev() {
        let length = nodes[i - 1].at.distance(nodes[i].at);
        nodes[i - 1].speed = nodes[i - 1].speed.min(reachable(nodes[i].speed, length));
    }
}

/// Nodes where a leg reaches the ideal speed and leaves it again, or, on a leg too short for
/// that, where it peaks.
fn insert_ideal_nodes(nodes: &mut Vec<Node>, ideal: f32, accel: f32) {
    let span = |v: f32, t: f32| v * t + 0.5 * accel * t * t;
    let mut i = 0;
    while i + 1 < nodes.len() {
        let (a, b) = (nodes[i], nodes[i + 1]);
        let length = a.at.distance(b.at);
        let (t1, t2) = ((ideal - a.speed) / accel, (ideal - b.speed) / accel);
        let (d1, d2) = (span(a.speed, t1), span(b.speed, t2));
        // (distance along the leg, speed) of the new nodes.
        let mut inserted = Vec::new();
        if d1 + d2 < length {
            if d1 > 1. && t1 > 0.1 {
                inserted.push((d1, ideal));
            }
            if length - d2 > 1. && t2 > 0.1 {
                inserted.push((length - d2, ideal));
            }
        } else if delta_v(a.speed, b.speed, length).abs() < accel {
            // Accelerate for `up`, then decelerate for `down` onto the next speed.
            let both = accel * length + 0.5 * (a.speed * a.speed + b.speed * b.speed);
            let up = (both.sqrt() - a.speed) / accel;
            let down = (a.speed + accel * up - b.speed) / accel;
            let peak = a.speed + accel * up;
            if up > 0. && down > 0. && peak < ideal {
                inserted.push((span(a.speed, up), peak));
            }
        }
        let count = inserted.len();
        for (k, (d, speed)) in inserted.into_iter().enumerate() {
            let at = a.at.lerp(b.at, d / length);
            nodes.insert(i + 1 + k, Node::between(at, speed));
        }
        i += count + 1;
    }
}

/// The acceleration that turns speed `from` into `to` over `length` (DeltaV).
fn delta_v(from: f32, to: f32, length: f32) -> f32 {
    0.5 * (to * to - from * from) / length
}

/// Walks the script for `dt` (speed linear in time on each leg): the distance covered and the
/// speed reached.
fn integrate(nodes: &mut [Node], dt: f32) -> (f32, f32) {
    let mut left = dt;
    let mut distance = 0.;
    for i in 0..nodes.len() - 1 {
        let time = leg_time(nodes, i);
        let (v0, v1) = (nodes[i].speed.max(0.), nodes[i + 1].speed.max(0.));
        if left < time {
            let speed = v0 + (v1 - v0) * left / time;
            return (distance + 0.5 * (v0 + speed) * left, speed);
        }
        distance += nodes[i].at.distance(nodes[i + 1].at);
        left -= time;
    }
    (distance, nodes[nodes.len() - 1].speed.max(0.))
}

#[cfg(test)]
mod tests;
