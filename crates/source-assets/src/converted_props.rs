//! The solids of props that a phys_convert turns into physics objects while the map runs.

use crate::models::append_model_physics;
use crate::vpk::Vfs;
use modkit_core::World;
use std::collections::BTreeSet;

/// Reads the solids of every model a phys_convert of the map may convert.
pub fn resolve(world: &mut World, vfs: &Vfs) {
    for model in converted_models(world) {
        if let Err(error) = append_model_physics(world, vfs, &model) {
            let warning = format!("phys_convert target {model}: {error:#}");
            world.warnings.push(warning);
        }
    }
}

/// The models of the converters' targets that have no solids yet.
fn converted_models(world: &World) -> BTreeSet<String> {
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
    props
        .filter(|i| !world.model_physics.contains_key(&i.asset_key()))
        .map(|i| i.model.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Entity, ModelInstance};

    #[test]
    fn only_the_converters_targets_need_solids() {
        let entity = |class: &str, key: &str, name: &str| Entity {
            properties: vec![
                ("classname".into(), class.into()),
                (key.into(), name.into()),
            ],
        };
        let mut world = World {
            entities: vec![
                entity("phys_convert", "target", "Sign"),
                entity("prop_dynamic", "targetname", "sign"),
                entity("prop_dynamic", "targetname", "other"),
            ],
            ..World::default()
        };
        for (id, model) in [(1, "models/sign.mdl"), (2, "models/other.mdl")] {
            world.model_instances.push(ModelInstance {
                model: model.into(),
                entity: Some(id),
                ..ModelInstance::default()
            });
        }
        assert_eq!(
            converted_models(&world),
            BTreeSet::from(["models/sign.mdl".to_owned()])
        );
    }
}
