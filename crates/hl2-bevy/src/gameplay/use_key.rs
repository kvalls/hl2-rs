//! The player's Use key.
use super::{Gameplay, ShotEffect};
use hl2_simulation::{muzzle_effects::MuzzleKind, physics::Physics, player_use::UseView};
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
        self.inventory.carrying() || self.scene.vehicles.occupied() || self.body.at_gun
    }

    /// The attack key is down, and no menu or selection has used the press.
    pub(crate) fn attack_held(&self) -> bool {
        self.primary && !self.primary_consumed
    }

    /// This tick's bullets of a vehicle's gun: what they hit, their tracers and its flash.
    pub(crate) fn show_vehicle_shots(&mut self, physics: &Physics) {
        let shots = self.scene.vehicles.take_shots();
        for (hit, direction) in shots.bullets.impacts {
            (self.impacts).add_shot(hit, direction, &self.world, physics, &mut self.scene);
        }
        for (hit, color) in shots.bullets.blood {
            (self.impacts).add_blood(hit, color, &self.world, physics, &self.scene);
        }
        for (_, start, end, _) in shots.bullets.tracers {
            self.push_shot_effect(ShotEffect::NpcTracer(start, end, false));
        }
        for frame in shots.flashes {
            self.push_shot_effect(ShotEffect::NpcFlash(MuzzleKind::Smg1, frame));
        }
    }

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
        if player.dead || self.weapon_away() {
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
