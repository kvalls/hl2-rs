//! Busies an NPC teleports to (SCHED_ACTBUSY_TELEPORT_TO_BUSY): the hint's activity ends in
//! " teleport", or ForceNPCToActBusy carried the "teleport" token. Such hints stand inside the
//! furniture they belong to, where no route ends, so the schedule has no path tasks.
use super::ActBusy;
use crate::ai::schedule::{Motor, TaskStatus};

pub(super) const SCHEDULE: (&str, &str) = (
    "SCHED_ACTBUSY_TELEPORT_TO_BUSY",
    "Tasks TASK_ACTBUSY_TELEPORT_TO_BUSY 0 TASK_ACTBUSY_PLAY_ENTRY 0 \
     TASK_SET_SCHEDULE SCHEDULE:SCHED_ACTBUSY_BUSY Interrupts COND_PROVOKED",
);

/// A hint's activity or sequence name and whether it asks for a teleport: what follows the
/// first space (SelectScheduleWhileNotBusy compares its first eight letters).
pub(super) fn split_activity(text: &str) -> (&str, bool) {
    match text.trim().split_once(' ') {
        Some((name, rest)) => (name, rest.starts_with("teleport")),
        None => (text.trim(), false),
    }
}

impl ActBusy {
    /// The schedule that brings the NPC to the hint it just took.
    pub(super) fn approach(&mut self) -> &'static str {
        self.moving_to_busy = true;
        self.teleport |= self.hint.as_ref().is_some_and(|hint| hint.teleport);
        if self.teleport {
            SCHEDULE.0
        } else {
            "SCHED_ACTBUSY_START_BUSYING"
        }
    }
    /// TASK_ACTBUSY_TELEPORT_TO_BUSY: onto the hint, facing along it. The entry and busy tasks
    /// of this think still see where it started, so the walk's distance check ends here.
    pub(super) fn start_teleport_task(&mut self, motor: &mut dyn Motor) -> TaskStatus {
        let Some(hint) = &self.hint else {
            return TaskStatus::Failed;
        };
        motor.teleport(hint.origin, hint.yaw);
        self.moving_to_busy = false;
        TaskStatus::Complete
    }
}

#[cfg(test)]
mod tests {
    use super::super::{find_busy_anim, named_hint, BusyAnim, HintCandidate};
    use super::*;
    use crate::ai::schedule::tests::FakeMotor;
    use crate::ai::schedule::{AiNpc, Behavior, Context, TaskArg};
    use glam::Vec3;

    fn couch() -> Vec<BusyAnim> {
        vec![BusyAnim {
            name: "d1_t03_sit_couch".into(),
            sequence: "d1_t03_sit_couch".into(),
            ..Default::default()
        }]
    }
    fn hint(activity: &str) -> HintCandidate {
        HintCandidate {
            entity: 907,
            origin: Vec3::new(-4088., -4837., 256.),
            yaw: 150.,
            hint_type: super::super::HINT_WORLD_WORK_POSITION,
            group: String::new(),
            activity: activity.into(),
            disabled: false,
            min_state: 1,
            max_state: 3,
        }
    }
    fn forced(activity: &str, teleport: bool) -> (ActBusy, AiNpc, Context) {
        let mut npc = AiNpc::new(282);
        let mut busy = ActBusy::default();
        busy.force(Some(475), 512., Some(0.), false, &mut npc, 1.);
        busy.teleport = teleport;
        busy.candidate = named_hint(&[hint(activity)], &couch(), 907);
        let ctx = Context {
            now: 1.1,
            origin: Vec3::new(-4120., -4869., 257.),
            ..Default::default()
        };
        (busy, npc, ctx)
    }

    #[test]
    fn a_hint_activity_splits_at_its_first_space() {
        assert_eq!(split_activity("LineIdle01"), ("LineIdle01", false));
        assert_eq!(
            split_activity("d1_t03_Sit_couch teleport"),
            ("d1_t03_Sit_couch", true)
        );
        assert_eq!(
            split_activity(" LeanWall_Left_B teleport "),
            ("LeanWall_Left_B", true)
        );
        assert_eq!(split_activity("Idle_Alert nearest"), ("Idle_Alert", false));
        assert!(find_busy_anim(&couch(), "d1_t03_Sit_couch teleport").is_some());
    }

    #[test]
    fn a_teleport_hint_or_token_busies_without_a_route() {
        // d1_trainstation_03's couch: a hint with the suffix, then the input's token alone.
        for (activity, token) in [
            ("d1_t03_Sit_couch teleport", false),
            ("d1_t03_Sit_couch", true),
        ] {
            let (mut busy, mut npc, ctx) = forced(activity, token);
            let mut motor = FakeMotor {
                no_route: true,
                ..Default::default()
            };
            assert_eq!(
                busy.select(&mut npc, &ctx, "SCHED_IDLE_STAND"),
                Some("SCHED_ACTBUSY_TELEPORT_TO_BUSY")
            );
            for task in [
                "TASK_ACTBUSY_TELEPORT_TO_BUSY",
                "TASK_ACTBUSY_PLAY_ENTRY",
                "TASK_ACTBUSY_PLAY_BUSY_ANIM",
            ] {
                let status =
                    busy.start_task(&mut npc, task, &TaskArg::Number(0.), &ctx, &mut motor);
                assert_ne!(status, Some(TaskStatus::Failed), "{task}");
            }
            assert_eq!(
                motor.teleported,
                Some((Vec3::new(-4088., -4837., 256.), 150.))
            );
            assert_eq!(motor.path_requests, 0);
            assert!(busy.busy && !busy.teleport && !busy.forced);
            assert_eq!(busy.outputs, vec!["OnNPCStartedBusy"]);
            assert_eq!(motor.activity, "d1_t03_sit_couch");
        }
    }

    #[test]
    fn a_plain_hint_is_still_walked_to() {
        let (mut busy, mut npc, ctx) = forced("d1_t03_Sit_couch", false);
        assert_eq!(
            busy.select(&mut npc, &ctx, "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_START_BUSYING")
        );
        // StopBusying drops the request to teleport with the rest of the forced busy.
        busy.teleport = true;
        busy.stop_busying(&mut npc, 2.);
        assert!(!busy.teleport);
    }
}
