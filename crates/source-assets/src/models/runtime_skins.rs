//! The skins a map gives its models in play (`target,Skin,number` outputs), loaded with it.
use super::{read_model_body, ModelReport};
use crate::vpk::Vfs;
use modkit_core::{ModelInstance, World};
use std::collections::{BTreeMap, BTreeSet};

/// The target, input and parameter of an output (`target,input,parameter,delay,times`).
pub(super) fn sent_input(output: &str) -> Option<(&str, &str, &str)> {
    let separator = if output.contains('\u{1b}') {
        '\u{1b}'
    } else {
        ','
    };
    let mut fields = output.split(separator).map(str::trim);
    Some((fields.next()?, fields.next()?, fields.next()?))
}

/// The skins each entity can be given in play by the outputs of the map.
pub fn runtime_skins(world: &World) -> BTreeMap<usize, BTreeSet<usize>> {
    let mut by_name = BTreeMap::<String, BTreeSet<usize>>::new();
    let mut skins = BTreeMap::<usize, BTreeSet<usize>>::new();
    for (id, entity) in world.entities.iter().enumerate() {
        for (_, value) in &entity.properties {
            let Some((target, input, skin)) = sent_input(value) else {
                continue;
            };
            if !input.eq_ignore_ascii_case("Skin") {
                continue;
            }
            let skin = skin.parse::<f32>().unwrap_or(0.).max(0.) as usize;
            match target.eq_ignore_ascii_case("!self") {
                true => skins.entry(id).or_default().insert(skin),
                false => by_name
                    .entry(target.to_lowercase())
                    .or_default()
                    .insert(skin),
            };
        }
    }
    if by_name.is_empty() {
        return skins;
    }
    for (id, entity) in world.entities.iter().enumerate() {
        let name = entity.get("targetname").unwrap_or("").to_lowercase();
        for (target, wanted) in &by_name {
            let named = match target.strip_suffix('*') {
                Some(start) => name.starts_with(start),
                None => !name.is_empty() && name == *target,
            };
            if named {
                skins.entry(id).or_default().extend(wanted);
            }
        }
    }
    skins
}

/// Loads the meshes of those skins, so that a change in play reads no file.
pub(super) fn append(world: &mut World, vfs: &Vfs, report: &mut ModelReport) {
    let skins = runtime_skins(world);
    let instances = world.model_instances.iter();
    let wanted: Vec<ModelInstance> = instances
        .filter_map(|instance| Some((instance, skins.get(&instance.entity?)?)))
        .flat_map(|(instance, skins)| {
            skins.iter().map(|&skin| ModelInstance {
                skin,
                ..instance.clone()
            })
        })
        .collect();
    for variant in wanted {
        let key = variant.asset_key();
        if world.model_assets.contains_key(&key) {
            continue;
        }
        let model = variant.model.to_lowercase();
        match read_model_body(vfs, &model, variant.skin, variant.body) {
            Ok(mut surfaces) => {
                modkit_core::look::dress(&variant.look, &mut surfaces);
                world.model_assets.insert(key, surfaces);
            }
            Err(e) => report.errors.push(format!("{key}: {e:#}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    #[test]
    fn skins_are_those_the_outputs_send_to_each_entity() {
        let entity = |keys: &[(&str, &str)]| Entity {
            properties: keys
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("OnPressed", "keypad_1,Skin,2,0,-1"),
                    ("OnOut", "Keypad_*,skin,1,0,-1"),
                    ("OnIn", "keypad_1,SetAnimation,3,0,-1"),
                ]),
                entity(&[("targetname", "keypad_1")]),
                entity(&[("targetname", "keypad_2"), ("OnUser1", "!self,Skin,4,0,-1")]),
                entity(&[("targetname", "other")]),
            ],
            ..Default::default()
        };
        let skins = runtime_skins(&world);
        let of = |id| skins[&id].iter().copied().collect::<Vec<_>>();
        assert_eq!((of(1), of(2)), (vec![1, 2], vec![1, 4]));
        assert_eq!(skins.len(), 2);
    }
}
