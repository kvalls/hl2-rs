//! Which goal moves an actor. The SDK's NPC has one navigator: a SetGoal that finds no route
//! leaves it free, so the next scene's or script's walk goes ahead (Source SDK
//! `game/server/baseflex.cpp` ProcessMoveToSceneEvent). A scripted_sequence takes its actor from a
//! scene's walk at once, also in the middle of it (`scripted.cpp` StartScript); the scene gets him
//! back when the script is over.
use super::{
    ActorPose, Controller, Goal, GoalBlockReason, GoalKey, GoalState, MoveRequest, AI_SCENE,
};

/// A goal that never got going: it does not move the actor and does not hold it.
fn waits(state: &GoalState) -> bool {
    matches!(
        state,
        GoalState::Blocked(
            GoalBlockReason::NoRoute
                | GoalBlockReason::MissingGraph
                | GoalBlockReason::ScriptOwned
                | GoalBlockReason::ActorBusy
        )
    )
}

/// A scripted_sequence's walk to its mark: only that one ends at the mark's angles.
fn is_script(goal: &Goal) -> bool {
    goal.request.arrival_yaw.is_some()
}

/// A scene's walk that a script may end: nobody is taken off a ladder or out of a jump.
fn yields(key: &GoalKey, goal: &Goal) -> bool {
    key.scene != AI_SCENE && !is_script(goal) && !goal.link.traversing()
}

impl Controller {
    /// A move request's admission: valid numbers for this actor, no script owning it and no
    /// other goal of the actor holding it. A scene's or script's request passes the goals that
    /// wait; the AI's leaves the actor to them.
    pub(super) fn admit(
        &self,
        key: GoalKey,
        pose: &ActorPose,
        request: &MoveRequest,
    ) -> Result<(), GoalBlockReason> {
        if pose.entity != key.actor
            || !pose.feet.is_finite()
            || !pose.yaw_degrees.is_finite()
            || !request.target_feet.is_finite()
            || !request.event_distance.is_finite()
            || request.event_distance < 0.
        {
            return Err(GoalBlockReason::InvalidInput);
        }
        if pose.scripted_by.is_some() {
            return Err(GoalBlockReason::ScriptOwned);
        }
        if self.taken(key, request.arrival_yaw.is_some()) {
            return Err(GoalBlockReason::ActorBusy);
        }
        Ok(())
    }

    /// Whether another goal than `key`, a script's walk or not, holds its actor.
    pub(super) fn taken(&self, key: GoalKey, script: bool) -> bool {
        let passes = |other: &GoalKey, goal: &Goal| {
            matches!(goal.state, GoalState::Arrived | GoalState::Canceled)
                || (key.scene != AI_SCENE && waits(&goal.state))
                || (script && yields(other, goal))
        };
        let mut goals = self.goals.iter();
        goals.any(|(other, goal)| other.actor == key.actor && *other != key && !passes(other, goal))
    }

    /// The admitted request takes the actor: the goals it passed no longer look for a route,
    /// which would pull the actor back. Those that wait their turn (`waiting`) still get it, and so
    /// does a walk that a script interrupts.
    pub(super) fn supersede(&mut self, key: GoalKey, script: bool) {
        for (other, goal) in &mut self.goals {
            let busy = GoalState::Blocked(GoalBlockReason::ActorBusy);
            let done = matches!(goal.state, GoalState::Arrived | GoalState::Canceled);
            if other.actor != key.actor || *other == key || done || goal.state == busy {
                continue;
            }
            if waits(&goal.state) {
                goal.state = busy;
                goal.superseded = true;
            } else if script && yields(other, goal) {
                goal.state = busy;
                goal.retry_time = 0.;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{key, make_controller, pose, request, world};
    use super::*;
    use crate::physics::Physics;
    use glam::Vec3;

    const BUSY: GoalState = GoalState::Blocked(GoalBlockReason::ActorBusy);
    /// Far under the floor: no route.
    const UNREACHABLE: Vec3 = Vec3::new(100., 0., -500.);

    #[test]
    fn a_walk_without_a_route_does_not_hold_the_actor() {
        // ep1_citadel_00: Alyx's scene found no route to its mark and ss_alyx_climb, which came
        // four seconds later, was turned away for good.
        let physics = Physics::new(&world(vec![]));
        let mut controller = make_controller(None);
        let mut feet = Vec3::ZERO;
        controller.request(key(1), request(UNREACHABLE), pose(feet), &physics, &[]);
        assert!(waits(controller.status(key(1)).unwrap()));
        let ai = controller.request(
            key(AI_SCENE),
            request(Vec3::X * 60.),
            pose(feet),
            &physics,
            &[],
        );
        assert_eq!(ai, BUSY);
        let script = controller.request(key(2), request(Vec3::X * 60.), pose(feet), &physics, &[]);
        assert_eq!(script, GoalState::Moving);
        // The walk under way holds the actor.
        let late = controller.request(key(3), request(Vec3::X * -60.), pose(feet), &physics, &[]);
        assert_eq!(late, BUSY);
        controller.cancel(key(3));
        for _ in 0..200 {
            for moved in controller.tick(&physics, &[pose(feet)], &[], 0.015, false) {
                // Only the admitted walk moves him; the first one's own report is empty.
                assert!(moved.key == key(2) || moved.sequence.is_none());
                feet = moved.feet;
            }
        }
        assert!(controller.status(key(2)).unwrap().is_arrived());
        assert!((feet.x - 60.).abs() < 1., "{feet}");
        assert_eq!(controller.status(key(1)), Some(&BUSY));
        // Nor does the walk that never began hold the actor.
        let next = controller.request(key(4), request(Vec3::ZERO), pose(feet), &physics, &[]);
        assert_eq!(next, GoalState::Moving);
    }

    #[test]
    fn a_script_takes_its_actor_from_a_scenes_walk() {
        // ep1_citadel_00: Alyx's scene sends her to Dog, who stands in her way, and orders her climb.
        let physics = Physics::new(&world(vec![]));
        let mut controller = make_controller(None);
        let mut feet = Vec3::ZERO;
        let far = Vec3::X * 300.;
        controller.request(key(1), request(far), pose(feet), &physics, &[]);
        assert_eq!(controller.status(key(1)), Some(&GoalState::Moving));
        let order = MoveRequest {
            arrival_yaw: Some(90.),
            ..request(Vec3::X * -60.)
        };
        let script = controller.request(key(2), order.clone(), pose(feet), &physics, &[]);
        assert_eq!(script, GoalState::Moving);
        assert_eq!(controller.status(key(1)), Some(&BUSY));
        // Another script does not take him from the first.
        let second = controller.request(key(3), order, pose(feet), &physics, &[]);
        assert_eq!(second, BUSY);
        controller.cancel(key(3));
        let mut nearest = 0f32;
        for _ in 0..600 {
            for moved in controller.tick(&physics, &[pose(feet)], &[], 0.015, false) {
                feet = moved.feet;
            }
            nearest = nearest.min(feet.x);
        }
        // To the script's mark first, then on with the scene.
        assert!((nearest + 60.).abs() < 1., "{nearest}");
        assert!((feet.x - 300.).abs() < 1., "{feet}");
    }
}
