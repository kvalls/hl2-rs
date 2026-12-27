//! `CBasePlayer::RemoveAllItems` (triggers.cpp `player_weaponstrip`) and ammo refills.
use super::{FragState, Inventory, Weapon};
use crate::{entities::Scene, physics::Physics};
use modkit_core::World;
use std::collections::BTreeMap;

impl Inventory {
    /// Fills primary and secondary reserve ammo to their script limits (`impulse 101`).
    pub fn refill_ammo(&mut self, weapons: &BTreeMap<String, Weapon>) {
        for w in weapons.values().filter(|w| w.ammo_max > 0) {
            self.set_ammo(&w.ammo_type, w.ammo_max);
        }
        // Both developer loadouts use this path. Retail impulse101 grants these
        // fixed quantities through GiveAmmo, which clamps them to skill.cfg carry limits.
        self.give_ammo("SMG1_Grenade", 3, weapons);
        self.give_ammo("AR2AltFire", 5, weapons);
    }

    /// Releases any held object and strips all weapons without removing reserve ammo or suit
    /// (`trigger_weapon_strip`).
    pub fn strip_weapons(&mut self, physics: &mut Physics, scene: &mut Scene, world: &World) {
        if let Some(grab) = self.carry.take() {
            let touching = physics.entity_in_contact(grab.entity);
            grab.detach(physics, touching);
            scene.prop_physgun_drop(world, grab.entity);
        }
        self.physcannon_release(physics, scene, world, false);
        if self.active == "weapon_rpg" && self.rpg.guiding {
            self.rpg_holster(None);
        }
        self.owned.clear();
        self.active.clear();
        self.previous.clear();
        self.reload = None;
        self.empty_fire.clear();
        self.shotgun_need_pump = false;
        self.ar2_charge_until = None;
        self.next_secondary.clear();
        self.frag = FragState::default();
        let crossbow_zoom = self.crossbow.in_zoom;
        self.crossbow = Default::default();
        if crossbow_zoom {
            self.fov.target = 0;
            self.fov.start = self.fov.default_fov as i32;
            self.fov.rate = 0.;
        }
        self.rpg = Default::default();
        self.bugbait = Default::default();
        self.physcannon = Default::default();
        self.idle_override = None;
        self.animation = "idle01".into();
        self.delayed_attack = false;
        self.delayed_secondary_attack = false;
        self.holding_attack = false;
        self.attack_input = None;
    }

    /// Strips all weapons, active viewmodel/weapon state, and reserve ammo; when
    /// `remove_suit` is set, removes the HEV suit and resets armor to 0.
    pub fn remove_all_items(
        &mut self,
        physics: &mut Physics,
        scene: &mut Scene,
        world: &World,
        remove_suit: bool,
    ) {
        self.strip_weapons(physics, scene, world);
        self.pistol_ammo = 0;
        self.reserve_ammo.clear();
        if remove_suit {
            self.suit = false;
            self.armor = 0.;
            self.suit_zoom = Default::default();
            self.fov.target = 0;
            self.fov.start = self.fov.default_fov as i32;
            self.fov.rate = 0.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed() -> Inventory {
        let mut inventory = Inventory {
            suit: true,
            armor: 75.,
            active: "weapon_smg1".into(),
            previous: "weapon_crowbar".into(),
            pistol_ammo: 36,
            shotgun_need_pump: true,
            ar2_charge_until: Some(12.),
            delayed_attack: true,
            ..Default::default()
        };
        inventory.owned.insert("weapon_crowbar".into(), -1);
        inventory.owned.insert("weapon_smg1".into(), 45);
        inventory.reserve_ammo.insert("SMG1".into(), 90);
        inventory.reserve_ammo.insert("SMG1_Grenade".into(), 2);
        inventory
    }

    #[test]
    fn strip_removes_weapons_and_ammo_but_preserves_suit_when_requested() {
        let mut inventory = armed();
        let mut physics = Physics::default();
        let world = World::default();
        let mut scene = Scene::new(&world);

        inventory.remove_all_items(&mut physics, &mut scene, &world, false);
        assert!(inventory.owned.is_empty());
        assert!(inventory.active.is_empty());
        assert!(inventory.previous.is_empty());
        assert_eq!(inventory.pistol_ammo, 0);
        assert!(inventory.reserve_ammo.is_empty());
        assert!(!inventory.shotgun_need_pump);
        assert!(inventory.ar2_charge_until.is_none());
        assert!(!inventory.delayed_attack);
        assert!(inventory.suit);
        assert_eq!(inventory.armor, 75.);
    }

    #[test]
    fn strip_weapons_and_suit_clears_suit_and_armor() {
        let mut inventory = armed();
        let mut physics = Physics::default();
        let world = World::default();
        let mut scene = Scene::new(&world);

        inventory.remove_all_items(&mut physics, &mut scene, &world, true);
        assert!(inventory.owned.is_empty());
        assert!(inventory.reserve_ammo.is_empty());
        assert_eq!(inventory.pistol_ammo, 0);
        assert!(!inventory.suit);
        assert_eq!(inventory.armor, 0.);
    }

    #[test]
    fn strip_weapons_clears_weapons_but_keeps_suit_armor_and_reserve_ammo() {
        let mut inventory = armed();
        let mut physics = Physics::default();
        let world = World::default();
        let mut scene = Scene::new(&world);

        inventory.strip_weapons(&mut physics, &mut scene, &world);
        assert!(inventory.owned.is_empty());
        assert!(inventory.active.is_empty());
        assert!(inventory.previous.is_empty());
        assert!(!inventory.shotgun_need_pump);
        assert!(inventory.ar2_charge_until.is_none());
        assert!(!inventory.delayed_attack);
        assert!(inventory.suit);
        assert_eq!(inventory.armor, 75.);
        assert_eq!(inventory.pistol_ammo, 36);
        assert_eq!(inventory.reserve_ammo.get("SMG1"), Some(&90));
    }
}
