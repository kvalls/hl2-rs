//! Selective map-load weapon selection, projectile/audio dependencies, and switch-free grants.
use super::{Inventory, Weapon};
use modkit_core::World;
use std::collections::{BTreeMap, BTreeSet};

/// Player weapons referenced by a map: placed `weapon_*` entities, `game_player_equip`, and
/// `extra` (carried inventory on transitions or test scripts). NPC `additionalequipment` and
/// `GiveWeapon` outputs stay NPC-exclusive (world models loaded via `npc_weapons::required_npc_weapons`).
/// Unknown names are ignored so custom or incomplete entries stay harmless.
pub fn required_weapons(
    world: &World,
    weapons: &BTreeMap<String, Weapon>,
    extra: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut required = BTreeSet::new();
    for class in extra {
        if weapons.contains_key(class) {
            required.insert(class.clone());
        }
    }
    for entity in &world.entities {
        let class = entity.class();
        if weapons.contains_key(class) {
            required.insert(class.to_owned());
        }
        if class.eq_ignore_ascii_case("game_player_equip") {
            for (key, value) in &entity.properties {
                let lower = key.to_ascii_lowercase();
                if weapons.contains_key(&lower) && value.trim() != "0" {
                    required.insert(lower);
                }
            }
        }
    }
    required
}

/// Projectile and shell models owned by a player or NPC weapon class.
pub fn projectile_models(class: &str) -> &'static [&'static str] {
    match class {
        "weapon_pistol" | "weapon_alyxgun" => &[crate::shells::SHELL_MODEL],
        "weapon_smg1" => &[
            crate::projectiles::GRENADE_MODEL,
            crate::shells::SHELL_MODEL,
        ],
        "weapon_shotgun" | "weapon_annabelle" => &[crate::shells::SHOTGUN_SHELL_MODEL],
        "weapon_frag" => &[crate::projectiles::FRAG_MODEL],
        "weapon_crossbow" => &[crate::weapon_crossbow::BOLT_MODEL],
        "weapon_rpg" => &[
            crate::weapon_rpg::MISSILE_LAUNCH_MODEL,
            crate::weapon_rpg::MISSILE_MODEL,
        ],
        "weapon_bugbait" => &[crate::weapon_bugbait::BAIT_MODEL],
        _ => &[],
    }
}

/// What the map's own soldiers and choppers throw.
pub fn thrown_models(world: &modkit_core::World) -> Vec<&'static str> {
    let throwers = [
        ("npc_combine_s", crate::projectiles::FRAG_MODEL),
        ("npc_helicopter", crate::projectiles::chopper_bomb::MODEL),
    ];
    let placed = |class: &str| world.entities.iter().any(|e| e.class() == class);
    throwers
        .into_iter()
        .filter_map(|(class, model)| placed(class).then_some(model))
        .collect()
}

/// Extra fixed soundscript cues tied to a specific player or NPC weapon class.
pub fn extra_sound_cues(class: &str) -> &'static [&'static str] {
    match class {
        "weapon_pistol" | "weapon_smg1" | "weapon_alyxgun" => &[crate::shells::BOUNCE_SHELL],
        "weapon_shotgun" | "weapon_annabelle" => &[crate::shells::BOUNCE_SHOTGUN_SHELL],
        "weapon_crossbow" => &[
            "Weapon_Crossbow.BoltHitWorld",
            "Weapon_Crossbow.BoltHitBody",
            "Weapon_Crossbow.BoltSkewer",
        ],
        "weapon_rpg" => &["Missile.Ignite"],
        "weapon_physcannon" => &[crate::weapon_physcannon::MOTOR_SOUND],
        "weapon_bugbait" => &["Weapon_Bugbait.Splat", "GrenadeBugBait.Splat"],
        "weapon_frag" => &["Grenade.Blip", "Grenade.ImpactHard"],
        _ => &[],
    }
}

impl Inventory {
    /// Insert `class` into `owned` and award default reserve ammo when absent. Returns `true`
    /// if the weapon definition existed.
    pub(super) fn insert_owned(&mut self, class: &str, weapons: &BTreeMap<String, Weapon>) -> bool {
        let Some(w) = weapons.get(class) else {
            return false;
        };
        let is_new = !self.owned.contains_key(class);
        if is_new {
            self.pickup_events
                .push(super::PickupEvent::Weapon(class.into()));
        }
        if w.magazine < 0 && is_new && w.ammo_max > 0 {
            // CBaseCombatWeapon::GiveDefaultAmmo: a clipless weapon's default clip
            // is reserve ammunition.
            self.owned.insert(class.into(), -1);
            let ammo = w.ammo_type.clone();
            self.give_ammo(&ammo, w.default_clip.max(0), weapons);
        }
        if !self.owned.contains_key(class) {
            // CBaseCombatCharacter::Weapon_Equip: a default clip larger than the clip
            // fills the clip and gives the rest as reserve (crossbow 5 = 1 + 4).
            let clip = if w.magazine > 0 && w.default_clip > w.magazine {
                let ammo = w.ammo_type.clone();
                self.give_ammo(&ammo, w.default_clip - w.magazine, weapons);
                w.magazine
            } else {
                w.default_clip
            };
            self.owned.insert(class.into(), clip);
        }
        true
    }

    /// Grant a weapon into inventory without deploying or switching away from the active weapon.
    pub fn grant_without_switch(&mut self, class: &str, weapons: &BTreeMap<String, Weapon>) {
        self.insert_owned(class, weapons);
    }

    /// Deploy the active weapon again (CPlayerPickupController::Shutdown), keeping the
    /// last-weapon slot.
    pub(crate) fn redeploy(&mut self, weapons: &BTreeMap<String, Weapon>, time: f64) {
        let class = std::mem::take(&mut self.active);
        if class.is_empty() {
            return;
        }
        let previous = self.previous.clone();
        self.give(&class, weapons, time);
        self.previous = previous;
    }
}
