//! What a move does near its goal (Source SDK game/server/ai_navigator.cpp FindPath,
//! DoFindPath, OnObstructionPreSteer, OnMoveBlocked; baseflex.cpp's MoveTo events). A walk
//! that nothing stops always ends at its goal: the tolerance is for a blocked one.
use super::{Actor, Goal, MoveRequest, MoveStyle};
use glam::Vec3;
use serde::Serialize;

/// MoveUpdateWaypoint: a waypoint this near is reached.
const REACHED: f32 = 0.1;

/// Whose tolerance a move has.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Tolerance {
    /// A scene's MoveTo event: half the hull's width. A goal this near is not walked to.
    Event,
    /// "Force short movement" events and scripted_sequence walk these last units too.
    Short,
    /// A schedule's path: its TASK_SET_TOLERANCE_DISTANCE, else GetDefaultNavGoalTolerance
    /// (two hull widths).
    Path(Option<f32>),
    /// GOALTYPE_ENEMY: a schedule's path, with at least the default.
    Enemy(Option<f32>),
}
impl Default for Tolerance {
    fn default() -> Self {
        Self::Path(None)
    }
}
/// CChoreoEvent::FORCESHORTMOVEMENT.
const FORCE_SHORT_MOVEMENT: u8 = 1 << 4;
impl MoveRequest {
    /// A scene's MoveTo event: its target entity and place, and its distance and flags.
    pub fn event(
        (target_entity, target_feet): (usize, Vec3),
        style: MoveStyle,
        (event_distance, flags): (f32, u8),
    ) -> Self {
        let short = flags & FORCE_SHORT_MOVEMENT != 0;
        Self {
            target_entity,
            target_feet,
            style,
            event_distance,
            tolerance: [Tolerance::Event, Tolerance::Short][usize::from(short)],
            arrival_yaw: None,
        }
    }
}
impl Tolerance {
    fn distance(self, width: f32) -> f32 {
        let default = width * 2.;
        match self {
            Self::Event => width * 0.5,
            Self::Short => REACHED,
            Self::Path(set) => set.unwrap_or(default),
            Self::Enemy(set) => set.map_or(default, |s| s.max(default)),
        }
    }
}
/// The distance within which a blocked move has arrived.
pub(super) fn of(actor: &Actor, request: &MoveRequest) -> f32 {
    let hull = actor.ground.hull;
    let base = request.tolerance.distance(hull.maxs.x - hull.mins.x);
    base.max(request.event_distance).max(REACHED)
}
/// Whether an actor at `feet` need not move at all.
pub(super) fn stands_at_goal(goal: &Goal, feet: Vec3) -> bool {
    let to = goal.request.target_feet - feet;
    match goal.request.tolerance {
        Tolerance::Event | Tolerance::Short => to.length() <= goal.tolerance,
        Tolerance::Path(_) | Tolerance::Enemy(_) => to.truncate().length() <= REACHED,
    }
}
/// Whether a move blocked at `feet` has arrived (ComputePathDistance: across the floor).
pub(super) fn arrives_blocked(goal: &Goal, feet: Vec3) -> bool {
    (goal.request.target_feet - feet).truncate().length() <= goal.tolerance
}

#[cfg(test)]
mod tests {
    use super::super::tests::{key, make_controller, pose, request, world};
    use super::super::{normal_human, Controller, GoalState};
    use super::*;
    use crate::npc_probe::ActorHull;
    use crate::physics::Physics;

    /// Walks actor 7 toward `goal` for up to `seconds`; its state and where it stands.
    fn walk(
        controller: &mut Controller,
        (goal, tolerance): (Vec3, Tolerance),
        others: &[ActorHull],
        seconds: f32,
    ) -> (GoalState, Vec3) {
        let physics = Physics::new(&world(vec![]));
        let mut wanted = request(goal);
        wanted.tolerance = tolerance;
        let mut feet = Vec3::ZERO;
        controller.request(key(1), wanted, pose(feet), &physics, others);
        for _ in 0..(seconds / 0.015) as usize {
            for moved in controller.tick(&physics, &[pose(feet)], others, 0.015, false) {
                feet = moved.feet;
            }
        }
        (controller.status(key(1)).unwrap().clone(), feet)
    }
    fn standing_at(x: f32) -> ActorHull {
        ActorHull {
            entity: Some(8),
            feet: Vec3::new(x, 0., 0.),
            hull: normal_human(1., 18., 1.).unwrap().hull,
        }
    }

    #[test]
    fn a_schedules_path_is_walked_to_its_end_and_a_scenes_event_is_not() {
        // d1_trainstation_01's queue: 8 units from where a citizen stands to its node.
        let near = Vec3::new(8., 0., 0.);
        for (tolerance, walks) in [
            (Tolerance::Event, false),
            (Tolerance::Short, true),
            (Tolerance::Path(Some(4.)), true),
            (Tolerance::Path(None), true),
            (Tolerance::Enemy(None), true),
        ] {
            let (state, feet) = walk(&mut make_controller(None), (near, tolerance), &[], 1.);
            assert_eq!(state, GoalState::Arrived, "{tolerance:?}");
            let expected = if walks { 8. } else { 0. };
            assert!((feet.x - expected).abs() <= REACHED, "{tolerance:?} {feet}");
        }
    }

    #[test]
    fn a_mark_over_the_floor_is_walked_to_and_one_on_a_ledge_is_not() {
        // d1_trainstation_01's mark_barney_02 hangs 16 units over the pen's doorway; its scene
        // waits for Barney to get there. Half a hull's height (36) is the most.
        for (height, arrives) in [(16., true), (35., true), (40., false)] {
            let mark = Vec3::new(74., 0., height);
            let (state, feet) = walk(
                &mut make_controller(None),
                (mark, Tolerance::Event),
                &[],
                3.,
            );
            assert_eq!(state.is_arrived(), arrives, "{height} {state:?} {feet}");
        }
    }

    #[test]
    fn a_blocked_path_arrives_within_its_tolerance() {
        // Someone stands on the goal: a hull's width (26) is the nearest to get.
        let goal = Vec3::new(200., 0., 0.);
        let others = [standing_at(200.)];
        for (tolerance, arrives) in [
            (Tolerance::Path(None), true),
            (Tolerance::Path(Some(48.)), true),
            (Tolerance::Path(Some(4.)), false),
            (Tolerance::Enemy(Some(4.)), true),
            (Tolerance::Event, false),
        ] {
            let (state, feet) = walk(&mut make_controller(None), (goal, tolerance), &others, 4.);
            assert_eq!(
                state.is_arrived(),
                arrives,
                "{tolerance:?} {state:?} {feet}"
            );
        }
    }
}
