//! The map's world draws by batch key and 1024-unit cell: how the install chunks a world
//! batch, which surfaces fed each key, and the tag each world draw carries, so an edit to the
//! live map rebuilds only the draws its surfaces are in.

use super::{
    Batch, MaterialData, Owner,
    mesh_build::{self, BatchKey},
};
use crate::assets::DecalLayer;
use bevy::prelude::{Component, Resource};
use modkit_core::Surface;
use std::collections::{BTreeMap, BTreeSet};

const CELL: f64 = 1024.;
const MAX_CHUNKS: usize = 64;
const NONE: u32 = u32::MAX;

/// Where triangles of a world batch come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// `World::surfaces[i]`.
    Surface(u32),
    /// `World::overlays[i]`.
    Overlay(u32),
}

/// A world batch key and its sources, in the order the install appended them.
pub(crate) struct KeySources {
    pub(super) key: BatchKey,
    pub(super) layer: Option<DecalLayer>,
    pub(super) sources: Vec<Source>,
}

/// Every world batch key with its sources, and each world surface's key; built with the map's
/// batches and inserted at install.
#[derive(Resource, Default)]
pub(crate) struct WorldSources {
    keys: Vec<KeySources>,
    ids: BTreeMap<BatchKey, u32>,
    of_surface: Vec<u32>,
}

/// A world draw's batch key (its place in `WorldSources`) and cell (`None`: the key's whole
/// batch in one draw).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WorldDraw {
    pub(crate) key: u32,
    pub(crate) cell: Option<[i32; 3]>,
}

impl WorldSources {
    /// Notes that `source` went into the batch of `key`.
    pub(super) fn record(&mut self, key: &BatchKey, source: Source, layer: Option<DecalLayer>) {
        let next = self.keys.len() as u32;
        let id = *self.ids.entry(key.clone()).or_insert(next);
        if id == next {
            let key = key.clone();
            let sources = Vec::new();
            self.keys.push(KeySources {
                key,
                layer,
                sources,
            });
        }
        self.keys[id as usize].sources.push(source);
        if let Source::Surface(s) = source {
            let s = s as usize;
            if self.of_surface.len() <= s {
                self.of_surface.resize(s + 1, NONE);
            }
            self.of_surface[s] = id;
        }
    }
    /// Gives `surface`, which an edit appended to the map as `World::surfaces[index]`, the
    /// batch key the install gives a map face: one of the map's when it has it, else a new one.
    /// `cubemap` is the sample a static prop's faces reflect, `layer` the order of a static
    /// decal that has one.
    pub(crate) fn adopt(
        &mut self,
        index: usize,
        surface: &Surface,
        definition: &MaterialData,
        (cubemap, layer): (Option<usize>, Option<DecalLayer>),
    ) {
        let known = self.of_surface.get(index).is_some_and(|&k| k != NONE);
        if known || surface.indices.is_empty() {
            return;
        }
        let owner = match surface.background {
            true => Owner::SkyWorld,
            false => Owner::World,
        };
        let alone = layer.is_some() || mesh_build::sorts_alone(Some(definition));
        let last = self.keys.iter().map(|k| k.key.4).max().unwrap_or(0);
        let order = if alone { last + 1 } else { 0 };
        let material = surface.material.clone();
        let key = (owner, material, surface.lightmap, cubemap, order);
        self.record(&key, Source::Surface(index as u32), layer);
    }
    /// The tag of a draw of `key` holding `cell`, when `key` is a world batch.
    pub(super) fn draw(&self, key: &BatchKey, cell: Option<[i32; 3]>) -> Option<WorldDraw> {
        let key = *self.ids.get(key)?;
        Some(WorldDraw { key, cell })
    }
    /// The keys whose batches hold any of `surfaces`.
    pub(crate) fn keys_of(&self, surfaces: &[usize]) -> BTreeSet<u32> {
        let key = |s: &usize| self.of_surface.get(*s).copied().filter(|&k| k != NONE);
        surfaces.iter().filter_map(key).collect()
    }
    pub(crate) fn key(&self, id: u32) -> &KeySources {
        &self.keys[id as usize]
    }
}

/// The cell of a triangle: where its centroid falls.
fn cell(vertices: [&[f32; 3]; 3]) -> [i32; 3] {
    std::array::from_fn(|axis| {
        let sum = vertices.iter().map(|p| f64::from(p[axis])).sum::<f64>();
        ((sum / 3.) / CELL).floor() as i32
    })
}

impl Batch {
    /// The triangles (as index lists) of each cell, or `None` when the batch is inconsistent,
    /// a position is not finite or there are more than `cap` cells.
    pub(crate) fn cell_groups(&self, cap: usize) -> Option<BTreeMap<[i32; 3], Vec<u32>>> {
        if !self.consistent() || self.positions.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let mut groups = BTreeMap::<[i32; 3], Vec<u32>>::new();
        for triangle in self.indices.as_chunks::<3>().0 {
            let vertices = triangle.map(|i| self.positions.get(i as usize));
            let [Some(a), Some(b), Some(c)] = vertices else {
                return None;
            };
            groups
                .entry(cell([a, b, c]))
                .or_default()
                .extend_from_slice(triangle);
            if groups.len() > cap {
                return None;
            }
        }
        Some(groups)
    }
    /// Group whole triangles, never cut them at cell boundaries. Actual mesh
    /// bounds (including spanning triangles) remain the culling bounds.
    pub(super) fn spatial_chunks(self) -> Vec<Self> {
        let groups = self.cell_groups(MAX_CHUNKS).filter(|g| g.len() > 1);
        let Some(groups) = groups else {
            return vec![self];
        };
        let (cells, lists): (Vec<_>, Vec<_>) = groups.into_iter().unzip();
        let mut chunks = self.regroup(lists);
        for (chunk, cell) in chunks.iter_mut().zip(cells) {
            chunk.cell = Some(cell);
        }
        chunks
    }
}

#[cfg(test)]
mod tests {
    use super::{Source, WorldSources};
    use crate::rendering::Owner;

    fn key(material: &str) -> super::BatchKey {
        (Owner::World, material.into(), Some(0), None, 0)
    }

    /// Sources gather under their key in order, and each surface names its key.
    #[test]
    fn surfaces_name_the_keys_of_their_batches() {
        let mut sources = WorldSources::default();
        sources.record(&key("a"), Source::Surface(0), None);
        sources.record(&key("b"), Source::Surface(2), None);
        sources.record(&key("a"), Source::Overlay(0), None);
        sources.record(&key("a"), Source::Surface(3), None);
        let a = sources.draw(&key("a"), None).unwrap().key;
        let b = sources.draw(&key("b"), Some([1, 2, 3])).unwrap();
        assert_eq!(b.cell, Some([1, 2, 3]));
        assert_eq!(
            sources.key(a).sources,
            [Source::Surface(0), Source::Overlay(0), Source::Surface(3)]
        );
        assert_eq!(sources.keys_of(&[3, 2]), [a, b.key].into());
        assert!(
            sources.keys_of(&[1, 99]).is_empty(),
            "not drawn, or past the map"
        );
        assert!(sources.draw(&key("c"), None).is_none());
    }
}
