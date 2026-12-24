//! Walks that a scene or script asks for while the actor still walks for another of its events
//! (Source SDK baseflex.cpp ProcessMoveToSceneEvent): they begin once the actor stands.

use super::{
    ActorPose, Controller, Goal, GoalBlockReason, GoalKey, GoalState, NpcCollisionWorld, AI_SCENE,
};
use crate::npc_probe::ActorHull;
use glam::Vec3;

/// The actor stands for two thinks between the walks (retail: Alyx on her way to
/// d1_trainstation_04's elevator, 0.21 s).
const STANDS: f32 = 0.2;

impl Controller {
    /// The ground moved the actor `by` this much; its walk goes on from there.
    pub(crate) fn carried(&mut self, actor: usize, by: Vec3) {
        for (_, goal) in self.goals.iter_mut().filter(|(key, _)| key.actor == actor) {
            goal.feet += by;
        }
    }

    /// Whether another goal than `key` has its actor.
    pub(super) fn taken(&self, key: GoalKey) -> bool {
        self.goals.iter().any(|(other, g)| {
            other.actor == key.actor
                && *other != key
                && !matches!(
                    g.state,
                    GoalState::Arrived
                        | GoalState::Canceled
                        | GoalState::Blocked(GoalBlockReason::ActorBusy)
                )
        })
    }

    /// Starts each actor's first waiting walk when its turn has come, and notes who walks.
    pub(super) fn begin_tick<W: NpcCollisionWorld>(
        &mut self,
        world: &W,
        poses: &[ActorPose],
        transients: &[ActorHull],
        dt: f32,
    ) {
        let waits = |(key, goal): (&GoalKey, &Goal)| {
            let busy = goal.state == GoalState::Blocked(GoalBlockReason::ActorBusy);
            (busy && key.scene != AI_SCENE).then_some(*key)
        };
        let waiting: Vec<GoalKey> = self.goals.iter().filter_map(waits).collect();
        for key in waiting {
            if self.taken(key) {
                continue;
            }
            let pose = poses.iter().find(|pose| pose.entity == key.actor);
            let goal = self.goals.get_mut(&key).expect("a waiting goal");
            goal.retry_time += dt;
            if let Some(pose) = pose.filter(|_| goal.retry_time >= STANDS) {
                let request = goal.request.clone();
                self.request(key, request, *pose, world, transients);
            }
        }
        self.note_walking();
    }
}
