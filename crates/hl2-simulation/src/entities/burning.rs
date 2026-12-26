//! Who burns, and what fire does to his colour.
use glam::Vec3;
use std::collections::BTreeMap;

/// AllowedToIgnite: the NPC classes CBaseAnimating::Ignite sets on fire when no level
/// designer asked (CNPC_BaseZombie, CNPC_CombineS, CBaseHeadcrab, CNPC_MetroPolice).
pub fn allowed_to_ignite(class: &str) -> bool {
    crate::ai::zombie::is_zombie_class(class)
        || matches!(
            class,
            "npc_combine_s"
                | "npc_metropolice"
                | "npc_headcrab"
                | "npc_headcrab_fast"
                | "npc_headcrab_black"
                | "npc_headcrab_poison"
        )
}
/// CBaseAnimating::Scorch(rate, floor) on `entity`'s runtime render color (`colors`,
/// starting from its rendercolor keyvalue, default white): each channel above `floor`
/// drops by `rate`.
pub fn scorch(
    colors: &mut BTreeMap<usize, [u8; 3]>,
    entity: &modkit_core::Entity,
    id: usize,
    rate: u8,
    floor: u8,
) {
    let color = colors.entry(id).or_insert_with(|| {
        let c = entity
            .get("rendercolor")
            .and_then(modkit_core::parse_vec3)
            .unwrap_or(Vec3::splat(255.));
        [c.x, c.y, c.z].map(|v| v.clamp(0., 255.) as u8)
    });
    for channel in color.iter_mut() {
        if *channel > floor {
            *channel = channel.saturating_sub(rate);
        }
    }
}
