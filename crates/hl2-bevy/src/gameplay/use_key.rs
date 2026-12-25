//! The player's Use key.
use super::Gameplay;
use hl2_simulation::{physics::Physics, player_use::UseView};
use modkit_core::movement::Player;

impl Gameplay {
    /// The Use key for one tick: its press, or a tick that it only stays down.
    pub(super) fn use_action(
        &mut self,
        action: super::Action,
        physics: &mut Physics,
        player: &Player,
        (view, fly): (&UseView, bool),
    ) {
        if matches!(action, super::Action::Use) {
            return self.use_key(physics, player, view, fly);
        }
        // Wheels and chargers go on for as long as it is held.
        if player.dead || self.hands_full() {
            return;
        }
        let Some(id) = self.scene.find_held_use(&self.world, physics, view) else {
            return;
        };
        if !(self.scene).use_charger(&self.world, id, &mut self.inventory, false) {
            self.scene.use_entity(&self.world, id);
        }
    }

    /// CHL2_Player::PlayerUse: a held prop is let go of or one in reach picked up, else the
    /// character, door or button in reach answers.
    fn use_key(&mut self, physics: &mut Physics, player: &Player, view: &UseView, fly: bool) {
        // PlayerUse's first rule: a gun he holds is let go of.
        if self.scene.leave_tank() {
            return;
        }
        let (weapons, scene) = (&self.weapons, &mut self.scene);
        let used = (self.inventory).player_use(weapons, &self.world, scene, physics, view);
        let Some(id) = used else { return };
        if (self.scene).use_charger(&self.world, id, &mut self.inventory, true)
            || self.scene.use_ammo_crate(&self.world, id)
        {
            return;
        }
        let state = self.ai_player_state(player, fly, view.forward);
        let world = &self.world;
        if !(self.ai).player_used(id, world, &mut self.scene, physics, state) {
            self.scene.use_entity_at(world, id, player.feet);
        }
    }
}
