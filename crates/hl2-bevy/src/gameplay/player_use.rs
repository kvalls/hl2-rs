//! The Use key (`CHL2_Player::PlayerUse`): what a press does, and what goes on while it is held.
use super::{Action, Gameplay, ShotEffect};
use glam::Vec3;
use hl2_simulation::{
    muzzle_effects::MuzzleKind,
    physics::Physics,
    player_use::{UseTarget, UseView},
};
use modkit_core::movement::Player;

impl Action {
    /// What the player can only do with a weapon in his hands.
    pub(super) fn of_weapons(&self) -> bool {
        matches!(
            self,
            Self::Slot { .. }
                | Self::Wheel { .. }
                | Self::Confirm
                | Self::Previous
                | Self::Weapon { .. }
                | Self::Reload
        )
    }
}

impl Gameplay {
    /// The +USE carry (CPlayerPickupController::Init) and a vehicle holster the weapon.
    pub fn weapon_away(&self) -> bool {
        self.inventory.carrying() || self.scene.in_vehicle() || self.body.at_gun
    }

    /// What glows and sparks on the weapon in hand; one that is put away takes it along.
    pub(crate) fn viewmodel_effects(&self) -> hl2_simulation::viewmodel_effects::ViewmodelEffects {
        match self.weapon_away() {
            true => Default::default(),
            false => self.inventory.viewmodel_effects(self.scene.time),
        }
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

    pub(super) fn apply_use_action(
        &mut self,
        physics: &mut Physics,
        player: &Player,
        (eye, direction, fly): (Vec3, Vec3, bool),
    ) {
        // A gun he holds is let go of (PlayerUse's first rule).
        if player.dead || self.scene.use_from_seat() || self.scene.leave_tank() {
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
        // A gravity gun that holds something cannot be put away (CanEnterVehicle).
        let hands_full = self.inventory.physcannon.held.is_some();
        if hands_full && self.scene.vehicles.get(id).is_some() {
            return;
        }
        if !(self.scene).use_charger(&self.world, id, &mut self.inventory, true)
            && !self.scene.use_ammo_crate(&self.world, id)
        {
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
        if player.dead || self.weapon_away() {
            return;
        }
        let view = UseView::of(player, eye, direction, fly);
        let Some(id) = self.scene.find_held_use(&self.world, physics, &view) else {
            return;
        };
        if !(self.scene).use_charger(&self.world, id, &mut self.inventory, false) {
            self.scene.use_entity(&self.world, id);
        }
    }
}
