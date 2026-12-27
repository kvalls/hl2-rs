//! What the player takes on touch (CItem::ItemTouch, CBaseCombatWeapon::DefaultTouch), and what
//! an item or a weapon does once he has it (OnPickedUp).

use super::{Inventory, Weapon};
use crate::{entities::Scene, sounds::SoundRequest};
use modkit_core::Entity;
use std::collections::BTreeMap;

/// Client pickup history notifications (Source SDK `ItemPickup`, `AmmoDenied`,
/// weapon pickup and ammo delta events for `CHudHistoryResource`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickupEvent {
    Weapon(String),
    Ammo { ammo_type: String, count: i32 },
    AmmoDenied { ammo_type: String },
    Item(String),
}

/// What lies about to be taken: a supply, or a weapon the player can have.
pub(super) fn loose(class: &str, weapons: &BTreeMap<String, Weapon>) -> bool {
    source_assets::models::supply_model(class).is_some() || weapons.contains_key(class)
}

impl Inventory {
    /// Whether touching a weapon entity of `class` picks it up: a player weapon whose assets
    /// the host has loaded. One whose viewmodel is still loading stays where it lies, so the
    /// player never holds a weapon that cannot be drawn or heard (retail precaches every weapon
    /// entity's viewmodel when it is created, `CBaseCombatWeapon::Precache`).
    pub(super) fn takes_weapon(&self, class: &str, weapons: &BTreeMap<String, Weapon>) -> bool {
        weapons.contains_key(class) && !self.pickup_blocked.contains(class)
    }

    /// Collects a world weapon entity (`weapon_*`) or refills reserve ammo from it.
    pub(super) fn take_weapon(
        &mut self,
        entity: &modkit_core::Entity,
        weapons: &BTreeMap<String, Weapon>,
        scene: &crate::entities::Scene,
    ) -> bool {
        let class = entity.class();
        if scene.prevent_weapon_pickup() || !self.takes_weapon(class, weapons) {
            return false;
        }
        let w = &weapons[class];
        let own_clip = entity.get("ammo").and_then(|v| v.parse::<i32>().ok());
        if self.owned.contains_key(class) {
            let ammo = own_clip.unwrap_or(w.default_clip);
            return self.give_ammo(&w.ammo_type, ammo, weapons) > 0;
        }
        self.insert_owned(class, weapons);
        // Weapon_Equip keeps the weapon's own clip (an NPC's drop was refilled by Weapon_Drop).
        if let Some(clip) = own_clip.filter(|_| w.magazine > 0) {
            let clip = clip.clamp(0, w.magazine);
            self.owned.insert(class.to_owned(), clip);
        }
        if self.is_better(w, weapons) {
            self.give(class, weapons, scene.time);
        }
        true
    }

    /// CSingleplayRules::FShouldSwitchWeapon: a weapon he picks up comes into his hand if it has
    /// ammunition and his hand is empty or what he holds weighs less.
    fn is_better(&self, w: &Weapon, weapons: &BTreeMap<String, Weapon>) -> bool {
        let held = weapons.get(&self.active);
        let beats = |held: &Weapon| {
            !w.no_autoswitch_to && !held.no_autoswitch_from && w.weight > held.weight
        };
        self.has_any_ammo(w) && held.is_none_or(beats)
    }

    /// An item (not a weapon) the player takes on touch or through `give`: ammunition, the
    /// suit, health and batteries (the SDK items' MyTouch). `Some(false)` when the player does
    /// not need it, so it stays where it lies; `None` when `class` is not such an item.
    /// `ammo_scale` is the skill's share of the ammunition (ITEM_GiveAmmo).
    pub fn take_item(
        &mut self,
        class: &str,
        weapons: &BTreeMap<String, Weapon>,
        ammo_scale: f32,
    ) -> Option<bool> {
        if let Some((ammo, amount)) = ammo_pickup(class) {
            let amount = (amount as f32 * ammo_scale).max(1.) as i32;
            return Some(self.give_ammo(ammo, amount, weapons) > 0);
        }
        let (gauge, limit, amount, needs_suit) = match class {
            "item_suit" => {
                let taken = !self.suit;
                self.suit = true;
                return Some(taken);
            }
            "item_healthkit" => (&mut self.health, 100., 25., false),
            "item_healthvial" => (&mut self.health, 100., 10., false),
            "item_battery" => (&mut self.armor, 100., 15., true),
            _ => return None,
        };
        if *gauge >= limit || (needs_suit && !self.suit) {
            return Some(false);
        }
        *gauge = (*gauge + amount).min(limit);
        self.pickup_events.push(PickupEvent::Item(class.into()));
        Some(true)
    }

    pub fn give_ammo(
        &mut self,
        ammo_type: &str,
        amount: i32,
        weapons: &BTreeMap<String, Weapon>,
    ) -> i32 {
        let Some((canonical, maximum)) = weapons.values().find_map(|w| {
            if w.ammo_type.eq_ignore_ascii_case(ammo_type) && w.ammo_max > 0 {
                Some((&w.ammo_type, w.ammo_max))
            } else if w.secondary_ammo_type.eq_ignore_ascii_case(ammo_type)
                && w.secondary_ammo_max > 0
            {
                Some((&w.secondary_ammo_type, w.secondary_ammo_max))
            } else {
                None
            }
        }) else {
            return 0;
        };
        let old = self.ammo(canonical);
        let added = amount.max(0).min((maximum - old).max(0));
        self.set_ammo(canonical, old + added);
        if added > 0 {
            self.pickup_events.push(PickupEvent::Ammo {
                ammo_type: canonical.clone(),
                count: added,
            });
        } else if amount > 0 {
            self.pickup_events.push(PickupEvent::AmmoDenied {
                ammo_type: canonical.clone(),
            });
        }
        added
    }
}

/// The quantities and names of Source SDK items.h and item_ammo.cpp.
pub(super) fn ammo_pickup(class: &str) -> Option<(&'static str, i32)> {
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
    use super::{loose, Inventory, PickupEvent, Weapon};
    use modkit_core::Entity;
    use std::collections::BTreeMap;

    #[test]
    fn take_item_follows_the_touch_rules() {
        let weapons = BTreeMap::new();
        let mut inv = Inventory {
            health: 100.,
            ..Inventory::default()
        };
        // A battery needs the suit; a second suit is not taken.
        assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(false));
        assert_eq!(inv.take_item("item_suit", &weapons, 1.), Some(true));
        assert_eq!(inv.take_item("item_suit", &weapons, 1.), Some(false));
        assert!(inv.pickup_events.is_empty());
        for _ in 0..7 {
            assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(true));
        }
        assert_eq!(inv.armor, 100.);
        assert_eq!(inv.pickup_events.len(), 7);
        assert!(inv
            .pickup_events
            .iter()
            .all(|e| *e == PickupEvent::Item("item_battery".into())));
        inv.pickup_events.clear();
        assert_eq!(inv.take_item("item_battery", &weapons, 1.), Some(false));
        assert_eq!(inv.take_item("item_healthkit", &weapons, 1.), Some(false));
        assert!(inv.pickup_events.is_empty());
        assert_eq!(inv.take_item("weapon_357", &weapons, 1.), None);
        assert_eq!(inv.take_item("npc_manhack", &weapons, 1.), None);

        inv.health = 50.;
        assert_eq!(inv.take_item("item_healthkit", &weapons, 1.), Some(true));
        assert_eq!(inv.take_item("item_healthvial", &weapons, 1.), Some(true));
        assert_eq!(
            inv.pickup_events,
            [
                PickupEvent::Item("item_healthkit".into()),
                PickupEvent::Item("item_healthvial".into()),
            ]
        );
    }

    #[test]
    fn ammo_and_weapon_pickups_emit_history_events() {
        let mut weapons = BTreeMap::new();
        weapons.insert(
            "weapon_pistol".into(),
            Weapon {
                class: "weapon_pistol".into(),
                ammo_type: "Pistol".into(),
                ammo_max: 20,
                magazine: 18,
                default_clip: 18,
                ..Weapon::default()
            },
        );
        let mut inv = Inventory::default();
        inv.give("weapon_pistol", &weapons, 1.0);
        inv.give("weapon_pistol", &weapons, 2.0);
        assert_eq!(inv.give_ammo("pistol", 15, &weapons), 15);
        assert_eq!(inv.give_ammo("pistol", 10, &weapons), 5);
        assert_eq!(inv.give_ammo("pistol", 10, &weapons), 0);
        assert_eq!(
            inv.pickup_events,
            [
                PickupEvent::Weapon("weapon_pistol".into()),
                PickupEvent::Ammo {
                    ammo_type: "Pistol".into(),
                    count: 15
                },
                PickupEvent::Ammo {
                    ammo_type: "Pistol".into(),
                    count: 5
                },
                PickupEvent::AmmoDenied {
                    ammo_type: "Pistol".into()
                },
            ]
        );
    }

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

    #[test]
    fn a_weapon_he_picks_up_comes_into_his_hand_only_if_it_is_better() {
        let worth = |(class, mut weapon): (String, Weapon), weight| {
            weapon.weight = weight;
            (class, weapon)
        };
        let weapons = BTreeMap::from([
            worth(gun("weapon_crowbar", "None", 0), 0),
            worth(gun("weapon_pistol", "Pistol", 150), 2),
            worth(gun("weapon_smg1", "SMG1", 225), 3),
        ]);
        let scene = crate::entities::Scene::default();
        let mut inv = Inventory::default();
        let mut takes = |class: &str, clip: &str| {
            let weapon = Entity {
                properties: vec![
                    ("classname".into(), class.into()),
                    ("ammo".into(), clip.into()),
                ],
            };
            assert!(inv.take_weapon(&weapon, &weapons, &scene) && inv.owned.contains_key(class));
            inv.active.clone()
        };
        assert_eq!(takes("weapon_pistol", "1"), "weapon_pistol");
        // d1_canals_01a's start: the crowbar lies beside the pistol.
        assert_eq!(takes("weapon_crowbar", ""), "weapon_pistol");
        assert_eq!(
            takes("weapon_smg1", "0"),
            "weapon_pistol",
            "without a round"
        );
        let mut inv = Inventory::default();
        inv.give("weapon_crowbar", &weapons, 0.);
        let pistol = Entity {
            properties: vec![("classname".into(), "weapon_pistol".into())],
        };
        assert!(inv.take_weapon(&pistol, &weapons, &scene));
        assert_eq!(inv.active, "weapon_pistol");
    }
}
