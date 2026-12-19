//! Live edits to the map's world draws. After an edit changed map surfaces
//! (`Gameplay::edit_world`), each draw of an affected batch key gets its mesh rebuilt from the
//! surfaces now in the world, batched, chunked and built as the install does. A draw left
//! with no triangles goes. Shadow receivers follow. Frames without an edit do nothing.

use super::world_cells::{KeySources, Source, WorldDraw, WorldSources};
use super::{Batch, DrawTriangles, ModelCache, lod};
use crate::{gameplay::Gameplay, shadows::MapShadows, visibility::PvsDraw};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::{Assets, Commands, Entity, Handle, Mat4, Mesh, Mesh3d, Query, Res, ResMut};

/// Material definitions by name.
type Materials = std::collections::BTreeMap<String, crate::assets::MaterialData>;

/// The world draws with their tags and meshes.
type Draws<'w, 's> = Query<'w, 's, (Entity, &'static WorldDraw, &'static Mesh3d)>;

/// Rebuilds the draws of the surfaces edited since the last frame.
pub(crate) fn refresh_world_draws(
    mut commands: Commands,
    mut game: ResMut<Gameplay>,
    (sources, cache): (Option<Res<WorldSources>>, Option<Res<ModelCache>>),
    mut meshes: ResMut<Assets<Mesh>>,
    shadows: Option<ResMut<MapShadows>>,
    draws: Draws,
) {
    if game.surface_edits.is_empty() {
        return;
    }
    let changed = std::mem::take(&mut game.surface_edits);
    let (Some(sources), Some(cache)) = (sources, cache) else {
        return;
    };
    let world = &game.world;
    for key in sources.keys_of(&changed) {
        let tagged = draws.iter().filter(|(_, tag, _)| tag.key == key);
        let targets: Vec<Target> = tagged
            .map(|(entity, tag, mesh)| (entity, tag.cell, mesh.0.clone()))
            .collect();
        let batch = key_batch(sources.key(key), world, &cache.definitions);
        for (target, chunk) in targets.iter().zip(split(batch, &targets)) {
            replace(&mut commands, &mut meshes, target, chunk);
        }
    }
    if let Some(mut shadows) = shadows {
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
        let surface = match *source {
            Source::Surface(i) => world.surfaces.get(i as usize),
            Source::Overlay(i) => world.overlays.get(i as usize),
        };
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
    let mesh = lod::build_root_mesh(lod::RootBuildInput {
        batch: chunk,
        joint_count: None,
        vertices: None,
        scale: 1.,
        face: None,
        has_animation: false,
        private_mesh: false,
    })
    .mesh;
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
mod tests {
    use super::{Batch, Target, nearest, split};
    use bevy::prelude::{Entity, Handle};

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
