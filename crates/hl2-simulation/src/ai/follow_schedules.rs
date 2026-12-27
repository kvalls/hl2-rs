//! CAI_FollowBehavior schedules (ai_behavior_follow.cpp): walk/run to the
//! follow point (`ctx.target`), or stand facing the follow target inside the
//! tolerance. The SDK's dedicated follow tasks are the generic path tasks
//! here; the data shape matches `default_schedules::ScheduleData`.
use super::default_schedules::ScheduleData;

pub const FOLLOW_SCHEDULES: &[ScheduleData] = &[
    (
        "SCHED_FOLLOWER_WALK",
        &[
            ("TASK_GET_PATH_TO_TARGET", "0"),
            ("TASK_WALK_PATH", "0"),
            ("TASK_WAIT_FOR_MOVEMENT", "0"),
        ],
        &[
            "COND_NEW_ENEMY",
            "COND_LIGHT_DAMAGE",
            "COND_HEAVY_DAMAGE",
            "COND_HEAR_DANGER",
            "COND_PROVOKED",
            "COND_PLAYER_PUSHING",
        ],
    ),
    (
        "SCHED_FOLLOWER_RUN",
        &[
            ("TASK_GET_PATH_TO_TARGET", "0"),
            ("TASK_RUN_PATH", "0"),
            ("TASK_WAIT_FOR_MOVEMENT", "0"),
        ],
        &[
            "COND_NEW_ENEMY",
            "COND_LIGHT_DAMAGE",
            "COND_HEAVY_DAMAGE",
            "COND_HEAR_DANGER",
            "COND_PROVOKED",
            "COND_PLAYER_PUSHING",
        ],
    ),
    (
        "SCHED_FOLLOWER_STAND",
        &[
            ("TASK_STOP_MOVING", "0"),
            ("TASK_SET_ACTIVITY", "ACTIVITY:ACT_IDLE"),
            ("TASK_FACE_TARGET", "0"),
            ("TASK_WAIT", "5"),
        ],
        &[
            "COND_NEW_ENEMY",
            "COND_LIGHT_DAMAGE",
            "COND_HEAVY_DAMAGE",
            "COND_HEAR_DANGER",
            "COND_PROVOKED",
            "COND_PLAYER_PUSHING",
        ],
    ),
];
