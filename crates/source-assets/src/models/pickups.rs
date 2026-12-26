//! Default world models for loose CItem pickups (Source SDK game/server/hl2/item_*.cpp).
//! By @OrbitalMan (PR #5).

pub fn supply_model(class: &str) -> Option<&'static str> {
    Some(match class {
        "item_healthkit" => "models/items/healthkit.mdl",
        "item_healthvial" => "models/healthvial.mdl",
        "item_battery" => "models/items/battery.mdl",
        "item_suit" => "models/items/hevsuit.mdl",
        "item_ammo_pistol"
        | "item_ammo_pistol_large"
        | "item_box_srounds"
        | "item_large_box_srounds" => "models/items/boxsrounds.mdl",
        "item_ammo_smg1"
        | "item_ammo_smg1_large"
        | "item_box_mrounds"
        | "item_large_box_mrounds" => "models/items/boxmrounds.mdl",
        "item_ammo_ar2" | "item_ammo_ar2_large" | "item_box_lrounds" | "item_large_box_lrounds" => {
            "models/items/combine_rifle_cartridge01.mdl"
        }
        "item_ammo_357" => "models/items/357ammo.mdl",
        "item_ammo_357_large" => "models/items/357ammobox.mdl",
        "item_box_buckshot" => "models/items/boxbuckshot.mdl",
        "item_ammo_crossbow" => "models/items/crossbowrounds.mdl",
        "item_rpg_round" | "item_ml_grenade" => "models/weapons/w_missile_closed.mdl",
        "item_ammo_smg1_grenade" | "item_ar2_grenade" => "models/items/ar2_grenade.mdl",
        "item_ammo_ar2_altfire" => "models/items/combine_rifle_ammo01.mdl",
        _ => return None,
    })
}

pub fn physical_pickup(class: &str) -> bool {
    // Its campaign pickup stays in place (CWeaponBugBait::FallInit).
    (class.starts_with("weapon_") && class != "weapon_bugbait") || supply_model(class).is_some()
}

/// The canister's world model (SDK `ENV_HEADCRABCANISTER_MODEL`, set at launch), the
/// broken model it swaps to on landing (SDK `ENV_HEADCRABCANISTER_BROKEN_MODEL`), and
/// the miniature model flown in the 3D skybox (SDK `ENV_HEADCRABCANISTER_SKYBOX_MODEL`).
pub const CANISTER_MODEL: &str = "models/props_combine/headcrabcannister01a.mdl";
pub const BROKEN_CANISTER_MODEL: &str = "models/props_combine/headcrabcannister01b.mdl";
pub const SKYBOX_CANISTER_MODEL: &str = "models/props_combine/headcrabcannister01a_skybox.mdl";

pub fn canister_model(class: &str) -> Option<&'static str> {
    (class == "env_headcrabcanister").then_some(CANISTER_MODEL)
}

/// Default world models for wall-mounted chargers (`MOVETYPE_NONE`, `SOLID_VPHYSICS`).
pub fn charger_model(class: &str) -> Option<&'static str> {
    Some(match class {
        "item_healthcharger" => "models/props_combine/health_charger001.mdl",
        "item_suitcharger" => "models/props_combine/suit_charger001.mdl",
        _ => return None,
    })
}

/// The items that are fixed or solid things rather than loose pickups.
pub fn solid_item(class: &str) -> bool {
    charger_model(class).is_some() || matches!(class, "item_ammo_crate" | "item_item_crate")
}

/// What the loader treats an entity's model as: a supply crate is a CPhysicsProp, and a dropship's
/// container moves with its ship.
pub fn model_kind(class: &str) -> &str {
    match class {
        "item_item_crate" => "prop_physics",
        "prop_dropship_container" => "prop_dynamic",
        class => class,
    }
}

/// Default world models for `item_ammo_crate` by `AmmoType` keyvalue (0..=9; Source SDK
/// `game/server/hl2/item_ammo.cpp`).
pub fn ammo_crate_model(ammo_type: i32) -> &'static str {
    match ammo_type {
        1 | 6 | 7 => "models/items/ammocrate_smg1.mdl",
        2 | 8 => "models/items/ammocrate_ar2.mdl",
        3 => "models/items/ammocrate_rockets.mdl",
        4 => "models/items/ammocrate_buckshot.mdl",
        5 => "models/items/ammocrate_grenade.mdl",
        9 => "models/items/ammocrate_smg2.mdl",
        _ => "models/items/ammocrate_pistol.mdl",
    }
}

/// Default world models for `item_ammo_crate` and `item_item_crate` (`CrateAppearance` 1 = radar beacon).
pub fn crate_model(entity: &modkit_core::Entity) -> Option<&'static str> {
    match entity.class() {
        "item_ammo_crate" => {
            let kind = entity
                .get("AmmoType")
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(0);
            Some(ammo_crate_model(kind))
        }
        "item_item_crate" => {
            let beacon = entity
                .get("CrateAppearance")
                .and_then(|s| s.trim().parse::<i32>().ok())
                == Some(1);
            Some(if beacon {
                "models/items/item_beacon_crate.mdl"
            } else {
                "models/items/item_item_crate.mdl"
            })
        }
        _ => None,
    }
}
