//! The behaviors a cop hosts after his own (SDK npc_metropolice.cpp CreateBehaviors): the assault,
//! the standoff, then the mounted guns.

use super::{default_select_schedule, AiNpc, Context, Metropolice};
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
        let base = || default_select_schedule(npc, ctx);
        Some(schedule.map_or_else(base, String::from))
    }
    /// A behavior before them took over.
    pub(super) fn end_later_behaviors(&mut self, npc: &mut AiNpc, ctx: &Context) {
        self.gunner.stop(ctx.now);
        standoff::make_way(&mut self.standoff, npc);
    }
}
