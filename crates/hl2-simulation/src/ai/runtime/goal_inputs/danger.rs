//! IgnoreDangerSounds (CAI_BaseNPC): the cop who lights a barrel at d1_canals_01a's sewer and the
//! soldiers of d2_prison_05 do not run from what they set off.

use super::AiRuntime;

/// How long (s) without a number above zero.
const USUAL: f64 = 10.;

impl AiRuntime {
    /// For that many seconds no sound of danger scares the NPC; false for any other input.
    pub(super) fn danger_input(
        &mut self,
        npc: usize,
        (input, value): (&str, &str),
        now: f64,
    ) -> bool {
        if input != "ignoredangersounds" {
            return false;
        }
        let seconds = value.trim().parse().ok().filter(|seconds| *seconds > 0.);
        if let Some(actor) = self.actors.get_mut(&npc) {
            actor.npc.ignores_danger_until = now + seconds.unwrap_or(USUAL);
        }
        true
    }
}
