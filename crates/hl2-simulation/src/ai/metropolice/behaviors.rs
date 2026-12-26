//! The behaviors a cop hosts after his own (SDK npc_metropolice.cpp CreateBehaviors): the assault,
//! the standoff, then the mounted guns.

use super::{default_select_schedule, AiNpc, Context, Metropolice};
use crate::ai::squad::ATTACK_SLOTS;
use crate::ai::standoff;

impl Metropolice {
    /// The assault behavior's turn, the standoff's, then the mounted guns'; their base selection
    /// is CAI_BaseNPC's.
    pub(super) fn assault_or_later(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<String> {
        let assault = self.assault.as_mut();
        let assaults = assault.and_then(|a| a.can_select(npc, ctx).then(|| a.select(npc, ctx)));
        self.running_assault = assaults.is_some();
        let stands_off = || standoff::turn(&mut self.standoff, npc, ctx.now);
        let schedule = match assaults.or_else(stands_off) {
            Some(schedule) => {
                self.gunner.stop(ctx.now);
                schedule
            }
            None => self.gunner.turn(npc, ctx)?,
        };
        let base = || base_schedule(npc, ctx);
        Some(schedule.map_or_else(base, String::from))
    }
    /// A behavior before them took over.
    pub(super) fn end_later_behaviors(&mut self, npc: &mut AiNpc, ctx: &Context) {
        self.gunner.stop(ctx.now);
        standoff::make_way(&mut self.standoff, npc);
    }
}

/// What a behavior without a schedule of its own falls back on (SDK ai_basenpc_schedule.cpp
/// SelectCombatSchedule with a cop's UseAttackSquadSlots): between bursts, or without one of the
/// squad's two places to shoot from, he keeps facing the enemy where he stands.
fn base_schedule(npc: &mut AiNpc, ctx: &Context) -> String {
    let schedule = default_select_schedule(npc, ctx);
    let regulator = npc.shot_regulator.as_ref();
    let rests = regulator.is_some_and(|r| r.is_in_rest_interval(ctx.now));
    if schedule == "SCHED_RANGE_ATTACK1" && (rests || !npc.slots.occupy(ATTACK_SLOTS)) {
        return "SCHED_COMBAT_FACE".into();
    }
    schedule
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::conditions::{COND_CAN_RANGE_ATTACK1, COND_SEE_ENEMY};
    use crate::ai::squad::Squad;
    use crate::ai::state::NpcState;

    /// d1_canals_01's assault squads at their assault point: two shoot, the third keeps aiming.
    #[test]
    fn a_behavior_lets_two_of_a_squad_shoot() {
        let mut squad = Squad::new("cops");
        let ctx = Context {
            now: 10.,
            ..Default::default()
        };
        let chosen: Vec<_> = (0..3)
            .map(|member| {
                let mut npc = AiNpc::default();
                npc.set_enemy(Some(1), 0.);
                npc.set_state(NpcState::Combat);
                npc.conditions.set(COND_SEE_ENEMY);
                npc.conditions.set(COND_CAN_RANGE_ATTACK1);
                npc.slots.look(Some(&squad), (member, Some(1)));
                let schedule = base_schedule(&mut npc, &ctx);
                npc.slots.report(Some(&mut squad), (member, Some(1)));
                schedule
            })
            .collect();
        let expected = [
            "SCHED_RANGE_ATTACK1",
            "SCHED_RANGE_ATTACK1",
            "SCHED_COMBAT_FACE",
        ];
        assert_eq!(chosen, expected);
    }
}
