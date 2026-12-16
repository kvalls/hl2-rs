//! The player-follow state and schedule choice (SDK `CAI_FollowBehavior` with
//! the AIF_SIMPLE formation citizens use): follow-point tolerance 168,
//! walk tolerance 190 (run beyond), target-move reset deferred to schedule
//! re-selection. The behavior yields to combat and scripted states; path
//! failures accumulate toward the runtime's straggler removal.
use super::super::conditions::{COND_NEW_ENEMY, COND_SEE_ENEMY};
use super::super::schedule::{AiNpc, Context};
use super::super::state::NpcState;
use serde::Serialize;

/// AIF_SIMPLE: within this range of the follow point the follower stands.
const FOLLOW_POINT_TOLERANCE: f32 = 168.;
/// AIF_SIMPLE: within this range of the target the follower walks, else runs.
const WALK_TOLERANCE: f32 = 190.;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Follow {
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
    /// The current `impulse 50` move order (SDK command goal); while set the
    /// citizen moves to it instead of following the player.
    #[serde(skip)]
    pub command_goal: Option<glam::Vec3>,
}

impl Follow {
    /// CAI_FollowBehavior::CanSelectSchedule as citizens gate it
    /// (ShouldDeferToFollowBehavior): not in combat, no enemy in hand.
    pub fn can_select(&self, npc: &AiNpc, ctx: &Context) -> bool {
        ctx.target.is_some()
            && !matches!(
                npc.state,
                NpcState::Combat | NpcState::Script | NpcState::Dead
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
        if let Some(goal) = self.command_goal {
            // Move order: walk/run to the goal, clear it on arrival (the SDK
            // clears the command goal when the citizen reaches it).
            let dist = (goal.truncate() - ctx.origin.truncate()).length();
            if dist <= 120. {
                self.command_goal = None;
                return Some("SCHED_FOLLOWER_STAND".into());
            }
            return Some(
                if dist <= WALK_TOLERANCE {
                    "SCHED_FOLLOWER_WALK"
                } else {
                    "SCHED_FOLLOWER_RUN"
                }
                .into(),
            );
        }
        let target = ctx.target?;
        let dist = (target.truncate() - ctx.origin.truncate()).length();
        if dist <= FOLLOW_POINT_TOLERANCE {
            self.failed_attempts = 0;
            self.fail_started_at = None;
            Some("SCHED_FOLLOWER_STAND".into())
        } else if dist <= WALK_TOLERANCE {
            Some("SCHED_FOLLOWER_WALK".into())
        } else {
            Some("SCHED_FOLLOWER_RUN".into())
        }
    }

    /// A failed follow move (the runtime's straggler-removal input).
    pub fn note_failure(&mut self, now: f64) {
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
