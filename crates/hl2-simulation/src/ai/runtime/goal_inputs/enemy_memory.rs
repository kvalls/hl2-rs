//! The inputs that change whom an NPC remembers as an enemy (CAI_BaseNPC): d1_canals_01a's cops at
//! the emplacement gun forget the player below them and learn of the one behind them.

use super::{AiRuntime, PLAYER};
use crate::ai::state::NpcState;
use crate::entities::{named, Scene};
use glam::Vec3;
use modkit_core::World;

impl AiRuntime {
    /// ForgetEntity and UpdateEnemyMemory; false for any other input.
    pub(super) fn memory_input(
        &mut self,
        world: &World,
        scene: &Scene,
        npc: usize,
        (input, name, player_feet): (&str, &str, Vec3),
    ) -> bool {
        if !matches!(input, "forgetentity" | "updateenemymemory") {
            return false;
        }
        let name = name.trim();
        let player = name.eq_ignore_ascii_case("!player");
        let known = player.then_some(PLAYER).or_else(|| named(world, name));
        let Some((enemy, actor)) = known.zip(self.actors.get_mut(&npc)) else {
            return true;
        };
        let now = scene.time;
        if input == "updateenemymemory" {
            let at = if player {
                player_feet
            } else {
                scene.states[enemy].origin
            };
            actor.npc.enemies.update(Some(enemy), at, 0., true, now);
            return true;
        }
        if actor.npc.enemy == Some(enemy) {
            actor.npc.set_enemy(None, now);
            actor.npc.ideal_state = NpcState::Alert;
        }
        actor.npc.enemies.forget(Some(enemy));
        true
    }
}
