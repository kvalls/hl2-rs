//! The Use key on a citizen (Source SDK `npc_citizen17.cpp`, CNPC_Citizen::CommanderUse).

use super::{AiRuntime, Scene, World, PLAYER_SQUAD_NAME};

impl AiRuntime {
    /// `npc_citizen_auto_player_squad_allow_use` (0 in the game's own configuration).
    pub fn set_squad_allow_use(&mut self, allow: bool) {
        self.commander.allow_use = allow;
    }

    /// Autosquadding is always on here (`npc_citizen_auto_player_squad` 1), so a citizen allowed to
    /// answer Use only joins: a member never leaves this way. True when `id` joined.
    pub(in crate::ai::runtime) fn commander_use(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
    ) -> bool {
        let precriminal = scene.globals.is_on("gordon_precriminal");
        let Some(actor) = self.actors.get(&id).filter(|a| a.citizen().is_some()) else {
            return false;
        };
        if !self.commander.allow_use
            || actor.squad.as_deref() == Some(PLAYER_SQUAD_NAME)
            || !self.citizen_can_join(world, scene, id, precriminal)
        {
            return false;
        }
        self.join_player_squad(world, scene, id);
        true
    }
}
