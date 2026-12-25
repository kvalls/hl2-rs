//! What a script keeps from interrupting an NPC's schedule (Source SDK server/ai_basenpc.cpp
//! SetScriptedScheduleIgnoreConditions; m_InverseIgnoreConditions in ai_basenpc_schedule.cpp).

use super::super::conditions::{
    Conditions, COND_CAN_MELEE_ATTACK1, COND_CAN_MELEE_ATTACK2, COND_CAN_RANGE_ATTACK1,
    COND_CAN_RANGE_ATTACK2, COND_ENEMY_DEAD, COND_HEAR_BULLET_IMPACT, COND_HEAR_COMBAT,
    COND_HEAR_DANGER, COND_HEAR_PHYSICS_DANGER, COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE,
    COND_NEW_ENEMY, COND_PROVOKED, COND_RECEIVED_ORDERS, COND_SCHEDULE_DONE, COND_SEE_ENEMY,
    COND_SEE_FEAR, COND_SMELL, COND_TASK_FAILED,
};
use super::AiNpc;

/// Interruptability_t: a script's `interruptability` keyvalue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interruptability {
    #[default]
    General,
    DamageOrDeath,
    Death,
}

impl Interruptability {
    pub fn new(value: i32) -> Self {
        match value {
            i32::MIN..=0 => Self::General,
            1 => Self::DamageOrDeath,
            _ => Self::Death,
        }
    }
    /// The conditions an NPC does not notice while the script's schedule runs.
    fn ignored(self) -> Conditions {
        let general = Conditions::of(&[
            COND_CAN_MELEE_ATTACK1,
            COND_CAN_MELEE_ATTACK2,
            COND_CAN_RANGE_ATTACK1,
            COND_CAN_RANGE_ATTACK2,
            COND_ENEMY_DEAD,
            COND_HEAR_BULLET_IMPACT,
            COND_HEAR_COMBAT,
            COND_HEAR_DANGER,
            COND_HEAR_PHYSICS_DANGER,
            COND_NEW_ENEMY,
            COND_PROVOKED,
            COND_SEE_ENEMY,
            COND_SEE_FEAR,
            COND_SMELL,
        ]);
        let damage = [COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE, COND_RECEIVED_ORDERS];
        match self {
            Self::General => Conditions::default(),
            Self::DamageOrDeath => general,
            Self::Death => general.union(Conditions::of(&damage)),
        }
    }
}

/// The conditions the running schedule ignores, and those of this think it held back.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ignored {
    kinds: Conditions,
    held: Conditions,
}

impl AiNpc {
    /// For the schedule that was just set; the next one notices everything again.
    pub fn ignore_interrupts(&mut self, interrupt: Interruptability) {
        self.ignored.kinds = interrupt.ignored();
    }
    /// What GatherConditions leaves alone: a provocation, and how the last task ended when the
    /// think had no step left to act on it.
    pub(crate) fn unfinished_business(&self) -> Conditions {
        let kept = [COND_PROVOKED, COND_TASK_FAILED, COND_SCHEDULE_DONE];
        self.conditions.common(Conditions::of(&kept))
    }
    /// The end of GatherConditions: what the schedule ignores is not there.
    pub(super) fn hold_ignored(&mut self) {
        self.ignored.held = self.conditions.common(self.ignored.kinds);
        self.conditions = self.conditions.without(self.ignored.kinds);
    }
    /// A finished schedule's conditions are all there for the choice of the next one
    /// (m_ConditionsPreIgnore).
    pub(super) fn release_ignored(&mut self) {
        self.conditions = self.conditions.union(self.ignored.held);
        self.ignored = Ignored::default();
    }
}
