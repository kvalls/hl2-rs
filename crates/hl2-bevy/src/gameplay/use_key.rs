//! The player's Use key.
use super::Gameplay;
use hl2_simulation::{physics::Physics, player_use::UseView};
use modkit_core::movement::Player;

impl super::Action {
    /// What the player can only do with a weapon in his hands.
    pub(super) fn of_weapons(&self) -> bool {
        matches!(
            self,
            Self::Slot { .. } | Self::Wheel { .. } | Self::Confirm | Self::Previous | Self::Reload
        )
    }
}

impl Gameplay {
    /// The +USE carry (CPlayerPickupController::Init) and a vehicle holster the weapon.
    pub fn weapon_away(&self) -> bool {
        self.inventory.carrying() || self.scene.vehicles.occupied()
    }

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
        // A gravity gun that holds something cannot be put away (CanEnterVehicle).
        let hands_full = self.inventory.physcannon.held.is_some();
        if hands_full && self.scene.vehicles.get(id).is_some() {
            return;
        }
        let state = self.ai_player_state(player, fly, view.forward);
        let world = &self.world;
        if !(self.ai).player_used(id, world, &mut self.scene, physics, state) {
            self.scene.use_entity_at(world, id, player.feet);
        }
    }
}
