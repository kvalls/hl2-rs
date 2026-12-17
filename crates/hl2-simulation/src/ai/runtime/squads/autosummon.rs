//! Transient citizen move orders (Source SDK CNPC_Citizen::ShouldAutoSummon).
use super::{
    AiRuntime, NpcState, PhysicsSight, PlayerState, Scene, SightWorld, PLAYER, PLAYER_SQUAD_NAME,
};
use crate::ai::relationships::Class;
use crate::npc::{Controller, GoalState};
use modkit_core::World;

// player_squad_autosummon_* defaults. Distances are in Source units.
pub(super) const GRACE: f64 = 5.;
const RECENT_COMBAT: f64 = 8.;
const MOVE: f32 = 20. * 12.;
const NEAR: f32 = 10. * 12.;

impl AiRuntime {
    pub(super) fn should_autosummon(
        &mut self,
        rep: usize,
        scene: &Scene,
        controller: &Controller,
        sight: &PhysicsSight<'_>,
        player: PlayerState,
    ) -> bool {
        let Some(goal) = self.command_goal_of(rep) else {
            return false;
        };
        let anchor = self.commander.anchor;
        let moved = player.feet.distance(anchor);
        let actor = &self.actors[&rep];
        // A long approach must not consume the time allowed at the destination
        // (SDK IsCommandMoving: the follow behavior is still moving to its target,
        // walking or running, repathing included).
        if moved < 10. * MOVE
            && scene.states[rep].origin.distance(goal) > NEAR
            && matches!(
                actor.npc.schedule.as_deref(),
                Some("SCHED_FOLLOWER_RUN" | "SCHED_FOLLOWER_WALK")
            )
            && matches!(
                actor.goal.and_then(|key| controller.status(key)),
                Some(GoalState::Moving | GoalState::Blocked(_))
            )
        {
            self.commander.recall_after = scene.time + GRACE;
            return false;
        }
        let elapsed = scene.time - self.commander.recall_after;
        if elapsed < 0. {
            return false;
        }
        // SDK: beyond ten tolerances the extreme branch clears bTestEnemies —
        // but only inside the first 2x grace. Past that, the long-time branch
        // has already set bSetFollow, the extreme branch is guarded off, and
        // the enemy test still applies.
        if moved >= 10. * MOVE && elapsed <= 2. * GRACE {
            return true;
        }
        if elapsed <= 2. * GRACE && moved <= 2. * MOVE {
            let reached =
                moved > 24. && player.feet.distance(goal) < NEAR && anchor.distance(goal) > NEAR;
            if !reached && moved <= MOVE {
                return false;
            }
            let eye = player.eye();
            let visible = sight.visible(eye, goal + (eye - player.feet), &[]);
            let recall = if visible { reached } else { moved > MOVE };
            if !recall {
                return false;
            }
        }
        !self.squad_under_fire(sight.world, scene)
    }

    fn squad_under_fire(&self, world: &World, scene: &Scene) -> bool {
        let precriminal = scene.globals.is_on("gordon_precriminal");
        self.actors.iter().any(|(&id, actor)| {
            let Some(target) = actor.npc.enemy else {
                return false;
            };
            let state = &scene.states[id];
            if actor.squad.as_deref() == Some(PLAYER_SQUAD_NAME)
                || !state.visible
                || state.killed
                || actor.npc.state == NpcState::Dead
            {
                return false;
            }
            let seen = actor.npc.enemies.last_time_seen(Some(target));
            if (seen < 0. || scene.time - seen > RECENT_COMBAT)
                && self.npc_class(world, id, precriminal) != Class::Protosniper
            {
                return false;
            }
            target == PLAYER
                || self.actors.get(&target).is_some_and(|ally| {
                    !scene.states[target].killed
                        && (ally.squad.as_deref() == Some(PLAYER_SQUAD_NAME)
                            || self.npc_class(world, target, precriminal) == Class::PlayerAllyVital)
                })
        })
    }
}
