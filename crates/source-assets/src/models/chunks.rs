//! Which propdata chunk models a map's breakable props can break into.
use modkit_core::{Entity, ModelInstance, World};
use std::collections::BTreeSet;

fn has_prop_data(kind: &str) -> bool {
    kind.starts_with("prop_physics") || kind == "item_item_crate"
}

pub(super) type PropBreakTables<'a> = (
    &'a mut std::collections::BTreeMap<String, f32>,
    &'a mut std::collections::BTreeMap<String, modkit_core::PropData>,
    &'a mut std::collections::BTreeMap<String, Vec<modkit_core::BreakModel>>,
);

pub(super) fn record_prop_breaks(
    (model_prop_health, model_prop_data, model_breaks): PropBreakTables<'_>,
    vfs: &crate::vpk::Vfs,
    prop_data: &[crate::keyvalues::Entry],
    hammer_breakable: &BTreeSet<String>,
    instance: &ModelInstance,
    keyvalues: Option<&str>,
) {
    if !has_prop_data(&instance.kind) {
        return;
    }
    let asset_key = instance.asset_key();
    if !model_prop_health.contains_key(&asset_key) {
        if let Some(data) =
            keyvalues.and_then(|text| super::prop_data::resolve_prop_data(prop_data, text))
        {
            model_prop_health.insert(asset_key.clone(), data.health);
            model_prop_data.insert(asset_key.clone(), data);
        }
    }
    let prop_health = model_prop_health.get(&asset_key).copied().unwrap_or(0.);
    if !model_breaks.contains_key(&asset_key)
        && (prop_health > 0. || hammer_breakable.contains(&asset_key))
    {
        let phy = format!("{}.phy", strip_mdl_ext(&instance.model));
        let gibs = vfs
            .read(&phy)
            .ok()
            .flatten()
            .and_then(|data| crate::phy::read_keyvalues(&data).ok())
            .map(|entries| crate::phy::break_models(&entries))
            .unwrap_or_default();
        if !gibs.is_empty() {
            model_breaks.insert(asset_key, gibs);
        }
    }
}

/// Case-insensitive check for a `.mdl` model path suffix.
pub fn has_mdl_ext(path: &str) -> bool {
    path.get(path.len().saturating_sub(4)..)
        .is_some_and(|ext| ext.eq_ignore_ascii_case(".mdl"))
}

/// Strips a trailing `.mdl` extension case-insensitively.
pub fn strip_mdl_ext(path: &str) -> &str {
    if has_mdl_ext(path) {
        &path[..path.len() - 4]
    } else {
        path
    }
}

/// Hammer `health` keyvalue on `instance`'s entity, or `0.` when absent/invalid.
pub fn hammer_health(world: &World, instance: &ModelInstance) -> f32 {
    instance
        .entity
        .and_then(|id| world.entities.get(id))
        .and_then(|e| e.get("health"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(0.)
}

/// Asset keys of breakable props (`prop_physics*`, `item_item_crate`) with Hammer `health > 0`.
pub fn hammer_breakable_keys(world: &World) -> BTreeSet<String> {
    world
        .model_instances
        .iter()
        .filter(|i| {
            (i.kind.starts_with("prop_physics") || i.kind == "item_item_crate")
                && hammer_health(world, i) > 0.
        })
        .map(ModelInstance::asset_key)
        .collect()
}

/// A breakable brush's `material` (Source SDK `game/server/func_break.cpp` CBreakable::KeyValue):
/// one out of range is wood (1), and one without the key glass (0), the first of the list.
pub fn brush_material(entity: &Entity) -> i32 {
    let material = entity
        .get("material")
        .map_or(0, |v| v.trim().parse().unwrap_or(0));
    if (0..=10).contains(&material) {
        material
    } else {
        1
    }
}

/// Source SDK `CBreakable::Precache` chunk set name for `func_breakable` / `func_physbox`.
pub fn brush_chunk_set(entity: &Entity) -> Option<&'static str> {
    if !matches!(entity.class(), "func_breakable" | "func_physbox") {
        return None;
    }
    match brush_material(entity) {
        0 | 7 => Some("GlassChunks"),
        1 => Some("WoodChunks"),
        2 | 6 => Some("MetalChunks"),
        4 | 5 | 8 => Some("ConcreteChunks"),
        _ => None,
    }
}

/// Source SDK `CBreakable::Die` sound cue for `func_breakable` / `func_physbox`.
pub fn brush_break_sound(entity: &Entity) -> Option<&'static str> {
    if !matches!(entity.class(), "func_breakable" | "func_physbox") {
        return None;
    }
    match brush_material(entity) {
        0 => Some("Breakable.Glass"),
        1 => Some("Breakable.Crate"),
        2 => Some("Breakable.Metal"),
        3 | 9 => Some("Breakable.Flesh"),
        4 | 8 => Some("Breakable.Concrete"),
        5 => Some("Breakable.Ceiling"),
        6 => Some("Breakable.Computer"),
        _ => None,
    }
}

/// Chunk models of the propdata chunk sets that breakable props without .phy gibs (or
/// breakable brushes) use.
pub fn used_chunk_models(world: &World) -> Vec<String> {
    let mut models = Vec::new();
    let hammer_keys = hammer_breakable_keys(world);
    for (key, data) in &world.model_prop_data {
        let breakable = data.health > 0. || hammer_keys.contains(key);
        if !breakable || data.breakable_count <= 0 || world.model_breaks.contains_key(key) {
            continue;
        }
        let Some(name) = &data.breakable_model else {
            continue;
        };
        // GetRandomChunkModel: the first set whose name starts with the requested one.
        if let Some((_, set)) = world
            .breakable_chunks
            .iter()
            .find(|(set, _)| set.starts_with(name.as_str()))
        {
            models.extend(set.iter().cloned());
        }
    }
    for entity in &world.entities {
        let Some(name) = brush_chunk_set(entity) else {
            continue;
        };
        if let Some((_, set)) = world
            .breakable_chunks
            .iter()
            .find(|(set, _)| set.starts_with(name))
        {
            models.extend(set.iter().cloned());
        }
    }
    models
}

/// The `.mdl` an env_shooter shoots (`shootmodel`; a `.vmt` shoots sprites), normalized
/// like map model paths.
pub fn shoot_model(e: &modkit_core::Entity) -> Option<String> {
    let model = e
        .get("shootmodel")?
        .trim()
        .replace('\\', "/")
        .to_lowercase();
    model.ends_with(".mdl").then_some(model)
}

/// The `.mdl` gibs env_shooters shoot as point or physics gibs, with their skin
/// (CEnvShooter::Precache); ragdoll shooters (Simulation 2) are not loaded.
pub fn shooter_models(world: &World) -> Vec<(String, i32)> {
    world
        .entities
        .iter()
        .filter(|e| e.class() == "env_shooter")
        .filter(|e| e.get("Simulation").is_none_or(|s| s.trim() != "2"))
        .filter_map(|e| {
            let skin = e
                .get("skin")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            Some((shoot_model(e)?, skin))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::PropData;

    #[test]
    fn mdl_extension_helpers_and_hammer_breakables_are_case_insensitive() {
        assert!(has_mdl_ext("models/props_junk/wood_crate002a.MDL"));
        assert!(!has_mdl_ext("models/props_junk/crate"));
        assert_eq!(
            strip_mdl_ext("models/props_junk/wood_crate002a.MDL"),
            "models/props_junk/wood_crate002a"
        );
        let mut world = World::default();
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "prop_physics_override".into()),
                ("health".into(), "25".into()),
            ],
        });
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "item_item_crate".into()),
                ("health".into(), "10".into()),
            ],
        });
        world.model_instances.push(ModelInstance {
            background: false,
            model: "models/a.mdl".into(),
            origin: Default::default(),
            angles: Default::default(),
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "prop_physics_override".into(),
            solid: true,
            solid_mode: None,
            entity: Some(0),
        });
        world.model_instances.push(ModelInstance {
            background: false,
            model: "models/b.mdl".into(),
            origin: Default::default(),
            angles: Default::default(),
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "item_item_crate".into(),
            solid: true,
            solid_mode: None,
            entity: Some(1),
        });
        world.model_prop_data.insert(
            "models/a.mdl#0".into(),
            PropData {
                health: 0.,
                breakable_model: Some("WoodChunks".into()),
                breakable_count: 4,
                ..Default::default()
            },
        );
        world.breakable_chunks =
            vec![("WoodChunks".into(), vec!["models/wood_chunk01.mdl".into()])];

        let keys = hammer_breakable_keys(&world);
        assert!(keys.contains("models/a.mdl#0"));
        assert!(keys.contains("models/b.mdl#0"));
        assert_eq!(
            used_chunk_models(&world),
            vec!["models/wood_chunk01.mdl".to_string()]
        );
    }

    #[test]
    fn brush_chunk_set_and_break_sound_match_sdk_material_table() {
        let brush = |class: &str, material: Option<&str>| Entity {
            properties: std::iter::once(("classname".into(), class.into()))
                .chain(material.map(|m| ("material".into(), m.into())))
                .collect(),
        };
        assert_eq!(
            brush_chunk_set(&brush("func_breakable", None)),
            Some("GlassChunks")
        );
        assert_eq!(
            brush_break_sound(&brush("func_breakable", None)),
            Some("Breakable.Glass")
        );
        assert_eq!(
            brush_chunk_set(&brush("func_physbox", Some("0"))),
            Some("GlassChunks")
        );
        assert_eq!(
            brush_break_sound(&brush("func_physbox", Some("2"))),
            Some("Breakable.Metal")
        );
        assert_eq!(
            brush_chunk_set(&brush("func_breakable", Some("4"))),
            Some("ConcreteChunks")
        );
        assert_eq!(
            brush_break_sound(&brush("func_breakable", Some("6"))),
            Some("Breakable.Computer")
        );
        assert_eq!(brush_chunk_set(&brush("prop_dynamic", Some("1"))), None);
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_wood_crate002a_and_item_crate_precache_all_gibs() {
        let root = crate::install::discover().expect("owned HL2 installation");
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let mut world = World::default();
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "prop_physics".into()),
                (
                    "model".into(),
                    "models/props_junk/wood_crate002a.mdl".into(),
                ),
            ],
        });
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "prop_physics_override".into()),
                (
                    "model".into(),
                    "models/props_junk/wood_crate001a.mdl".into(),
                ),
                ("health".into(), "25".into()),
            ],
        });
        world.entities.push(Entity {
            properties: vec![("classname".into(), "item_item_crate".into())],
        });
        crate::models::append_models(&mut world, &vfs);
        crate::models::append_break_physics(&mut world, &vfs);

        assert!(
            world
                .model_instances
                .iter()
                .any(|i| i.kind == "prop_physics_override"),
            "prop_physics_override must be mounted"
        );
        let crate2 = world
            .model_breaks
            .get("models/props_junk/wood_crate002a.mdl#0")
            .expect("wood_crate002a breaks");
        assert_eq!(crate2.len(), 7);
        for gib in crate2 {
            let key = format!("{}#0", gib.model);
            assert!(
                world.model_physics.contains_key(&key),
                "missing physics for gib {}",
                gib.model
            );
        }
        assert!(
            world
                .model_breaks
                .contains_key("models/props_junk/wood_crate001a.mdl#0"),
            "Hammer-health prop_physics_override should load .phy breaks"
        );
        assert!(
            world
                .model_breaks
                .contains_key("models/items/item_item_crate.mdl#0")
                || !used_chunk_models(&world).is_empty(),
            "item_item_crate should precache gibs or chunks"
        );
    }
}
