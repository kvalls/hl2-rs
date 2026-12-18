//! Draws of a brush entity created after the map loaded: one mesh per material of its brush
//! model, local to the entity like a map brush entity's, lit per entity like a model (it has
//! no baked lightmap), with the components that follow the entity's pose and hide it when
//! killed.

use super::{DrawTriangles, ModelCache, SourceEntity, SourceMaterial, face_split, lod, runtime};
use bevy::prelude::{Assets, Commands, Mesh, Mesh3d, MeshMaterial3d, Name, Transform};

/// Spawns the draws of runtime brush entity `id`; returns how many. Its materials must be
/// ones the map loaded (`ModelCache::definitions`).
pub(crate) fn build_brush_draws(
    commands: &mut Commands,
    (meshes, materials): (&mut Assets<Mesh>, &mut Assets<SourceMaterial>),
    cache: &ModelCache,
    world: &modkit_core::World,
    (id, transform): (usize, Transform),
) -> usize {
    let model = world.entities[id]
        .get("model")
        .and_then(|m| m.strip_prefix('*'))
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| world.brush_models.iter().find(|b| b.id == m));
    let Some(model) = model else {
        return 0;
    };
    let mut shared = lod::SharedLevels::for_map(&cache.faces);
    let modulation = super::entity_modulation(world, id);
    let batches = face_split::model_batches(&model.surfaces, 1., cache, (world, id), true);
    let count = batches.len();
    for (name, batch) in batches {
        let fallback = super::MaterialData::default();
        let definition = cache.definitions.get(&name).unwrap_or(&fallback);
        let lit = !definition.unlit && !definition.camera;
        let material = materials.add(runtime::draw_material(cache, definition, lit, modulation));
        let triangles = batch.indices.len() / 3;
        let mesh = shared.mesh_for_draw(batch, &name, None, meshes, true);
        let mut draw = commands.spawn((
            crate::campaign::MapOwned,
            Name::new(name.clone()),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            transform,
            SourceEntity(id),
            crate::visibility::PvsDraw::default(),
            DrawTriangles(triangles),
        ));
        if lit {
            let lighting = super::lighting::ModelLit::new(
                Some(id),
                String::new(),
                1.,
                definition.half_lambert,
            );
            draw.insert(lighting.reflecting(cache.reflects(definition)));
        }
    }
    count
}
