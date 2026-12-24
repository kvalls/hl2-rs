//! The player's Use key.
use super::Gameplay;
use hl2_simulation::{physics::Physics, player_use::UseView};
use modkit_core::movement::Player;

impl Gameplay {
    /// CHL2_Player::PlayerUse: a held prop is let go of or one in reach picked up, else the
    /// character, door or button in reach answers.
    pub(super) fn use_key(
        &mut self,
        physics: &mut Physics,
        player: &Player,
        view: &UseView,
        fly: bool,
    ) {
        let (weapons, scene) = (&self.weapons, &mut self.scene);
        let used = (self.inventory).player_use(weapons, &self.world, scene, physics, view);
        let Some(id) = used else { return };
        let state = self.ai_player_state(player, fly, view.forward);
        let world = &self.world;
        if !(self.ai).player_used(id, world, &mut self.scene, physics, state) {
            self.scene.use_entity_at(world, id, player.feet);
        }
    }
}
