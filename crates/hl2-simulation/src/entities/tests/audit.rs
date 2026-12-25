//! Which authored inputs of the installed campaign no entity takes: a list of what to build next.
use super::*;
use std::collections::BTreeMap;

/// Sends every output of every campaign map once and prints the ignored inputs, the most frequent
/// first, with the maps that send them. Animations are left out: no models are loaded.
#[test]
#[ignore = "requires an installed owned HL2 copy; prints a report"]
fn owned_campaign_inputs_nobody_takes() {
    let game = source_assets::install::discover().unwrap();
    let mut ignored = BTreeMap::<String, (usize, BTreeMap<String, usize>)>::new();
    let mut maps: Vec<_> = (std::fs::read_dir(game.join("hl2/maps")).unwrap())
        .filter_map(|file| file.unwrap().file_name().into_string().ok())
        .filter_map(|file| file.strip_suffix(".bsp").map(str::to_owned))
        .filter(|map| ["d1_", "d2_", "d3_"].iter().any(|p| map.starts_with(p)))
        .collect();
    maps.sort();
    for map in &maps {
        let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
        // d2_coast_02 is an empty stub in the installation.
        let Ok(world) = source_assets::bsp::Bsp::parse(&data).and_then(|b| b.world(map)) else {
            continue;
        };
        let mut scene = Scene::new(&world);
        for caller in 0..world.entities.len() {
            for output in scene.states[caller].outputs.clone() {
                let sent = Pending {
                    due: 0.,
                    sequence: 0,
                    target: output.target.clone(),
                    input: output.input.clone(),
                    parameter: output.parameter.clone(),
                    caller,
                    activator: caller,
                    opener: None,
                };
                let before = scene.diagnostics.unsupported.clone();
                for id in scene.targets(&world, &sent) {
                    let state = scene.states.get(id).cloned();
                    scene.deliver(&world, id, &sent, Vec3::ZERO);
                    if let Some(state) = state {
                        scene.states[id] = state;
                    }
                }
                scene.queue.clear();
                for (key, count) in &scene.diagnostics.unsupported {
                    let new = before.get(key) != Some(count) && !key.contains("animation:");
                    if new {
                        let entry = ignored.entry(key.clone()).or_default();
                        entry.0 += 1;
                        *entry.1.entry(map.clone()).or_default() += 1;
                    }
                }
            }
        }
    }
    let mut ignored: Vec<_> = ignored.into_iter().collect();
    ignored.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    for (key, (count, maps)) in ignored {
        let first = maps.keys().next().unwrap();
        println!("{count:5} {key} ({} maps from {first})", maps.len());
    }
}
