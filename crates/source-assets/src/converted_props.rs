//! The solids of props that a phys_convert turns into physics objects while the map runs.

use crate::models::append_model_physics;
use crate::vpk::Vfs;
use modkit_core::World;
use std::collections::BTreeSet;

/// Reads the solids of every model a phys_convert of the map may convert.
pub fn resolve(world: &mut World, vfs: &Vfs) {
    let converters = world
        .entities
        .iter()
        .filter(|e| e.class() == "phys_convert");
    let targets: Vec<&str> = converters.filter_map(|e| e.get("target")).collect();
    let is_target = |id: usize| {
        let name = world.entities.get(id).and_then(|e| e.get("targetname"));
        name.is_some_and(|name| targets.iter().any(|t| t.trim().eq_ignore_ascii_case(name)))
    };
    let props = world.model_instances.iter();
    let props = props.filter(|i| i.entity.is_some_and(is_target));
    let models: BTreeSet<String> = props
        .filter(|i| !world.model_physics.contains_key(&i.asset_key()))
        .map(|i| i.model.clone())
        .collect();
    for model in models {
        if let Err(error) = append_model_physics(world, vfs, &model) {
            let warning = format!("phys_convert target {model}: {error:#}");
            world.warnings.push(warning);
        }
    }
}
