//! What the player takes on touch (CItem::ItemTouch, CBaseCombatWeapon::DefaultTouch), after
//! @OrbitalMan's PR #5, and what an item or a weapon does once he has it (OnPickedUp).

use super::{Inventory, Weapon};
use crate::entities::Scene;
use crate::sounds::SoundRequest;
use modkit_core::Entity;
use std::collections::BTreeMap;

/// What lies about to be taken: a supply, or a weapon the player can have.
pub(super) fn loose(class: &str, weapons: &BTreeMap<String, Weapon>) -> bool {
    source_assets::models::supply_model(class).is_some() || weapons.contains_key(class)
}

impl Inventory {
    /// Collects a world weapon entity (`weapon_*`) or refills reserve ammo from it.
    pub(super) fn take_weapon(
        &mut self,
        entity: &Entity,
        weapons: &BTreeMap<String, Weapon>,
        time: f64,
    ) -> bool {
        let class = entity.class();
        let Some(w) = weapons.get(class) else {
            return false;
        };
        let own_clip = entity.get("ammo").and_then(|v| v.parse::<i32>().ok());
        if self.owned.contains_key(class) {
            let ammo = own_clip.unwrap_or(w.default_clip);
            return self.give_ammo(&w.ammo_type, ammo, weapons) > 0;
        }
        self.give(class, weapons, time);
        // Weapon_Equip keeps the weapon's own clip (an NPC's drop was refilled by Weapon_Drop).
        if let Some(clip) = own_clip.filter(|_| w.magazine > 0) {
            let clip = clip.clamp(0, w.magazine);
            self.owned.insert(class.to_owned(), clip);
        }
        true
    }

    /// An item (not a weapon) the player takes: ammunition, the suit, health and batteries (the
    /// SDK items' MyTouch). `Some(false)` when he does not need it, so it stays where it lies;
    /// `None` when `class` is not such an item.
    pub(super) fn take_item(
        &mut self,
        class: &str,
        weapons: &BTreeMap<String, Weapon>,
        ammo_scale: f32,
    ) -> Option<bool> {
        if let Some((ammo, amount)) = ammo_pickup(class) {
            // ITEM_GiveAmmo: by skill, and never less than one.
            let amount = (amount as f32 * ammo_scale).max(1.) as i32;
            return Some(self.give_ammo(ammo, amount, weapons) > 0);
        }
        let (gauge, amount, needs_suit) = match class {
            "item_suit" => return Some(!std::mem::replace(&mut self.suit, true)),
            "item_healthkit" => (&mut self.health, 25., false),
            "item_healthvial" => (&mut self.health, 10., false),
            "item_battery" => (&mut self.armor, 15., true),
            _ => return None,
        };
        if *gauge >= 100. || (needs_suit && !self.suit) {
            return Some(false);
        }
        *gauge = (*gauge + amount).min(100.);
        Some(true)
    }
}

/// The quantities and names of Source SDK items.h and item_ammo.cpp.
fn ammo_pickup(class: &str) -> Option<(&'static str, i32)> {
    Some(match class {
        "item_ammo_pistol" | "item_box_srounds" => ("Pistol", 20),
        "item_ammo_pistol_large" | "item_large_box_srounds" => ("Pistol", 100),
        "item_ammo_smg1" | "item_box_mrounds" => ("SMG1", 45),
        "item_ammo_smg1_large" | "item_large_box_mrounds" => ("SMG1", 225),
        "item_ammo_ar2" | "item_box_lrounds" => ("AR2", 20),
        "item_ammo_ar2_large" | "item_large_box_lrounds" => ("AR2", 100),
        "item_ammo_357" => ("357", 6),
        "item_ammo_357_large" => ("357", 20),
        "item_box_buckshot" => ("Buckshot", 20),
        "item_ammo_crossbow" => ("XBowBolt", 6),
        "item_rpg_round" | "item_ml_grenade" => ("RPG_Round", 1),
        "item_ammo_smg1_grenade" | "item_ar2_grenade" => ("SMG1_Grenade", 1),
        "item_ammo_ar2_altfire" => ("AR2AltFire", 1),
        _ => return None,
    })
}

/// It is gone, tells so, and its class's sound plays.
pub(super) fn taken(scene: &mut Scene, id: usize, item: &Entity) {
    let class = item.class();
    let output = if class.starts_with("item_") {
        "OnPlayerTouch"
    } else {
        "OnPlayerPickup"
    };
    scene.fire(id, output, usize::MAX);
    scene.states[id].killed = true;
    scene.states[id].visible = false;
    // CHealthKit/CHealthVial::MyTouch and CHL2_Player::ApplyBattery each emit their own
    // installed sound.
    scene.sounds.push(match class {
        "item_healthkit" => "HealthKit.Touch".into(),
        "item_healthvial" => "HealthVial.Touch".into(),
        "item_battery" => "ItemBattery.Touch".into(),
        "item_suit" => suit_logon(item),
        _ => "BaseCombatCharacter.AmmoPickup".into(),
    });
}

/// CItemSuit::MyTouch plays the suit logon sentence (UTIL_EmitSoundSuit, suitvolume 0.25):
/// !HEV_A0 with SF_SUIT_SHORTLOGON (1), else !HEV_AAx (owned sentences.txt comments HEV_A0 out, so
/// the short logon is silent).
fn suit_logon(suit: &Entity) -> SoundRequest {
    let flags = suit.get("spawnflags").and_then(|v| v.parse::<u32>().ok());
    let short = flags.unwrap_or(0) & 0x10000 != 0;
    let sentence = if short { "!HEV_A0" } else { "!HEV_AAx" };
    SoundRequest {
        volume: Some(0.25),
        ..sentence.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gun(class: &str, ammo_type: &str, ammo_max: i32) -> (String, Weapon) {
        let weapon = Weapon {
            class: class.into(),
            ammo_type: ammo_type.into(),
            ammo_max,
            magazine: 1,
            default_clip: 1,
            ..Weapon::default()
        };
        (class.into(), weapon)
    }

    /// After PR #5's test of the same name.
    #[test]
    fn take_item_follows_the_touch_rules() {
        let weapons = BTreeMap::new();
        let mut inv = Inventory::default();
        (inv.health, inv.suit) = (100., false);
        // A battery needs the suit; a second suit is not taken.
        assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(false));
        assert_eq!(inv.take_item("item_suit", &weapons, 1.), Some(true));
        assert_eq!(inv.take_item("item_suit", &weapons, 1.), Some(false));
        for _ in 0..7 {
            assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(true));
        }
        assert_eq!(inv.armor, 100.);
        assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(false));
        assert_eq!(inv.take_item("item_healthkit", &weapons, 1.), Some(false));
        assert_eq!(inv.take_item("weapon_357", &weapons, 1.), None);
        inv.health = 50.;
        assert_eq!(inv.take_item("item_healthkit", &weapons, 1.), Some(true));
        assert_eq!(inv.take_item("item_healthvial", &weapons, 1.), Some(true));
        assert_eq!(inv.health, 85.);
    }

    #[test]
    fn every_supply_with_a_model_can_be_taken_and_crates_and_chargers_cannot() {
        let weapons = BTreeMap::from([
            gun("weapon_crossbow", "XBowBolt", 10),
            gun("weapon_rpg", "RPG_Round", 3),
            gun("weapon_357", "357", 12),
        ]);
        for (class, ammo, amount) in [
            ("item_ammo_crossbow", "XBowBolt", 6),
            ("item_rpg_round", "RPG_Round", 1),
            ("item_ammo_357", "357", 6),
        ] {
            let mut inv = Inventory::default();
            assert!(loose(class, &weapons));
            assert_eq!(inv.take_item(class, &weapons, 1.), Some(true), "{class}");
            assert_eq!(inv.ammo(ammo), amount);
            // On the hardest setting three fifths of it, but at least one.
            let mut hard = Inventory::default();
            hard.take_item(class, &weapons, 0.6);
            assert_eq!(hard.ammo(ammo), (amount * 3 / 5).max(1));
        }
        for class in [
            "item_item_crate",
            "item_ammo_crate",
            "item_healthcharger",
            "item_suitcharger",
            "item_dynamic_resupply",
        ] {
            assert!(!loose(class, &weapons), "{class} is not taken on touch");
        }
    }
}
