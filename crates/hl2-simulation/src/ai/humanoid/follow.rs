//! The player-follow state and schedule choice (SDK `CAI_FollowBehavior` with
//! the AIF_SIMPLE formation citizens use): follow-point tolerance 168,
//! walk tolerance 190 (run beyond), reselect after a target moves 60 units
//! on route. The behavior yields to combat and scripted states; path
//! failures accumulate toward the runtime's straggler removal.
use super::super::conditions::{COND_NEW_ENEMY, COND_SEE_ENEMY};
use super::super::schedule::{AiNpc, Context, Motor, TaskStatus};
use super::super::state::NpcState;
use serde::Serialize;

/// AIF_SIMPLE: within this range of the follow point the follower stands.
const FOLLOW_POINT_TOLERANCE: f32 = 168.;
/// AIF_SIMPLE: within this range of the target the follower walks, else runs.
const WALK_TOLERANCE: f32 = 190.;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Follow {
    pub authored: Option<Directive>,
    /// m_flTimeJoinedPlayerSquad; 0 for follow-only (`SF_CITIZEN_FOLLOW`) citizens.
    pub joined_at: f64,
    /// Whether the citizen has ever been in the player squad (m_bWasInPlayerSquad).
    pub was_in_squad: bool,
    /// m_flTimeLastCloseToPlayer (last evaluation within 240 units 2D); 0 = never.
    pub last_close_at: f64,
    /// GetNumFailedFollowAttempts: failed follow paths since the last success.
    pub failed_attempts: u32,
    /// GetTimeFailFollowStarted: when the current failure run began.
    pub fail_started_at: Option<f64>,
    /// The `neverleaveplayersquad` keyvalue.
    pub never_leave: bool,
    /// `SF_CITIZEN_FOLLOW`: follows the player without squad membership.
    /// Every citizen carries this state (the autosquad recency timers live
    /// here); the runtime only aims the behavior at members and SF followers.
    pub sf_follow: bool,
    pub not_commandable: bool,
    pub medic: bool,
    #[serde(skip)]
    pub route_target: Option<glam::Vec3>,
    /// The current `impulse 50` move order (SDK command goal); while set the
    /// citizen moves to it instead of following the player.
    #[serde(skip)]
    pub command_goal: Option<glam::Vec3>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Directive {
    pub goal: usize,
    pub phase: &'static str,
    pub target: glam::Vec3,
    pub tolerance: f32,
    pub walk: f32,
}

impl Follow {
    pub(crate) fn destination(&self) -> Option<glam::Vec3> {
        self.command_goal
            .or_else(|| self.authored.map(|d| d.target))
    }
    fn running(&self, distance: f32) -> bool {
        self.command_goal.is_some() || distance > self.authored.map_or(WALK_TOLERANCE, |d| d.walk)
    }

    /// CAI_FollowBehavior::CanSelectSchedule as citizens gate it
    /// (ShouldDeferToFollowBehavior): not in combat, no enemy in hand.
    pub fn can_select(&self, npc: &AiNpc, ctx: &Context) -> bool {
        ctx.target.is_some()
            && !matches!(
                npc.state,
                NpcState::Combat | NpcState::Script | NpcState::Dead | NpcState::Prone
            )
            && !npc.conditions.has(COND_SEE_ENEMY)
            && !npc.conditions.has(COND_NEW_ENEMY)
    }

    /// The follow schedule for this think: stand and face the player inside
    /// the tolerance (clearing the failure run), else walk/run to the point.
    pub fn select(&mut self, npc: &AiNpc, ctx: &Context) -> Option<String> {
        if !self.can_select(npc, ctx) {
            return None;
        }
        // Reaching a command point leaves the member stationed until recalled
        // (CNPC_Citizen::UpdateFollowCommandPoint).
        let target = self.command_goal.or(ctx.target)?;
        self.route_target = Some(target);
        let dist = target.distance(ctx.origin);
        if dist <= self.tolerance() {
            self.failed_attempts = 0;
            self.fail_started_at = None;
            Some("SCHED_FOLLOWER_STAND".into())
        } else if !self.running(dist) {
            Some("SCHED_FOLLOWER_WALK".into())
        } else {
            Some("SCHED_FOLLOWER_RUN".into())
        }
    }

    fn tolerance(&self) -> f32 {
        if self.command_goal.is_some() {
            // AIF_COMMANDER slot, approximately one human hull radius.
            13. * 1.415
        } else {
            self.authored
                .map_or(FOLLOW_POINT_TOLERANCE, |d| d.tolerance)
        }
    }

    /// Let the scheduler reselect on arrival or target movement instead of
    /// continuing the old route or waiting the full five-second idle task.
    pub(super) fn task(
        &self,
        run: bool,
        task: &str,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        let target = self.command_goal.or(ctx.target)?;
        let close = target.distance(ctx.origin) <= self.tolerance();
        match (run, task) {
            (false, "TASK_GET_PATH_TO_TARGET") => {
                let running = self.running(target.distance(ctx.origin));
                Some(if motor.path_to(target, running) {
                    TaskStatus::Complete
                } else {
                    TaskStatus::Failed
                })
            }
            (true, "TASK_WAIT") if !close => Some(TaskStatus::Complete),
            (true, "TASK_WAIT_FOR_MOVEMENT")
                if close || self.route_target.is_some_and(|p| p.distance(target) > 60.) =>
            {
                Some(TaskStatus::Complete)
            }
            _ => None,
        }
    }

    /// A failed follow move (the runtime's straggler-removal input).
    pub fn note_failure(&mut self, now: f64) {
        if self.command_goal.take().is_some() {
            // OnMoveToCommandGoalFailed resumes following the player.
            return;
        }
        self.failed_attempts += 1;
        if self.fail_started_at.is_none() {
            self.fail_started_at = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::schedule::AiNpc;

    fn npc() -> AiNpc {
        let mut npc = AiNpc::new(1);
        npc.state = NpcState::Idle;
        npc
    }

    fn ctx(origin: glam::Vec3, target: Option<glam::Vec3>) -> Context {
        Context {
            origin,
            target,
            ..Default::default()
        }
    }

    #[test]
    fn follow_selects_run_walk_stand_by_distance() {
        let mut follow = Follow::default();
        let at = ctx(glam::Vec3::ZERO, Some(glam::Vec3::X * 500.));
        assert_eq!(
            follow.select(&npc(), &at).as_deref(),
            Some("SCHED_FOLLOWER_RUN")
        );
        let near = ctx(glam::Vec3::ZERO, Some(glam::Vec3::X * 180.));
        assert_eq!(
            follow.select(&npc(), &near).as_deref(),
            Some("SCHED_FOLLOWER_WALK")
        );
        follow.note_failure(1.0);
        let close = ctx(glam::Vec3::ZERO, Some(glam::Vec3::X * 100.));
        assert_eq!(
            follow.select(&npc(), &close).as_deref(),
            Some("SCHED_FOLLOWER_STAND")
        );
        assert_eq!(follow.failed_attempts, 0, "standing clears the failure run");
    }

    #[test]
    fn arrival_holds_the_command_point_and_a_failed_order_releases_it() {
        let point = Some(glam::Vec3::X * 500.);
        let mut follow = Follow {
            command_goal: point,
            ..Default::default()
        };
        let at = ctx(glam::Vec3::X * 490., point);
        assert_eq!(
            follow.select(&npc(), &at).as_deref(),
            Some("SCHED_FOLLOWER_STAND")
        );
        assert_eq!(follow.command_goal, point);
        follow.note_failure(5.);
        assert_eq!(follow.command_goal, None);
        assert_eq!(follow.failed_attempts, 0);
    }

    #[test]
    fn follow_reselects_when_the_target_moves_or_is_reached() {
        let mut motor = crate::ai::schedule::tests::FakeMotor::default();
        let mut follow = Follow::default();
        let mut at = ctx(glam::Vec3::ZERO, Some(glam::Vec3::X * 500.));
        follow.select(&npc(), &at);
        let mut check = |at: &Context| follow.task(true, "TASK_WAIT_FOR_MOVEMENT", at, &mut motor);
        assert_eq!(check(&at), None);
        at.target = Some(glam::Vec3::X * 600.);
        assert_eq!(check(&at), Some(TaskStatus::Complete));
        at.origin = glam::Vec3::X * 450.;
        at.target = Some(glam::Vec3::X * 500.);
        assert_eq!(check(&at), Some(TaskStatus::Complete));
    }

    #[test]
    fn follow_yields_to_combat_and_missing_target() {
        let mut follow = Follow::default();
        let mut fighting = npc();
        fighting.state = NpcState::Combat;
        let at = ctx(glam::Vec3::ZERO, Some(glam::Vec3::X * 500.));
        assert_eq!(follow.select(&fighting, &at), None);
        let mut seeing = npc();
        seeing.conditions.set(COND_SEE_ENEMY);
        assert_eq!(follow.select(&seeing, &at), None);
        let none = ctx(glam::Vec3::ZERO, None);
        assert_eq!(follow.select(&npc(), &none), None);
    }
}
