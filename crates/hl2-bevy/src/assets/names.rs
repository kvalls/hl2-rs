//! Which materials a loaded map draws: the world's surfaces and overlays, its visible brush entities and
//! entity models.
use modkit_core::World;
use std::collections::BTreeSet;

pub(crate) fn visible_entity(world: &World, id: usize) -> bool {
    world.entities.get(id).is_some_and(|entity| {
        !entity.class().starts_with("trigger_") && !entity.class().starts_with("func_areaportal")
    })
}

pub(crate) fn rendered_material_names(world: &World) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut append = |surfaces: &[modkit_core::Surface]| {
        names.extend(
            surfaces
                .iter()
                .filter(|surface| !surface.indices.is_empty())
                .map(|surface| surface.material.clone()),
        );
    };
    // Includes displacements and already-transformed static props. terrain is a
    // duplicate collision representation, and unused model_assets are not draws.
    append(&world.surfaces);
    append(&world.overlays);
    for (id, entity) in world.entities.iter().enumerate() {
        if !visible_entity(world, id) {
            continue;
        }
        if let Some(brush) = entity
            .get("model")
            .and_then(|name| name.strip_prefix('*'))
            .and_then(|id| id.parse::<usize>().ok())
            .and_then(|id| world.brush_models.iter().find(|model| model.id == id))
        {
            append(&brush.surfaces);
        }
    }
    let skins = source_assets::models::runtime_skins(world);
    for instance in &world.model_instances {
        if !instance.entity.is_some_and(|id| visible_entity(world, id)) {
            continue;
        }
        let bodies = drawable_bodies(world, instance).into_iter();
        let given = instance.entity.and_then(|id| skins.get(&id));
        let given = given.into_iter().flatten();
        for (body, skin) in bodies
            .map(|body| (body, instance.skin))
            .chain(given.map(|skin| (instance.body, *skin)))
        {
            let key = modkit_core::ModelInstance {
                body,
                skin,
                ..instance.clone()
            }
            .asset_key();
            if let Some(surfaces) = world.model_assets.get(&key) {
                append(surfaces);
            }
        }
    }
    names
}

/// The instance's body and, for a class that sets bodygroups at runtime, every body it can
/// switch to: the model loader preloads those meshes, so their materials load with the map
/// (a manhack's blur is only in the bodies SpinBlades switches to).
fn drawable_bodies(world: &World, instance: &modkit_core::ModelInstance) -> Vec<i32> {
    use source_assets::models::{RUNTIME_BODYGROUPS, body_variants};
    let class = instance
        .entity
        .and_then(|id| world.entities.get(id))
        .map(|e| e.class());
    let groups = RUNTIME_BODYGROUPS
        .iter()
        .find(|(c, _)| Some(*c) == class)
        .map(|(_, groups)| *groups);
    match (
        groups,
        world.model_body_parts.get(&instance.model.to_lowercase()),
    ) {
        (Some(groups), Some(parts)) => body_variants(parts, instance.body, groups),
        _ => vec![instance.body],
    }
}

pub(super) fn map_material_names(
    world: &World,
    effects: &crate::effects::PreparedEffects,
    weapon_models: &[String],
    gameplay: &crate::gameplay::Gameplay,
) -> BTreeSet<String> {
    let mut names = rendered_material_names(world);
    // Keep overrides ready even when the first user is spawned by a live edit.
    names.extend(world.reflections.keys().cloned());
    names.insert(crate::shadows::BLOB_MATERIAL.to_owned());
    if gameplay.scene.commentary.enabled {
        names.insert(hl2_simulation::commentary::SPEECH_MAT_USED.to_owned());
    }
    names.extend(
        effects
            .models
            .values()
            .flatten()
            .map(|s| s.material.clone()),
    );
    for model in weapon_models {
        if let Some(surfaces) = world
            .model_assets
            .get(&format!("{}#0", model.to_lowercase()))
        {
            names.extend(surfaces.iter().map(|s| s.material.clone()));
        }
    }
    for class in &gameplay.precached_weapons {
        let Some(weapon) = gameplay.weapons.get(class) else {
            continue;
        };
        for skin in 0..2 {
            if let Some(surfaces) = world
                .model_assets
                .get(&format!("{}#{skin}", weapon.viewmodel.to_lowercase()))
            {
                names.extend(surfaces.iter().map(|s| s.material.clone()));
            }
        }
    }
    names
}
