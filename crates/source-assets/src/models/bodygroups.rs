//! Which classes change bodygroups at runtime, and the body values that gives.
use super::{body_parts, BodyPart};
use crate::vpk::Vfs;

/// Classes whose AI calls SetBodygroup after spawning, and the groups it changes:
/// CNPC_PoisonZombie's head crab (ReleaseHeadcrab's fRemoveHead, group 1), nest crabs
/// (ZOMBIE_BODYGROUP_NEST_BASE 2..4) and the crab in its hand (ZOMBIE_BODYGROUP_THROW 5).
pub const RUNTIME_BODYGROUPS: &[(&str, &[usize])] = &[
    ("npc_poisonzombie", &[1, 2, 3, 4, 5]),
    // CNPC_Manhack::SpinBlades: the solid blade (MANHACK_BODYGROUP_BLADE 1, also what
    // StartEngine brings out) and the blur (MANHACK_BODYGROUP_BLUR 2) that replaces it at
    // speed. Without group 2 the blur bodies were never built and the blade stayed drawn.
    ("npc_manhack", &[1, 2]),
    // CPropAirboat: the gun (EnableGun), the propeller and its blur (UpdatePropeller).
    ("prop_vehicle_airboat", &[1, 2, 3]),
    // CItem_AmmoCrate: its ammunition is gone while it is open after a use (PR #5).
    ("item_ammo_crate", &[1]),
];
/// Every body value reachable from `body` by setting `groups` (each to any submodel).
pub fn body_variants(parts: &[(usize, i32)], body: i32, groups: &[usize]) -> Vec<i32> {
    let mut bodies = vec![body];
    for &group in groups {
        let Some(&part) = parts.get(group) else {
            continue;
        };
        bodies = bodies
            .iter()
            .flat_map(|&b| (0..part.0 as i32).map(move |v| set_body_value(part, b, v)))
            .collect();
    }
    bodies.sort_unstable();
    bodies.dedup();
    bodies
}

/// Apply the class's initial bodygroups before choosing the model asset.
pub fn entity_body(vfs: &Vfs, entity: &modkit_core::Entity, entity_id: usize, model: &str) -> i32 {
    let mut body = entity
        .get("body")
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0);
    let class = entity.class();
    if !matches!(
        class,
        "prop_door_rotating"
            | "npc_zombie"
            | "npc_zombie_torso"
            | "npc_fastzombie"
            | "npc_fastzombie_torso"
            | "npc_poisonzombie"
            | "item_ammo_crate"
    ) {
        return body;
    }
    let group_one = if class == "prop_door_rotating" {
        let hardware = entity
            .get("hardware")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        if body == 0 && hardware == 0 {
            return body;
        }
        hardware
    } else {
        1
    };
    let Some(parts) = vfs
        .read(&model.replace('\\', "/"))
        .ok()
        .flatten()
        .and_then(|data| body_parts(&data).ok())
    else {
        return body;
    };
    body = set_bodygroup(&parts, body, 1, group_one);
    if class == "item_ammo_crate" {
        return body;
    }
    if class == "npc_poisonzombie" {
        let crabs = entity
            .get("crabcount")
            .and_then(|c| c.trim().parse::<i32>().ok())
            .filter(|c| *c > 0)
            .unwrap_or(3)
            .min(3);
        let mask = match crabs {
            1 => [0x01, 0x02, 0x04][entity_id % 3],
            2 => [0x03, 0x05, 0x06][entity_id % 3],
            _ => 7,
        };
        for i in 0..3 {
            body = set_bodygroup(&parts, body, 2 + i, i32::from(mask & (1 << i) != 0));
        }
    }
    body
}

/// CBaseAnimating::SetBodygroup -> ::SetBodygroup: the body value with `group` set to
/// `value` (unknown groups or values leave `body` unchanged).
pub fn set_bodygroup(parts: &[BodyPart], body: i32, group: usize, value: i32) -> i32 {
    let Some(part) = parts.get(group) else {
        return body;
    };
    set_body_value((part.models, part.base), body, value)
}

/// ::SetBodygroup for one body part given as (submodel count, base).
pub fn set_body_value((models, base): (usize, i32), body: i32, value: i32) -> i32 {
    let models = models as i32;
    if value < 0 || value >= models || base <= 0 {
        return body;
    }
    let current = (body / base) % models;
    body - current * base + value * base
}

/// ::GetBodygroup for one body part given as (submodel count, base).
pub fn body_value((models, base): (usize, i32), body: i32) -> i32 {
    if models <= 1 || base <= 0 {
        0
    } else {
        (body / base).rem_euclid(models as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Half-Life 2"]
    fn door_hardware_selects_the_authored_group() {
        let root = crate::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        for (body, hardware, expected) in [("0", "1", 1), ("1", "0", 0), ("1", "99", 1)] {
            let door = modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_door_rotating".into()),
                    ("body".into(), body.into()),
                    ("hardware".into(), hardware.into()),
                ],
            };
            assert_eq!(
                entity_body(&vfs, &door, 0, "models/props_c17/door01_left.mdl"),
                expected
            );
        }
    }

    /// manhack.mdl's body parts as (models, base): Body, Blade (none or the blade) and
    /// BladeBlur (none or the blur). SpinBlades shows the blade alone, both, or the blur
    /// alone, so every one of those bodies must be preloaded.
    #[test]
    fn manhack_runtime_bodies_include_the_blur() {
        let parts = [(1, 1), (2, 1), (2, 2)];
        let (_, groups) = RUNTIME_BODYGROUPS
            .iter()
            .find(|(class, _)| *class == "npc_manhack")
            .expect("manhack row");
        let bodies = body_variants(&parts, 0, groups);
        // 1: blade, 3: blade and blur (speed 20-40), 2: blur alone (40 and over).
        assert_eq!(bodies, vec![0, 1, 2, 3]);
    }
}
