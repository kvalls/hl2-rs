//! The test file of curving rooms: sealed from inside, and its floors can be stood on.

use crate::MapExtensions;
use glam::Vec3;
use modkit_core::World;
use modkit_core::world_extension::WorldExtension;

const FILE: &str = include_str!("../game-tests/curved/curved_ext.jsonc");
/// The south-west corner the file is laid out from.
const AT: Vec3 = Vec3::new(-3700., -1000., 1200.);

fn built() -> World {
    let extensions = MapExtensions::parse(crate::DESCRIPTORS, &[FILE]).unwrap();
    let mut world = World::default();
    let dark = extensions.dark();
    dark.extend("hl2", "d1_trainstation_02", &mut world, &crate::NO_MODELS);
    world
}

fn fraction(world: &World, from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> (f32, bool) {
    let hit = world.trace(from, to, mins, maxs);
    (hit.fraction, hit.start_solid)
}

/// Whether a look that no brush stops still ends on a face.
fn seen(world: &World, from: Vec3, way: Vec3) -> bool {
    world.surfaces.iter().any(|s| {
        s.indices.as_chunks::<3>().0.iter().any(|t| {
            let [a, b, c] = t.map(|i| s.vertices[i as usize].position);
            let (ab, ac) = (b - a, c - a);
            let p = way.cross(ac);
            let det = ab.dot(p);
            if det.abs() < 1e-6 {
                return false;
            }
            let t = from - a;
            let u = t.dot(p) / det;
            let q = t.cross(ab);
            let v = way.dot(q) / det;
            u >= -1e-3 && v >= -1e-3 && u + v <= 1.001 && ac.dot(q) / det > 0.
        })
    })
}

/// A look from inside a room ends on something solid, in every direction.
#[test]
fn nothing_leads_out_of_the_curved_rooms() {
    let world = built();
    let places = [
        [40., 120., 64.],
        [200., 112., 64.],
        [340., 60., 64.],
        [200., 30., 64.],
        [200., 200., 64.],
        [-100., 120., 64.],
        [500., 120., 64.],
        [700., 100., 64.],
        [200., -100., 64.],
        [200., 340., 64.],
        [-60., 120., 220.],
        [700., 100., 200.],
    ];
    let mut open = Vec::new();
    for place in places {
        let from = AT + Vec3::from(place);
        for i in 0..4000 {
            let z = 1. - (i as f32 + 0.5) / 2000.;
            let turn = i as f32 * 2.399_963;
            let flat = (1. - z * z).sqrt();
            let way = Vec3::new(turn.cos() * flat, turn.sin() * flat, z);
            let (hit, inside) = fraction(&world, from, from + way * 3000., Vec3::ZERO, Vec3::ZERO);
            assert!(!inside, "{place:?} is in something solid");
            if hit >= 1. && !seen(&world, from, way) {
                open.push((place, way));
            }
        }
    }
    assert!(
        open.is_empty(),
        "{}: {:?}",
        open.len(),
        &open[..open.len().min(8)]
    );
}

/// The player's hull, dropped over a grid of each floor, lands within a step of it.
#[test]
fn the_curved_floors_can_be_stood_on() {
    let world = built();
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
    // The wavy room's hump, and the loft's beside its stairwell.
    for (x, y, floor, hump) in [(198., 112., 0., 16.), (-98., 120., 136., 24.)] {
        for step in -6..=6 {
            let from = AT + Vec3::new(x + step as f32 * 8., y, floor + 26.);
            let to = from - Vec3::Z * 96.;
            let (hit, inside) = fraction(&world, from, to, mins, maxs);
            assert!(!inside, "{from}: stuck");
            let height = from.z - hit * 96. - AT.z - floor;
            assert!((-0.1..=hump + 0.1).contains(&height), "{from}: {height}");
        }
    }
}

/// A file read again builds what it built.
#[test]
fn the_curved_rooms_build_the_same_every_time() {
    assert_eq!(
        crate::tests::digest(&built()),
        crate::tests::digest(&built())
    );
}

/// Where a player walking from `feet` towards `yaw` for `ticks` is, and the highest it was.
fn walked(world: &World, feet: Vec3, yaw: f32, ticks: usize) -> (Vec3, f32) {
    let mut player = modkit_core::movement::Player::new(feet + Vec3::Z * 64.);
    let input = modkit_core::movement::Input {
        forward: 1.,
        yaw: yaw.to_radians(),
        ..Default::default()
    };
    let mut highest = feet.z;
    for _ in 0..ticks {
        player.step(input, world, 0.015);
        highest = highest.max(player.feet.z);
    }
    (player.feet, highest)
}

/// Walking crosses the swell of the wavy room's floor and climbs the stairs to the loft. The
/// ladder is an entity that only a game drives.
#[test]
fn a_player_walks_the_curved_floor_and_the_stairs() {
    let world = built();
    let (end, highest) = walked(&world, Vec3::new(-3670., -880., 1201.), 0., 110);
    assert!(
        end.x > -3420. && highest > 1208.,
        "floor: {end} up to {highest}"
    );

    // The stairs' foot is too near the wall to stand before it: start on the third step.
    let (end, _) = walked(&world, Vec3::new(-3880., -964., 1225.), 90., 110);
    assert!(end.z > 1330., "stairs: {end}");
}
