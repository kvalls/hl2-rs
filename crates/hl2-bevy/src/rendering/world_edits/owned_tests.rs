//! A live rebuild against the batches a reload would make, on the owned station map.

use super::{Source, Target, key_batch, split};
use crate::{
    Status,
    rendering::{
        Owner,
        mesh_build::{BatchKey, collect_map_batches},
    },
};
use bevy::prelude::{Entity, Handle};
use std::collections::BTreeMap;

fn surfaces(indices: &[usize]) -> Vec<Source> {
    let each = indices.iter().map(|&i| Source::Surface(i as u32));
    each.collect()
}

/// A third of the station's map faces take another of its materials: each world batch, with
/// the appended surfaces adopted live, holds the triangles a reload of the painted map gives
/// its owner, material and lightmap page.
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn a_live_paint_batches_as_a_reload_would() {
    let root = source_assets::install::discover().unwrap();
    let mut map = crate::assets::load(&root, "hl2", "d1_trainstation_02").unwrap();
    // Overlays are not faces: a paint never touches them.
    std::sync::Arc::make_mut(&mut map.world).overlays.clear();
    let (_, _, mut sources) = collect_map_batches(&map, &Status::default(), false, true);
    let world = std::sync::Arc::make_mut(&mut map.world);
    let faces = world.surfaces.len() - map.decal_layers.len();
    let water = |m: &String| map.materials.get(m).is_some_and(|m| m.water.is_some());
    let paintable = |s: &modkit_core::Surface| s.lightmap.is_some() && !water(&s.material);
    let lit: Vec<usize> = (0..faces)
        .filter(|&i| paintable(&world.surfaces[i]))
        .collect();
    let names: Vec<String> = lit
        .iter()
        .map(|&i| world.surfaces[i].material.clone())
        .collect();
    let mut painted = Vec::new();
    for (n, &i) in lit.iter().enumerate().step_by(3) {
        let mut new = world.surfaces[i].clone();
        new.material = names[(n + 7) % names.len()].clone();
        world.surfaces[i].indices.clear();
        painted.push(new);
    }
    assert!(painted.len() > 20, "{} painted", painted.len());
    let mut live = world.clone();
    // The load lists decals last; a live edit appends after them.
    world.surfaces.splice(faces..faces, painted.iter().cloned());
    let first = live.surfaces.len();
    live.surfaces.extend(painted);
    for (index, surface) in live.surfaces.iter().enumerate().skip(first) {
        let definition = &map.materials[&surface.material];
        sources.adopt(
            Source::Surface(index as u32),
            surface,
            definition,
            (None, None),
        );
    }
    let (after, ..) = collect_map_batches(&map, &Status::default(), false, true);
    // Blended surfaces are numbered anew by each load: compared by material, not by key.
    let of_world = |key: &BatchKey| matches!(key.0, Owner::World | Owner::SkyWorld);
    let mut reloaded = BTreeMap::new();
    for (key, batch) in after.iter().filter(|(key, _)| of_world(key)) {
        let (name, page) = (key.1.clone(), key.2);
        *reloaded.entry((name, page)).or_insert(0) += batch.indices.len() / 3;
    }
    let all: Vec<usize> = (0..live.surfaces.len()).collect();
    let mut drawn = BTreeMap::new();
    for key in sources.keys_of(&surfaces(&all)) {
        let key = sources.key(key);
        let triangles = key_batch(key, &live, &map.materials).indices.len() / 3;
        if triangles > 0 {
            *drawn.entry((key.key.1.clone(), key.key.2)).or_insert(0) += triangles;
        }
    }
    let differ: Vec<_> = (drawn.iter())
        .filter(|(key, n)| reloaded.get(*key) != Some(n))
        .collect();
    assert!(differ.is_empty(), "{differ:?}");
}

/// Every other triangle of a third of the map's surfaces is taken out; the live rebuild of
/// each key, shared among its install draws by cell, holds the triangles a fresh collection
/// of the edited map gives each (key, cell).
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn a_live_rebuild_gives_each_draw_the_triangles_a_reload_would() {
    let root = source_assets::install::discover().unwrap();
    let config = hl2_ui::config::Config::default();
    let mut map = crate::assets::load_with_config(
        &root,
        "hl2",
        "d1_trainstation_02",
        Default::default(),
        true,
        &config,
    )
    .unwrap();
    let (before, _, sources) = collect_map_batches(&map, &Status::default(), false, true);
    let mut targets = BTreeMap::<u32, Vec<Target>>::new();
    for (key, batch) in &before {
        if let Some(tag) = sources.draw(key, batch.cell) {
            let target = (Entity::PLACEHOLDER, tag.cell, Handle::default());
            targets.entry(tag.key).or_default().push(target);
        }
    }
    let chunked = targets.values().filter(|t| t.len() > 1).count();
    assert!(chunked > 0, "the station has partitioned world keys");
    let world = std::sync::Arc::make_mut(&mut map.world);
    let edited: Vec<usize> = (0..world.surfaces.len()).step_by(3).collect();
    for &s in &edited {
        let surface = &mut world.surfaces[s];
        let kept = surface
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .step_by(2)
            .flatten()
            .copied();
        surface.indices = kept.collect();
    }
    let (after, ..) = collect_map_batches(&map, &Status::default(), false, true);
    let reloaded: BTreeMap<_, usize> = after
        .iter()
        .filter_map(|(key, batch)| {
            let tag = sources.draw(key, batch.cell)?;
            Some(((tag.key, tag.cell), batch.indices.len() / 3))
        })
        .collect();
    let keys = sources.keys_of(&surfaces(&edited));
    assert!(keys.len() > 10, "{} keys", keys.len());
    let mut regrouped = 0;
    for key in keys {
        let draws = &targets[&key];
        let batch = key_batch(sources.key(key), &map.world, &map.materials);
        let live: Vec<_> = split(batch, draws)
            .iter()
            .map(|c| c.indices.len() / 3)
            .collect();
        let reload: Vec<_> = reloaded.iter().filter(|((k, _), _)| *k == key).collect();
        let total = |counts: &mut dyn Iterator<Item = usize>| counts.sum::<usize>();
        let reload_total = total(&mut reload.iter().map(|(_, n)| **n));
        assert_eq!(total(&mut live.iter().copied()), reload_total, "key {key}");
        // Where the reload still chunks the key, each draw holds its cell's triangles; a
        // reload that merges a now one-cell key into one draw draws the same triangles.
        if reload.iter().any(|((_, cell), _)| cell.is_none()) && draws.len() > 1 {
            regrouped += 1;
            continue;
        }
        for (draw, count) in draws.iter().zip(&live) {
            let expected = reloaded.get(&(key, draw.1)).copied().unwrap_or(0);
            assert_eq!(*count, expected, "key {key} cell {:?}", draw.1);
        }
    }
    println!("keys merged into one draw by a reload: {regrouped}");
}
