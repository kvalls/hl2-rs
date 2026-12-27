//! Which brush entities are solid (SDK: SOLID_BSP without FSOLID_NOT_SOLID): their colliders,
//! and the brush models static decals attach to.
use crate::entities::buttons::{self, is_button};
use modkit_core::Entity;

/// SF_ROTATING_NOT_SOLID: the rings of Kleiner's teleporter turn around whoever rides its lift.
const ROTATING_NOT_SOLID: u32 = 64;

/// A solid brush entity: one of the solid classes, not made non-solid by its keys
/// (`solid 0`, func_brush `Solidity 1`, a func_tracktrain's SF_TRACKTRAIN_PASSABLE,
/// a func_rotating's SF_ROTATING_NOT_SOLID).
pub fn solid(e: &Entity) -> bool {
    // func_lod (SDK func_lod.cpp CFunc_LOD): SOLID_BSP, and its "Solid" key is inverted:
    // any non-zero value adds FSOLID_NOT_SOLID (d1_trainstation_01's lod_turnstyle_frame,
    // Solid 0, is the turnstile's solid frame).
    if e.class() == "func_lod" {
        let value = e.get("Solid").map_or("0", str::trim);
        let digits = value.trim_start_matches(['-', '+']);
        let end = digits
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(digits.len());
        return digits[..end].trim_start_matches('0').is_empty();
    }
    let class = matches!(
        e.class(),
        "func_brush"
            | "func_wall"
            | "func_wall_toggle"
            | "func_door"
            | "func_door_rotating"
            | "func_movelinear"
            | "func_rotating"
            | "func_breakable"
            | "func_breakable_surf"
            | "func_physbox"
            | "func_detail"
            | "func_tracktrain"
    ) || is_button(e.class());
    let passes = match e.class() {
        "func_tracktrain" => crate::trains::PASSABLE,
        "func_rotating" => ROTATING_NOT_SOLID,
        _ => 0,
    };
    let passable = crate::npc_makers::flags(e) & passes != 0;
    class && !passable && e.get("solid") != Some("0") && e.get("Solidity") != Some("1")
}

/// The brushes that damage reaches: what breaks, and the buttons that take a hit as a push.
pub fn takes_damage(e: &Entity) -> bool {
    matches!(
        e.class(),
        "func_breakable" | "func_breakable_surf" | "func_physbox"
    ) || buttons::takes_damage(e)
}

/// Everything but characters that damage reaches; an ammo crate only notices it
/// (DAMAGE_EVENTS_ONLY), a dropship passes it on.
pub fn takes_non_npc_damage(e: &Entity) -> bool {
    use crate::ai::dropship::{container, CLASS};
    takes_damage(e)
        || is_breakable_prop(e.class())
        || matches!(
            e.class(),
            "item_ammo_crate" | crate::apc::CLASS | container::CLASS | CLASS
        )
}

/// Whether `class` is a breakable physics or supply prop (`prop_physics*` or `item_item_crate`).
/// From @OrbitalMan's PR #5.
pub fn is_breakable_prop(class: &str) -> bool {
    class.starts_with("prop_physics") || class == "item_item_crate"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn a_rotating_brush_is_solid_unless_its_flag_says_no() {
        let ring = |flags| entity(&[("classname", "func_rotating"), ("spawnflags", flags)]);
        assert!(solid(&ring("16")));
        assert!(!solid(&ring("336")));
    }

    #[test]
    fn func_lod_is_solid_unless_its_inverted_solid_key_is_set() {
        let lod = |solid: Option<&str>| {
            let mut pairs = vec![("classname", "func_lod")];
            pairs.extend(solid.map(|v| ("Solid", v)));
            super::solid(&entity(&pairs))
        };
        assert!(lod(Some("0")));
        assert!(lod(None));
        assert!(!lod(Some("1")));
        assert!(!lod(Some("2 ")));
        // The generic keys still apply to the other classes.
        assert!(!super::solid(&entity(&[
            ("classname", "func_brush"),
            ("solid", "0")
        ])));
        assert!(super::solid(&entity(&[("classname", "func_wall")])));
    }
}
