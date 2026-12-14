//! Read weapon script sound entries once while building the weapon definitions.
use source_assets::keyvalues::Entry;
use std::collections::BTreeMap;

pub(super) fn sounds(root: &Entry) -> BTreeMap<String, String> {
    root.get("SoundData")
        .map(|e| {
            e.children()
                .iter()
                .filter_map(|entry| entry.text().map(|sound| (entry.key.clone(), sound.into())))
                .collect()
        })
        .unwrap_or_default()
}

/// Measured installed MDL durations `(frames - 1) / fps`; loaded clips take precedence.
pub(super) fn fallback_duration(class: &str, animation: &str) -> f64 {
    match (class, animation) {
        ("weapon_smg1", "draw") | ("weapon_ar2", "ir_draw") => 25. / 30.,
        ("weapon_357", "draw") => 1.,
        ("weapon_pistol", "draw") => 24. / 30.,
        ("weapon_pistol", "drawempty") => 29. / 30.,
        ("weapon_crowbar", "draw") => 28. / 30.,
        ("weapon_shotgun", "draw") => 22. / 30.,
        ("weapon_smg1", "reload") => 1.5,
        ("weapon_smg1", "altfire") => 16. / 30.,
        ("weapon_ar2", "ir_fire2") => 21. / 30.,
        ("weapon_ar2", "shake") => 1.,
        ("weapon_ar2", "ir_reload") => 47. / 30.,
        ("weapon_357", "reload") => 110. / 30.,
        ("weapon_pistol", "reload") => 43. / 30.,
        ("weapon_shotgun", "reload1") => 0.5,
        ("weapon_shotgun", "reload2") => 0.4,
        ("weapon_shotgun", "reload3") => 13. / 30.,
        ("weapon_shotgun", "pump") => 16. / 30.,
        ("weapon_shotgun", "fire01" | "dryfire") => 10. / 30.,
        ("weapon_shotgun", "altfire") => 15. / 30.,
        (_, "dryfire") => 0.2,
        _ => 0.5,
    }
}

pub(crate) fn duration(world: &modkit_core::World, weapon: &super::Weapon, animation: &str) -> f64 {
    world
        .rigs
        .get(&format!("{}#0", weapon.viewmodel.to_lowercase()))
        .and_then(|r| r.clips.get(animation))
        .map(|c| c.duration() as f64)
        .filter(|v| *v > 0.)
        .unwrap_or_else(|| fallback_duration(weapon_class(weapon), animation))
}

fn weapon_class(weapon: &super::Weapon) -> &str {
    if !weapon.class.is_empty() {
        return &weapon.class;
    }
    match weapon.ammo_type.as_str() {
        "Pistol" => "weapon_pistol",
        "357" => "weapon_357",
        "SMG1" => "weapon_smg1",
        "AR2" => "weapon_ar2",
        "Buckshot" => "weapon_shotgun",
        _ => "weapon_crowbar",
    }
}
