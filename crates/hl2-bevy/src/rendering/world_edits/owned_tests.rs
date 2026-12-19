//! A live rebuild against the batches a reload would make, on the owned station map.

use super::{Target, key_batch, split};
use crate::{Status, rendering::mesh_build::collect_map_batches};
use bevy::prelude::{Entity, Handle};
use std::collections::BTreeMap;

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
    let keys = sources.keys_of(&edited);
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
