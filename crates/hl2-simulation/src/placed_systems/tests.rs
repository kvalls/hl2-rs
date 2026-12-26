use super::*;
use glam::Vec3;
use modkit_core::Entity;

fn entity(keys: &[(&str, &str)]) -> Entity {
    Entity {
        properties: (keys.iter())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    }
}

fn bolt(active: &str) -> Entity {
    entity(&[
        ("classname", CLASS),
        ("targetname", "bolt"),
        ("effect_name", "Portal_Lightning_01"),
        ("start_active", active),
        ("origin", "10 0 0"),
        ("angles", "0 90 0"),
        ("cpoint1", "END"),
    ])
}

fn world(entities: Vec<Entity>) -> World {
    World {
        entities,
        ..Default::default()
    }
}

fn end() -> Entity {
    entity(&[
        ("classname", "info_target"),
        ("targetname", "end"),
        ("origin", "50 60 70"),
    ])
}

#[test]
fn a_system_starts_with_the_map_and_follows_its_points() {
    let nameless = entity(&[("classname", CLASS), ("start_active", "1")]);
    let mut world = world(vec![bolt("1"), end(), nameless]);
    world.background_entities = vec![0];
    assert_eq!(
        names(&world).into_iter().collect::<Vec<_>>(),
        ["portal_lightning_01"]
    );
    let mut scene = Scene::new(&world);
    let playing: Vec<_> = scene.placed_systems().collect();
    let [p] = playing[..] else {
        panic!("one with a name: {}", playing.len());
    };
    assert_eq!(p.system, "portal_lightning_01");
    assert!(p.sky && p.placed && !p.stopped);
    assert_eq!(p.points.count, 2);
    assert_eq!(p.points.points[1].origin, Vec3::new(50., 60., 70.));
    let forward = p.points.points[0].rotation * Vec3::X;
    assert!(forward.abs_diff_eq(Vec3::Y, 1e-5), "{forward}");
    scene.states[1].origin = Vec3::Z;
    let moved = scene.placed_systems().next().unwrap().points;
    assert_eq!(moved.points[1].origin, Vec3::Z);
    // Its entity removed: the runtime lets the last particles finish.
    scene.states[0].killed = true;
    assert_eq!(scene.placed_systems().count(), 0);
}

#[test]
fn start_and_stop_make_a_new_system_each_time() {
    let world = world(vec![bolt("0"), end()]);
    let mut scene = Scene::new(&world);
    assert_eq!(scene.placed_systems().count(), 0);
    let key = |scene: &Scene| {
        let p = scene.placed_systems().next().unwrap();
        (p.key, p.stopped)
    };
    assert!(scene.placed_system_input(&world, 0, "start"));
    let first = key(&scene);
    assert!(!first.1);
    // Already running: the same one.
    assert!(scene.placed_system_input(&world, 0, "start"));
    assert_eq!(key(&scene), first);
    assert!(scene.placed_system_input(&world, 0, "stop"));
    assert_eq!(key(&scene), (first.0, true));
    assert!(scene.placed_system_input(&world, 0, "start"));
    let second = key(&scene);
    assert!(second.0 != first.0 && !second.1);
    assert!(!scene.placed_system_input(&world, 0, "toggle"));
}

/// What the installed maps' systems ask for and do not get.
const UNSUPPORTED: [&str; 2] = ["Collision via traces", "Color Light From Control Point"];
/// Names that no file of the manifest has: the original draws nothing for them either.
const UNKNOWN: [&str; 1] = ["grenade_explode_core"];

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn every_placed_system_of_the_installed_maps_runs() {
    use crate::pcf_runtime::{load, ControlPoints, Point, Runtime, View};
    let root = source_assets::install::discover().unwrap();
    let mut unsupported = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    let mut ran = 0;
    for game in ["hl2", "episodic", "ep2", "lostcoast"] {
        let Ok(maps) = std::fs::read_dir(root.join(game).join("maps")) else {
            continue;
        };
        let maps = maps.map(|e| e.unwrap().path());
        let entities = maps
            .filter(|p| p.extension().is_some_and(|e| e == "bsp"))
            .filter_map(|p| source_assets::bsp::read_entities(&p).ok())
            .flatten();
        let placed = names(&world(entities.collect()));
        let vfs = source_assets::vpk::Vfs::mount_game(&root, game).unwrap();
        let (library, errors) = load(&vfs, &placed);
        unknown.extend(errors);
        // Two points apart, each looking another way.
        let mut points = ControlPoints::placed(Point::new(Vec3::ZERO, glam::Quat::IDENTITY));
        for number in [1, 2] {
            let turned = glam::Quat::from_rotation_z(number as f32);
            points.set(
                number,
                Point::new(Vec3::splat(number as f32 * 200.), turned),
            );
        }
        for name in placed.iter().filter(|n| library.systems.contains_key(*n)) {
            let mut runtime = Runtime::default();
            runtime.start(1, name, points, &library);
            let (mut most, mut drawn) = (0, 0);
            for step in 0..600 {
                runtime.simulate(1. / 60., &library, None);
                most = most.max(runtime.diagnostics.particles);
                if step % 30 == 0 {
                    let view = View {
                        eye: Vec3::new(-300., 0., 30.),
                        direction: Vec3::X,
                    };
                    let quads = runtime.draw(&view, &library);
                    drawn += quads.len();
                    let corners = quads.iter().flat_map(|q| q.positions);
                    assert!(corners.into_iter().all(Vec3::is_finite), "{name}");
                }
            }
            println!("{game} {name}: {most} particles, {drawn} quads");
            unsupported.extend(runtime.diagnostics.unsupported.into_keys());
            assert!(most > 0, "{name} makes particles within ten seconds");
            ran += 1;
        }
    }
    println!("{ran} ran; {unsupported:?}; {unknown:?}");
    assert!(ran > 90, "{ran}");
    assert_eq!(unsupported.into_iter().collect::<Vec<_>>(), UNSUPPORTED);
    assert_eq!(unknown.len(), UNKNOWN.len());
    assert!((unknown.iter().zip(UNKNOWN)).all(|(error, name)| error.contains(name)));
}
