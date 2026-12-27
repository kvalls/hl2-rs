//! Materials whose reflection changed in a swap (`Gameplay::swap_world`), on the draws the map
//! has already: brush entities, props, items, NPCs, weapons and view models take the new
//! strength where they stand, and start or stop showing the cubemap sample a load would give
//! them. World faces and static props are batched by their sample, so those that start or stop
//! are drawn anew (`refresh_world_draws`). Frames without such a swap do nothing.

use super::{
    ModelCache, ModelLit, SourceEntity, SourceMaterial, breakable_surf::Glass, brush_model,
    copy_asset, cubemaps::ModelCubemaps, lighting::detach_tagged_material, world_cells::WorldDraw,
};
use crate::{assets::MaterialData, gameplay::Gameplay};
use bevy::ecs::query::QueryData;
use bevy::mesh::MeshTag;
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Has, Image, MeshMaterial3d, Name, Query, Res, ResMut, Vec3,
};

/// Draws whose material is known by name.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct NamedDraw {
    entity: Entity,
    name: &'static Name,
    material: &'static MeshMaterial3d<SourceMaterial>,
    lit: Option<&'static mut ModelLit>,
    tag: Option<&'static MeshTag>,
    owner: Option<&'static SourceEntity>,
    glass: Option<&'static Glass>,
    world: Has<WorldDraw>,
}

/// Shows `cube` on faces that do not choose a sample as they move.
pub(super) fn show_sample(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    cache: &ModelCache,
    cube: Handle<Image>,
) {
    material.envmap = cube;
    material.envmap_tint.w = 1.;
    bind_mask(material, definition, cache);
}

fn bind_mask(material: &mut SourceMaterial, definition: &MaterialData, cache: &ModelCache) {
    let mask = definition.envmap_mask_path.as_ref();
    if let Some(mask) = mask.and_then(|path| cache.textures.get(path)) {
        material.envmap_mask = mask.clone();
    }
}

/// Gives the draws of the materials in `Exchange::retuned` their new reflection.
pub(crate) fn retune_draws(
    mut commands: Commands,
    mut game: ResMut<Gameplay>,
    (cache, cubemaps): (Option<Res<ModelCache>>, Option<Res<ModelCubemaps>>),
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut draws: Query<NamedDraw>,
) {
    if game.exchange.retuned.is_empty() {
        return;
    }
    let retuned = std::mem::take(&mut game.exchange.retuned);
    let Some(cache) = cache else {
        return;
    };
    for mut draw in &mut draws {
        let own = cache.definitions.get(draw.name.as_str());
        if let Some(glass) = draw.glass {
            let crack = own.and_then(|d| d.crack_material.as_deref());
            let crack = crack.unwrap_or(draw.name.as_str());
            if let Some(definition) = cache.definitions.get(crack)
                && retuned.contains_key(crack)
            {
                let handle = glass.cracked_material(&draw.material.0);
                handle.inspect(|handle| tint(&mut materials, handle, definition));
            }
            if glass.is_cracked() {
                continue;
            }
        }
        let (Some(definition), Some(&toggled)) = (own, retuned.get(draw.name.as_str())) else {
            continue;
        };
        tint(&mut materials, &draw.material.0, definition);
        // World faces that toggle are on other draws from this frame on.
        if !toggled || draw.world {
            continue;
        }
        let reflects = cache.reflects(definition);
        let mut shown = draw.material.0.clone();
        let mut cube = None;
        if let Some(lit) = &mut draw.lit {
            lit.start_or_stop_reflecting(reflects);
            if reflects {
                let (own, tag) = (&draw.material.0, draw.tag);
                shown =
                    detach_tagged_material(&mut commands, &mut materials, draw.entity, own, tag);
            }
        } else {
            let Some(id) = draw.owner.map(|owner| owner.0) else {
                continue;
            };
            if brush_model(&game.world, id).is_none() {
                continue;
            }
            // Entities can share the material, each at its own sample.
            let at = game.world.entities[id].origin();
            let sample = cubemaps.as_deref().and_then(|c| c.pick(at));
            cube = sample.map(|(_, cube)| cube).filter(|_| reflects);
            if cube.is_some()
                && let Some(copy) = copy_asset(&mut materials, &draw.material.0)
            {
                commands
                    .entity(draw.entity)
                    .insert(MeshMaterial3d(copy.clone()));
                shown = copy;
                // An animated material's rows go by its handle: the copy gets its own.
                if let Some(mut material) = materials.get_mut(&shown) {
                    (material.dynamic.x, material.dynamic.y) = (-1., 0.);
                }
            }
        }
        let Some(mut material) = materials.get_mut(&shown) else {
            continue;
        };
        match cube {
            Some(cube) => show_sample(&mut material, definition, &cache, cube),
            // `present_lighting` chooses a lit draw's sample and shows it.
            None if reflects => bind_mask(&mut material, definition, &cache),
            None => material.envmap_tint.w = 0.,
        }
    }
}

/// Sets the strength, touching the asset only when it differs.
fn tint(
    materials: &mut Assets<SourceMaterial>,
    handle: &Handle<SourceMaterial>,
    definition: &MaterialData,
) {
    let tint = Vec3::from_array(definition.envmap_tint);
    let differs = |m: &SourceMaterial| m.envmap_tint.truncate() != tint;
    if materials.get(handle).is_some_and(differs)
        && let Some(mut material) = materials.get_mut(handle)
    {
        material.envmap_tint = tint.extend(material.envmap_tint.w);
    }
}

#[cfg(test)]
mod tests;
