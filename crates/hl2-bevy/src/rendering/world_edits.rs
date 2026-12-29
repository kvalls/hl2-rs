//! Live edits to the map's world draws. After an edit changed map surfaces
//! (`Gameplay::edit_world`), each draw of an affected batch key gets its mesh rebuilt from the
//! surfaces now in the world, batched, chunked and built as the install does. A draw left
//! with no triangles goes; a key without a draw (a face painted with a material its lightmap
//! page did not have) gets one, made as the install makes a world draw. Shadow receivers
//! follow. Frames without an edit do nothing.

use super::cubemaps::ModelCubemaps;
use super::lightstyles::LightmapPages;
use super::world_cells::{KeySources, Source, WorldDraw, WorldSources};
use super::{Batch, DrawTriangles, ModelCache, SourceMaterial, WorldMaterials, lod, map_draw};
use crate::{gameplay::Gameplay, shadows::MapShadows, visibility::PvsDraw};
use bevy::camera::primitives::MeshAabb;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Mat4, Mesh, Mesh3d, MeshMaterial3d, Name, Query, Res, ResMut,
    Transform,
};

/// Material definitions by name.
type Materials = std::collections::BTreeMap<String, crate::assets::MaterialData>;

/// The world draws with their tags and meshes.
type Draws<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static WorldDraw,
        &'static Mesh3d,
        &'static MeshMaterial3d<SourceMaterial>,
    ),
>;

/// What a new world draw is made from.
#[derive(SystemParam)]
pub(crate) struct NewDraws<'w> {
    textures: Option<Res<'w, WorldMaterials>>,
    pages: Option<Res<'w, LightmapPages>>,
    cubemaps: Option<Res<'w, ModelCubemaps>>,
    materials: ResMut<'w, Assets<SourceMaterial>>,
}

/// Keep the draw-specific settings that the initial load takes from its batch.
fn apply_batch(material: &mut SourceMaterial, batch: &Batch, lightmap: Option<usize>) {
    material.decal_order = batch.decal_layer.map_or(0, |layer| layer.order);
    if lightmap.is_none() && batch.has_lamps() {
        material.take_prop_lamps();
    }
}

impl NewDraws<'_> {
    /// Spawns the one draw of world key `id`, holding `batch`.
    fn spawn(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        (id, key): (u32, &KeySources),
        (world, cache): (&modkit_core::World, &ModelCache),
        batch: Batch,
    ) {
        let (owner, name, lightmap, cubemap, _) = &key.key;
        let (Some(textures), Some(pages)) = (&self.textures, &self.pages) else {
            return;
        };
        let Some(definition) = cache.definitions.get(name) else {
            return;
        };
        if batch.indices.is_empty() {
            return;
        }
        let triangles = batch.indices.len() / 3;
        let mut material = match (cubemap, &self.cubemaps) {
            (Some(cubemap), Some(cubemaps)) => {
                let sample = (*lightmap, &**cubemaps, *cubemap);
                textures.reflecting_material(cache, pages, (name, definition), sample)
            }
            _ => textures.world_material(cache, pages, (name, definition), *lightmap),
        };
        apply_batch(&mut material, &batch, *lightmap);
        let mut draw = commands.spawn((
            crate::campaign::MapOwned,
            Name::new(name.clone()),
            Mesh3d(meshes.add(world_mesh(batch))),
            MeshMaterial3d(self.materials.add(material)),
            Transform::IDENTITY,
            WorldDraw {
                key: id,
                cell: None,
            },
        ));
        let cx = map_draw::MaterialDraw {
            owner,
            name,
            triangles,
            definition,
            world,
            two_textures: textures.two_textures(),
        };
        map_draw::insert_material_components(&mut draw, &cx);
    }
}

/// Rebuilds the draws of the surfaces edited since the last frame, once every material they
/// show is in (`runtime_materials`); until then the map draws as before the edit.
pub(crate) fn refresh_world_draws(
    mut commands: Commands,
    mut game: ResMut<Gameplay>,
    (sources, cache): (Option<ResMut<WorldSources>>, Option<Res<ModelCache>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut new: NewDraws,
    shadows: Option<ResMut<MapShadows>>,
    draws: Draws,
) {
    if game.surface_edits.is_empty() && game.exchange.overlays.is_empty() {
        return;
    }
    let (Some(mut sources), Some(cache)) = (sources, cache) else {
        game.surface_edits.clear();
        game.exchange.overlays.clear();
        return;
    };
    let surfaces = { game.surface_edits.iter() }.map(|&s| Source::Surface(s as u32));
    let overlays = { game.exchange.overlays.iter() }.map(|&o| Source::Overlay(o as u32));
    let changed: Vec<Source> = surfaces.chain(overlays).collect();
    let loaded = |s: &modkit_core::Surface| cache.definitions.contains_key(&s.material);
    if !{ changed.iter() }
        .filter_map(|s| s.of(&game.world))
        .all(loaded)
    {
        return;
    }
    let edited = !game.surface_edits.is_empty();
    game.surface_edits.clear();
    game.exchange.overlays.clear();
    let world = &game.world;
    let mut keys = sources.keys_of(&changed);
    for &source in &changed {
        if let Some(surface) = source.of(world) {
            let probe = match source {
                Source::Surface(i) => world.surface_cubemap_probes.get(&(i as usize)),
                Source::Overlay(_) => None,
            };
            let definition = &cache.definitions[&surface.material];
            let probe = probe.filter(|_| cache.reflects(definition));
            let cubemap = probe.zip(new.cubemaps.as_ref());
            let cubemap = cubemap.and_then(|(at, samples)| samples.pick(*at));
            let place = (cubemap.map(|(index, _)| index), None);
            sources.adopt(source, surface, definition, place);
        }
    }
    keys.extend(sources.keys_of(&changed));
    for key in keys {
        let tagged = || draws.iter().filter(|(_, tag, ..)| tag.key == key);
        let targets: Vec<Target> = tagged()
            .map(|(entity, tag, mesh, _)| (entity, tag.cell, mesh.0.clone()))
            .collect();
        let batch = key_batch(sources.key(key), world, &cache.definitions);
        if sources.key(key).key.2.is_none() && batch.has_lamps() {
            for (_, _, _, material) in tagged() {
                if let Some(mut material) = new.materials.get_mut(&material.0) {
                    material.take_prop_lamps();
                }
            }
        }
        if targets.is_empty() {
            let key = (key, sources.key(key));
            new.spawn(&mut commands, &mut meshes, key, (world, &cache), batch);
            continue;
        }
        for (target, chunk) in targets.iter().zip(split(batch, &targets)) {
            replace(&mut commands, &mut meshes, target, chunk);
        }
    }
    if let Some(mut shadows) = shadows.filter(|_| edited) {
        shadows.surfaces_changed(world, &cache.definitions);
    }
}

/// A draw of the key being rebuilt: its entity, cell and mesh.
pub(super) type Target = (Entity, Option<[i32; 3]>, Handle<Mesh>);

/// The batch of a world key from the surfaces now in the world, appended as the install did.
fn key_batch(key: &KeySources, world: &modkit_core::World, materials: &Materials) -> Batch {
    let definition = materials.get(&key.key.1);
    let mut batch = Batch {
        decal_layer: key.layer,
        ..Default::default()
    };
    for source in &key.sources {
        let surface = source.of(world);
        if let Some(surface) = surface.filter(|s| !s.indices.is_empty()) {
            batch.append(surface, Mat4::IDENTITY, definition);
        }
    }
    batch
}

/// The batch's triangles shared among the key's draws: by cell when the install chunked the
/// key (a triangle whose cell has no draw goes to the nearest one: a clipped piece's centre
/// can cross into the next cell), else all to its one draw.
fn split(batch: Batch, targets: &[Target]) -> Vec<Batch> {
    let mut lists = vec![Vec::new(); targets.len()];
    if lists.is_empty() {
        return Vec::new();
    }
    let chunked = targets.iter().any(|t| t.1.is_some());
    match batch.cell_groups(usize::MAX).filter(|_| chunked) {
        Some(groups) => {
            for (cell, triangles) in groups {
                lists[nearest(targets, cell)].extend(triangles);
            }
        }
        None => lists[0] = batch.indices.clone(),
    }
    batch.regroup(lists)
}

/// The draw whose cell is `cell`, else the closest one.
fn nearest(targets: &[Target], cell: [i32; 3]) -> usize {
    let distance = |t: &Target| {
        t.1.map_or(i64::MAX, |c| {
            (0..3).map(|a| i64::from(c[a] - cell[a]).pow(2)).sum()
        })
    };
    let closest = targets.iter().enumerate().min_by_key(|(_, t)| distance(t));
    closest.map_or(0, |(i, _)| i)
}

/// The mesh of a world draw, as the install builds it.
fn world_mesh(batch: Batch) -> Mesh {
    lod::build_root_mesh(lod::RootBuildInput {
        batch,
        joint_count: None,
        vertices: None,
        scale: 1.,
        face: None,
        has_animation: false,
        private_mesh: false,
    })
    .mesh
}

/// Puts `chunk` in the draw's mesh with fresh bounds, or removes a draw left empty.
pub(super) fn replace(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    target: &Target,
    chunk: Batch,
) {
    let (entity, _, handle) = target;
    if chunk.indices.is_empty() {
        commands.entity(*entity).despawn();
        return;
    }
    let triangles = chunk.indices.len() / 3;
    let mesh = world_mesh(chunk);
    let aabb = mesh.get_aabb();
    if let Some(mut old) = meshes.get_mut(handle) {
        *old = mesh;
    }
    let mut draw = commands.entity(*entity);
    draw.insert((DrawTriangles(triangles), PvsDraw::default()));
    if let Some(aabb) = aabb {
        draw.insert(aabb);
    }
}

#[cfg(test)]
mod paint_tests;

#[cfg(test)]
mod tests {
    use super::{Batch, SourceMaterial, Target, apply_batch, nearest, split};
    use bevy::prelude::{Entity, Handle, Vec3};

    #[test]
    fn a_new_world_draw_keeps_the_layer_bias_after_an_edit() {
        use bevy::pbr::Material;
        let mut batch = triangles(&[10.]);
        let mut material = SourceMaterial::default();
        let bounds = bevy::shape::Aabb3d::from_min_max(Vec3::ZERO, Vec3::splat(20.));
        let layer = crate::assets::DecalLayer { bounds, order: 2 };
        batch.decal_layer = Some(layer);
        apply_batch(&mut material, &batch, Some(0));
        assert_eq!(material.depth_bias(), 0.25);
        let mut batch = split(batch, &[target(None)]).pop().unwrap();
        assert_eq!(batch.decal_layer, Some(layer));
        batch.decal_layer = None;
        apply_batch(&mut material, &batch, Some(0));
        assert_eq!(material.depth_bias(), 0.);
    }

    /// One small triangle per x position, each centred in the cell of that x.
    fn triangles(xs: &[f32]) -> Batch {
        let positions: Vec<[f32; 3]> = xs
            .iter()
            .flat_map(|&x| [[x, 0., 0.], [x + 8., 0., 0.], [x, 8., 0.]])
            .collect();
        let n = positions.len();
        Batch {
            uvs: vec![[0.; 2]; n],
            light_uvs: vec![[0.; 2]; n],
            colors: vec![[1.; 4]; n],
            normals: vec![glam::Vec3::Z; n],
            skin: positions
                .iter()
                .map(|p| (glam::Vec3::from(*p), None))
                .collect(),
            indices: (0..n as u32).collect(),
            positions,
            ..Default::default()
        }
    }

    fn target(cell: Option<[i32; 3]>) -> Target {
        (Entity::PLACEHOLDER, cell, Handle::default())
    }

    /// A chunked key's triangles return to the draws of their cells; a cell with no draw
    /// (a clipped piece's centre crossing over) goes to the nearest one, and a draw whose
    /// triangles are all gone gets an empty batch (the caller removes it).
    #[test]
    fn rebuilt_triangles_return_to_the_draws_of_their_cells() {
        let targets = [
            target(Some([0, 0, 0])),
            target(Some([3, 0, 0])),
            target(Some([5, 0, 0])),
        ];
        let batch = triangles(&[10., 20., 3100., 2100.]);
        let chunks = split(batch, &targets);
        let counts: Vec<_> = chunks.iter().map(|c| c.indices.len() / 3).collect();
        // Cell 2 (x 2100) has no draw: the draw of cell 3 is nearest.
        assert_eq!(counts, [2, 2, 0]);
        assert!(chunks.iter().all(Batch::consistent));
        assert_eq!(nearest(&targets, [9, 0, 0]), 2);
    }

    /// A key the install kept whole has one draw, which takes every triangle.
    #[test]
    fn an_unchunked_key_rebuilds_its_one_draw() {
        let chunks = split(triangles(&[10., 5000.]), &[target(None)]);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].indices.len(), 6);
        assert!(split(triangles(&[10.]), &[]).is_empty());
    }
}

#[cfg(test)]
mod owned_tests;
