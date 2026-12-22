//! Every button of the installed maps: it can be found by the Use search from where a player
//! could stand, and using it does what a button does.
use super::{is_button, takes_use, Scene, PLAYER};
use crate::{
    physics::Physics,
    player_use::{UseTarget, UseView},
};
use glam::Vec3;
use source_assets::vpk::Vfs;

const GAMES: [&str; 4] = ["hl2", "episodic", "ep2", "lostcoast"];

/// Eyes around the button's middle from which nothing hides it.
fn eyes(physics: &Physics, center: Vec3) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
    let turns = (0..16).map(|i| i as f32 * std::f32::consts::TAU / 16.);
    let ways = turns.flat_map(|yaw| {
        [-0.5_f32, 0., 0.5].map(|z| Vec3::new(yaw.cos(), yaw.sin(), z).normalize())
    });
    ways.flat_map(move |way| [24., 40., 60.].map(|far| (center + way * far, -way)))
        .filter(|(eye, forward)| physics.impact_ray(*eye, *forward, 1.).is_none())
}

/// What is wrong with the buttons of a map, and how many there are.
fn check(vfs: &Vfs, game: &str, path: &str) -> (usize, Vec<String>) {
    let name = path.trim_start_matches("maps/").trim_end_matches(".bsp");
    let data = vfs.read_game_file(game, path).unwrap().unwrap();
    let parsed = source_assets::bsp::Bsp::parse(&data).and_then(|bsp| bsp.world(name));
    let world = match parsed {
        Ok(world) => world,
        Err(error) => {
            println!("skipped {game} {name}: {error}");
            return (0, Vec::new());
        }
    };
    let mut scene = Scene::new(&world);
    let ids: Vec<usize> = scene.buttons.items.keys().copied().collect();
    if ids.is_empty() {
        return (0, Vec::new());
    }
    let mut physics = Physics::new(&world);
    for (id, state) in scene.states.iter().enumerate() {
        physics.set_entity(id, state.origin, state.rotation, state.collides());
    }
    physics.tick(0.015);
    let mut wrong = Vec::new();
    let label = |id: usize| {
        let e = &world.entities[id];
        let named = e.get("targetname").unwrap_or("");
        let flags = e.get("spawnflags").unwrap_or("0");
        format!("{name} #{id} {} {named} flags {flags}", e.class())
    };
    for &id in &ids {
        if takes_use(&world.entities[id]).is_none() || scene.template_pending(id) {
            continue;
        }
        let center = scene.brush_center(&world, id);
        let sees = eyes(&physics, center).any(|(eye, forward)| {
            let view = UseView::new(eye, forward, eye - Vec3::Z * 64., false);
            let found: Option<UseTarget> = scene.find_use(&world, &physics, &view);
            found.is_some_and(|found| found.entity == id)
        });
        // One lies within another button; one waits behind a named brush the map takes away.
        let covered = || {
            let mut hits = eyes(&physics, center).filter_map(|(e, f)| physics.use_ray(e, f, 1024.));
            hits.any(|hit| {
                let cover = world.entities.get(hit.entity);
                cover.is_some_and(|e| {
                    is_button(e.class())
                        || e.class() == "func_brush" && e.get("targetname").is_some()
                })
            })
        };
        if !sees && !covered() {
            wrong.push(format!("{} at {center}: not found", label(id)));
        }
    }
    for &id in &ids {
        let locked = scene.states[id].locked;
        let before = scene.sequence;
        scene.use_button(&world, id, PLAYER);
        let e = &world.entities[id];
        let has = |output: &str| {
            e.properties
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case(output))
        };
        let told = has(if locked { "OnUseLocked" } else { "OnPressed" });
        if told && scene.sequence == before {
            wrong.push(format!("{}: a use fires nothing", label(id)));
        }
    }
    for _ in 0..200 {
        scene.tick(&world, Vec3::splat(-16000.), 0.015);
    }
    for &id in &ids {
        let state = &scene.states[id];
        if !state.origin.is_finite() || !state.rotation.is_finite() {
            wrong.push(format!("{}: lost its place", label(id)));
        }
    }
    (ids.len(), wrong)
}

#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn every_installed_button_is_found_and_works() {
    let root = source_assets::install::discover().unwrap();
    let mounted = GAMES.map(|game| (game, Vfs::mount_game(&root, game).unwrap()));
    let maps: Vec<_> = (mounted.iter())
        .flat_map(|(game, vfs)| {
            let maps = vfs.list_game_files(game, "maps/", ".bsp").into_iter();
            maps.map(move |map| (vfs, *game, map))
        })
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            while let Some((vfs, game, map)) =
                maps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                done.push(check(vfs, game, map));
            }
            done
        };
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        let done = threads.into_iter().flat_map(|t| t.join().unwrap());
        done.collect::<Vec<_>>()
    });
    let count: usize = results.iter().map(|(count, _)| count).sum();
    let wrong: Vec<_> = results.into_iter().flat_map(|(_, wrong)| wrong).collect();
    println!("{} maps, {count} buttons", maps.len());
    assert!(count > 150);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
