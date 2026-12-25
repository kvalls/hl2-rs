//! Which goal moves an actor. The SDK's NPC has one navigator: a SetGoal that finds no route
//! leaves it free, so the next scene's or script's walk goes ahead (Source SDK
//! `game/server/baseflex.cpp` ProcessMoveToSceneEvent).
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
        if self.taken(key) {
            return Err(GoalBlockReason::ActorBusy);
        }
        Ok(())
    }

    /// Whether another goal than `key` holds its actor.
    pub(super) fn taken(&self, key: GoalKey) -> bool {
        let passes = |goal: &Goal| {
            matches!(goal.state, GoalState::Arrived | GoalState::Canceled)
                || (key.scene != AI_SCENE && waits(&goal.state))
        };
        let mut goals = self.goals.iter();
        goals.any(|(other, goal)| other.actor == key.actor && *other != key && !passes(goal))
    }

    /// The admitted request takes the actor: the goals it passed no longer look for a route,
    /// which would pull the actor back. Those that wait their turn (`waiting`) still get it.
    pub(super) fn supersede(&mut self, key: GoalKey) {
        for (other, goal) in &mut self.goals {
            let busy = GoalState::Blocked(GoalBlockReason::ActorBusy);
            if other.actor == key.actor && *other != key && waits(&goal.state) && goal.state != busy
            {
                goal.state = busy;
                goal.superseded = true;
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
}
