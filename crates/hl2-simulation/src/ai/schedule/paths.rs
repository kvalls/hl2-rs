//! The generic path tasks: to the enemy, to a line of sight and to cover.
use super::{AiNpc, Context, Motor, MoveStatus, TaskStatus};
use crate::ai::conditions::{COND_HAVE_ENEMY_LOS, COND_SEE_ENEMY};
use crate::npc::Tolerance;
use glam::Vec3;
use TaskStatus::{Complete, Failed};

/// To a place, if there is one and a way to it.
pub(super) fn to(place: Option<Vec3>, run: bool, motor: &mut dyn Motor) -> TaskStatus {
    match place {
        Some(place) if motor.path_to(place, run) => Complete,
        _ => Failed,
    }
}

pub(super) fn cover(task: &str, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
    // FindCoverFromEnemy -> FindCoverPos(enemy origin, enemy eye, 0,
    // CoverRadius 1024) (self when there is no enemy; FROM_ORIGIN: from the
    // NPC's own origin and eye). FindLateralCover is not modeled.
    let (threat, eye) = match (task, ctx.enemy) {
        ("TASK_FIND_COVER_FROM_ENEMY", Some((_, p))) => {
            (p, ctx.enemy_eye.unwrap_or(p + Vec3::Z * 64.))
        }
        _ => (ctx.origin, ctx.origin + Vec3::Z * 64.),
    };
    match motor.find_cover(threat, eye, 0., 1024.) {
        Some(goal) if motor.path_to(goal, true) => {
            // m_flMoveWaitFinished = now + flTaskData.
            Complete
        }
        _ => Failed,
    }
}

/// TASK_FIND_BACKAWAY_FROM_SAVEPOSITION: FindBackAwayPos(m_vSavePosition) and a run goal
/// there; no enemy (FAIL_NO_ENEMY), no place (FAIL_NO_BACKAWAY_NODE) or no route
/// (FAIL_NO_ROUTE) fails the task.
pub(super) fn backaway(threat: Option<Vec3>, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
    let (Some(_), Some(threat)) = (ctx.enemy, threat) else {
        return Failed;
    };
    match motor.find_backaway(threat) {
        Some(goal) if motor.path_to(goal, true) => Complete,
        _ => Failed,
    }
}

/// TASK_MOVE_AWAY_PATH: out of the way, else to cover from where the NPC stands. Without an enemy
/// it keeps facing as it does (CNPC_PlayerCompanion::RunTask). An ally would turn to a pushing
/// player first (CAI_PlayerAlly::StartTask), but SetSchedule has cleared COND_PLAYER_PUSHING by
/// now.
pub(super) fn move_away(distance: f32, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
    let spot = ctx.player.and_then(|player| motor.step_aside(player));
    if !spot.is_some_and(|spot| motor.path_to(spot, true)) {
        let eye = ctx.origin + Vec3::Z * 64.;
        let away = motor.find_move_away(distance);
        let goal = away.or_else(|| motor.find_cover(ctx.origin, eye, 0., 1024.));
        if !goal.is_some_and(|goal| motor.path_to(goal, true)) {
            return Failed;
        }
    }
    if ctx.enemy.is_none() {
        motor.hold_facing();
    }
    Complete
}

pub(super) fn cover_from_sound(ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
    // FindCoverPos(sound react origin, same, MIN(volume, 120), 1024).
    match ctx.best_sound {
        Some(sound) => {
            let min = ctx.best_sound_volume.min(120.);
            match motor.find_cover(sound, sound, min, 1024.) {
                Some(goal) if motor.path_to(goal, true) => Complete,
                _ => Failed,
            }
        }
        None => Failed,
    }
}

impl AiNpc {
    /// TASK_GET_PATH_TO_ENEMY_LOS and _LKP_LOS: both to where the enemy really is (the SDK's test
    /// for the last known position names another task). FindLos from his origin and eye, within the
    /// weapon's range (2000 without one) capped by m_flDistTooFar. The NPC's own place will do
    /// only if it sees him, or just as the schedule begins.
    pub(super) fn path_to_line_of_fire(
        &mut self,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        let Some((_, origin)) = ctx.enemy else {
            return Failed;
        };
        let (min, max) = ctx.weapon_range.or(ctx.innate_range).unwrap_or((0., 2000.));
        let max = max.min(if ctx.dist_too_far > 0. {
            ctx.dist_too_far
        } else {
            1024.
        });
        let eye = ctx.enemy_eye.unwrap_or(origin + Vec3::Z * 64.);
        let sees = [COND_SEE_ENEMY, COND_HAVE_ENEMY_LOS];
        let here = self.schedule_begins || sees.iter().any(|&c| self.conditions.has(c));
        match motor.find_los((origin, eye), (min, max), here) {
            Some(goal) if motor.path_to(goal, true) => Complete,
            _ => Failed,
        }
    }
    /// An aiscripted_schedule's walk: ScheduledMoveToGoalEntity with the script's activity.
    pub(super) fn path_to_script_goal(&mut self, motor: &mut dyn Motor) -> TaskStatus {
        let Some((goal, run)) = self.script_goal.take() else {
            return TaskStatus::Failed;
        };
        if !motor.path_to(goal, run) {
            return TaskStatus::Failed;
        }
        let activity = if run { "ACT_RUN" } else { "ACT_WALK" };
        self.activity = activity.into();
        motor.set_movement_activity(activity);
        TaskStatus::Complete
    }
    /// TASK_GET_PATH_TO_ENEMY: unreachable fails at once; a failed path request
    /// remembers the enemy as unreachable (RememberUnreachable).
    pub(super) fn path_to_enemy(&mut self, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
        let Some((enemy, position)) = ctx.enemy else {
            return TaskStatus::Failed;
        };
        if self.is_unreachable(enemy, position, ctx.now) {
            return TaskStatus::Failed;
        }
        motor.set_tolerance(Tolerance::Enemy(self.path_tolerance));
        if motor.path_to(position, true) {
            self.enemy_goal = Some(position);
            TaskStatus::Complete
        } else {
            self.remember_unreachable(enemy, position, ctx.now);
            TaskStatus::Failed
        }
    }
    /// TASK_GET_PATH_TO_ENEMY_LKP: the same to the enemy's last known position.
    pub(super) fn path_to_enemy_lkp(&mut self, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
        let Some((enemy, position)) = ctx.enemy else {
            return TaskStatus::Failed;
        };
        if self.is_unreachable(enemy, position, ctx.now) {
            return TaskStatus::Failed;
        }
        if motor.path_to(ctx.enemy_lkp.unwrap_or(position), true) {
            TaskStatus::Complete
        } else {
            self.remember_unreachable(enemy, position, ctx.now);
            TaskStatus::Failed
        }
    }
    /// CAI_BaseNPC::UpdateEnemyPos while following a chase path: when the enemy's last
    /// known position strays from the goal by more than GetGoalRepathTolerance (120,
    /// scaled down by the seconds to reach it, x1.2 for non-player targets), refind the
    /// path (at most every 0.1 s). None: nothing to do; Some(false): no route. The
    /// smoothed-velocity term uses the metrocop run speed (we keep no NPC velocity).
    pub(super) fn repath_to_enemy(&mut self, ctx: &Context, motor: &mut dyn Motor) -> Option<bool> {
        const RUN_SPEED: f32 = 190.;
        let goal = self.enemy_goal?;
        let (enemy, lkp) = ctx.enemy?;
        if ctx.now < self.enemy_repath_at
            || matches!(motor.movement(), MoveStatus::Arrived | MoveStatus::Idle)
        {
            return None;
        }
        let seconds = (ctx.origin - lkp).length() / RUN_SPEED;
        let mut tolerance = (120. * seconds).clamp(0., 120.);
        if enemy != crate::ai::metropolice::PLAYER {
            tolerance *= 1.2;
        }
        if goal.distance(lkp) <= tolerance {
            return None;
        }
        self.enemy_repath_at = ctx.now + 0.1;
        motor.set_tolerance(Tolerance::Enemy(self.path_tolerance));
        if !motor.path_to(lkp, true) {
            return Some(false);
        }
        self.enemy_goal = Some(lkp);
        Some(true)
    }
}
