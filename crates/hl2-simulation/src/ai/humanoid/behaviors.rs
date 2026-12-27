//! The behaviors a humanoid hosts: selection and task dispatch to the running one.
use super::{Humanoid, Kind};
use crate::ai::conditions::{Conditions, COND_HEAR_DANGER};
use crate::ai::schedule::{
    base_select_schedule, AiNpc, Behavior, Context, Motor, TaskArg, TaskStatus,
};
use crate::ai::standoff;

impl Humanoid {
    /// CNPC_PlayerCompanion: he is on the player's side.
    pub fn ally(&self) -> bool {
        matches!(self.kind, Kind::Companion { .. })
    }
    /// BehaviorSelectSchedule in CreateBehaviors' order: the actbusy behavior, the assault, the
    /// standoff, the follow behavior, then the mounted guns (their base selection is
    /// CAI_BaseNPC's).
    pub(super) fn behavior_select(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        if let Some(schedule) = self.busy_or_assault(npc, ctx) {
            standoff::make_way(&mut self.standoff, npc);
            return Some(schedule);
        }
        let schedule = match standoff::turn(&mut self.standoff, npc, ctx.now) {
            Some(schedule) => {
                self.gunner.stop(ctx.now);
                // Only cops have words for it.
                self.standoff.as_mut()?.sentences.clear();
                schedule
            }
            None => {
                let follow = self.follow.as_mut();
                if let Some(schedule) = follow.and_then(|follow| follow.select(npc, ctx)) {
                    self.running_follow = true;
                    self.gunner.stop(ctx.now);
                    return Some(schedule);
                }
                self.gunner.turn(npc, ctx)?
            }
        };
        Some(schedule.map_or_else(|| base_select_schedule(npc, ctx, self.armed), String::from))
    }
    fn busy_or_assault(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        let base = (self.actbusy.can_select(npc, ctx.now))
            .then(|| base_select_schedule(npc, ctx, self.armed));
        if let Some(schedule) = self.actbusy.turn(npc, ctx, base.as_deref()) {
            return Some(schedule);
        }
        let assault = self.assault.as_mut();
        let assault = assault.and_then(|a| a.can_select(npc, ctx).then_some(a));
        self.running_assault = assault.is_some();
        let schedule = assault?.select(npc, ctx);
        let base = || base_select_schedule(npc, ctx, self.armed);
        Some(schedule.map_or_else(base, String::from))
    }
    /// CNPC_PlayerCompanion::SelectSchedule's first rule: a busy NPC whose hull is inside its
    /// furniture gets up (the exit animation) before it does anything else; danger ends the
    /// busy at once.
    pub(super) fn leave_furniture(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        if !std::mem::take(&mut self.actbusy.stuck) {
            return None;
        }
        if npc.conditions.has(COND_HEAR_DANGER) {
            self.actbusy.stop_busying(npc, ctx.now);
        }
        let base = base_select_schedule(npc, ctx, self.armed);
        self.actbusy.turn(npc, ctx, Some(&base))
    }
    /// The BuildScheduleTestBits of the actbusy behavior while it is the current one, and of the
    /// mounted guns.
    pub(super) fn busy_interrupts(&self, npc: &AiNpc) -> Conditions {
        let running = self.actbusy.running;
        let interrupts = running.then(|| self.actbusy.custom_interrupts(npc));
        interrupts
            .unwrap_or_default()
            .union(self.gunner.custom_interrupts(npc))
    }
    /// The running behavior's RunTask (`run`) or StartTask.
    pub(super) fn behavior_task(
        &mut self,
        run: bool,
        npc: &mut AiNpc,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        if let Some(status) = self.train_task(run, task, motor) {
            return Some(status);
        }
        if let Some(status) = super::combine::signal_task(run, npc, (task, arg), ctx, motor) {
            return Some(status);
        }
        if self.running_follow
            && npc
                .schedule
                .as_deref()
                .is_some_and(|s| s.starts_with("SCHED_FOLLOWER_"))
        {
            return self.follow.as_ref()?.task(run, task, ctx, motor);
        }
        if self.actbusy.running {
            return if run {
                self.actbusy.run_task(npc, task, arg, ctx, motor)
            } else {
                self.actbusy.start_task(npc, task, arg, ctx, motor)
            };
        }
        if let Some(standoff) = standoff::running(&mut self.standoff) {
            return if run {
                None
            } else {
                standoff.start_task(npc, task, ctx, motor)
            };
        }
        let running = self.running_assault;
        match self.assault.as_mut().filter(|_| running) {
            Some(assault) if run => assault.run_task(npc, task, arg, ctx, motor),
            Some(assault) => assault.start_task(npc, task, arg, ctx, motor),
            None if run => self.gunner.run_task(npc, task, ctx, motor),
            None => self.gunner.start_task(npc, (task, arg), ctx, motor),
        }
    }
}
