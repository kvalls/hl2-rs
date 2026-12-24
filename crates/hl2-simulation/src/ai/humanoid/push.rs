//! What a companion drops to step out of the player's way.
use super::super::{
    conditions::{Conditions, COND_HEAR_MOVE_AWAY, COND_PLAYER_PUSHING},
    schedule::AiNpc,
};

/// CNPC_PlayerCompanion::BuildScheduleTestBits: its own list, then the schedules that
/// COND_GIVE_WAY interrupts.
const GIVES_WAY: [&str; 17] = [
    "SCHED_HIDE_AND_RELOAD",
    "SCHED_RELOAD",
    "SCHED_STANDOFF",
    "SCHED_TAKE_COVER_FROM_ENEMY",
    "SCHED_COMBAT_FACE",
    "SCHED_ALERT_FACE",
    "SCHED_COMBAT_STAND",
    "SCHED_ALERT_FACE_BESTSOUND",
    "SCHED_FAIL",
    "SCHED_FAIL_NOSTOP",
    "SCHED_IDLE_STAND",
    "SCHED_ALERT_STAND",
    "SCHED_PATROL_RUN",
    "SCHED_IDLE_WANDER",
    "SCHED_PATROL_WALK",
    "SCHED_COMBAT_PATROL",
    "SCHED_WAIT_FOR_SPEAK_FINISH",
];

pub(super) fn interrupts(npc: &AiNpc) -> Conditions {
    let mut conditions = Conditions::default();
    let schedule = npc.schedule.as_deref().unwrap_or_default();
    if schedule == "SCHED_RANGE_ATTACK1" {
        conditions.set(COND_PLAYER_PUSHING);
    } else if GIVES_WAY.contains(&schedule) {
        conditions.set(COND_PLAYER_PUSHING);
        conditions.set(COND_HEAR_MOVE_AWAY);
    }
    conditions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::default_schedules::DEFAULT_SCHEDULES;

    #[test]
    fn every_schedule_that_gives_way_gives_way_to_the_player() {
        for (name, _, interrupts) in DEFAULT_SCHEDULES {
            if interrupts.contains(&"COND_GIVE_WAY") {
                assert!(GIVES_WAY.contains(name), "{name}");
            }
        }
        for name in GIVES_WAY {
            assert!(DEFAULT_SCHEDULES.iter().any(|s| s.0 == name), "{name}");
        }
    }
}
