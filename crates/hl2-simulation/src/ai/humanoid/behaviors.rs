//! The behaviors a humanoid hosts: selection and task dispatch to the running one.
use super::Humanoid;
use crate::ai::conditions::{Conditions, COND_HEAR_DANGER};
use crate::ai::schedule::{
    base_select_schedule, AiNpc, Behavior, Context, Motor, TaskArg, TaskStatus,
};
use crate::ai::standoff;

impl Humanoid {
    /// BehaviorSelectSchedule in CreateBehaviors' order: the actbusy behavior, the assault, then
    /// the standoff behavior (their base selection is CAI_BaseNPC's).
    pub(super) fn behavior_select(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        if let Some(schedule) = self.busy_or_assault(npc, ctx) {
            standoff::make_way(&mut self.standoff, npc);
            return Some(schedule);
        }
        let schedule = standoff::turn(&mut self.standoff, npc, ctx.now)?;
        Some(schedule.map_or_else(|| base_select_schedule(npc, ctx, self.armed), String::from))
    }
    fn busy_or_assault(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        let base = (self.actbusy.can_select(npc, ctx.now))
            .then(|| base_select_schedule(npc, ctx, self.armed));
        if let Some(schedule) = self.actbusy.turn(npc, ctx, base.as_deref()) {
            return Some(schedule);
        }
        let assault = self.assault.as_mut()?;
        if !assault.can_select(npc, ctx) {
            return None;
        }
        self.running_assault = true;
        Some(
            assault
                .select(npc, ctx)
                .map(String::from)
                .unwrap_or_else(|| base_select_schedule(npc, ctx, self.armed)),
        )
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
    /// The actbusy behavior's BuildScheduleTestBits while it is the current one.
    pub(super) fn busy_interrupts(&self, npc: &AiNpc) -> Conditions {
        let running = self.actbusy.running;
        let interrupts = running.then(|| self.actbusy.custom_interrupts(npc));
        interrupts.unwrap_or_default()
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
        let assault = self.assault.as_mut().filter(|_| running)?;
        if run {
            assault.run_task(npc, task, arg, ctx, motor)
        } else {
            assault.start_task(npc, task, arg, ctx, motor)
        }
    }
}
