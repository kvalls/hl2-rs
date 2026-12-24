//! The Use key (`CHL2_Player::PlayerUse`): what a press does, and what goes on while it is held.
use super::Gameplay;
use glam::Vec3;
use hl2_simulation::{
    physics::Physics,
    player_use::{UseTarget, UseView},
};
use modkit_core::movement::Player;

impl Gameplay {
    pub(super) fn apply_use_action(
        &mut self,
        physics: &mut Physics,
        player: &Player,
        (eye, direction, fly): (Vec3, Vec3, bool),
    ) {
        if player.dead || self.scene.use_from_seat() {
            return;
        }
        let speed = self.inventory.player_max_speed().unwrap_or(190.);
        let ladders = &mut self.scene.trains.player_ladders;
        if !fly && ladders.use_key(player, physics, direction, speed) {
            return;
        }
        // What is carried is let go of first.
        let (weapons, scene) = (&self.weapons, &mut self.scene);
        if (self.inventory).drop_carried(weapons, &self.world, scene, physics) {
            return;
        }
        let view = UseView::of(player, eye, direction, fly);
        let Some(found) = self.scene.find_use(&self.world, physics, &view) else {
            let deny = hl2_simulation::player_pickup::USE_DENY;
            self.scene.sounds.push(deny.into());
            return;
        };
        if !found.character {
            self.scene.sounds.push("HL2Player.Use".into());
        }
        let UseTarget { entity: id, .. } = found;
        if self.scene.is_charger(id) {
            let inventory = &mut self.inventory;
            self.scene.use_charger(&self.world, id, inventory, true);
        } else if self.scene.is_ammo_crate(id) {
            self.scene.use_ammo_crate(&self.world, id);
        } else {
            let state = self.ai_player_state(player, fly, direction);
            let (world, scene) = (&self.world, &mut self.scene);
            if !self.ai.player_used(id, world, scene, physics, state) {
                scene.use_entity_at(world, id, player.feet);
            }
            let scene = &mut self.scene;
            (self.inventory).pick_up(&self.weapons, (&self.world, scene), physics, id, &view);
        }
    }

    /// A tick of the held key after the one of its press: chargers and wheels go on.
    pub(super) fn hold_use(
        &mut self,
        physics: &Physics,
        player: &Player,
        (eye, direction, fly): (Vec3, Vec3, bool),
    ) {
        if player.dead || self.inventory.carrying() || self.scene.vehicles.occupied() {
            return;
        }
        let view = UseView::of(player, eye, direction, fly);
        let Some(id) = self.scene.find_held_use(&self.world, physics, &view) else {
            return;
        };
        if self.scene.is_charger(id) {
            let inventory = &mut self.inventory;
            self.scene.use_charger(&self.world, id, inventory, false);
        } else {
            self.scene.use_entity(&self.world, id);
        }
    }
}
