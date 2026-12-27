//! Where characters may walk in what a building adds: points on its floors, through its doors
//! and openings and up its stairs. The game drops each to the ground, keeps those a character
//! fits at and links them into the map's node graph.

use crate::Catalog;
use crate::geometry::{Facing, Rect};
use crate::plan::{Building, PlacedLink, Storey};
use glam::{Vec2, Vec3};

/// Between floor points: under twice a character's width, so none misses a doorway by much.
const APART: f32 = 56.;
/// From a wall to the first floor point.
const INSET: f32 = 20.;
/// How far either side of an opening its points stand.
const APPROACH: f32 = 40.;
/// Where a route leaves a facade for the map's own ground.
const OUTDOORS: [f32; 2] = [40., 120.];

/// A facade opening: the facing of its wall, the planes of its two sides and its rectangle.
pub(crate) type Opening = (Facing, (f32, f32), Rect);

pub(crate) fn points(building: &Building, openings: &[Opening], catalog: &Catalog) -> Vec<Vec3> {
    let mut points = Vec::new();
    for (s, storey) in building.storeys.iter().enumerate() {
        floors(storey, &mut points);
        doors(storey, &mut points);
        if let Some(above) = building.storeys.get(s + 1) {
            for link in storey.links.iter().filter(|link| !link.ladder) {
                stairs(link, (storey.floor, above.floor), catalog, &mut points);
            }
        }
    }
    for &opening in openings {
        through(opening, &mut points);
    }
    for facade in &building.facades {
        points.extend(facade.stairs.iter().flat_map(|flight| flight.tops()));
    }
    points
}

/// From `low` to `high` at most [`APART`] apart, both ends included.
fn spread(low: f32, high: f32) -> impl Iterator<Item = f32> {
    let (low, high) = match high - low > INSET * 2. {
        true => (low + INSET, high - INSET),
        false => ((low + high) / 2., (low + high) / 2.),
    };
    let steps = ((high - low) / APART).ceil().max(0.) as usize;
    (0..=steps).map(move |n| low + (high - low) * n as f32 / steps.max(1) as f32)
}

fn floors(storey: &Storey, points: &mut Vec<Vec3>) {
    for room in &storey.rooms {
        for x in spread(room.min[0], room.max[0]) {
            let column = spread(room.min[1], room.max[1]);
            points.extend(column.map(|y| Vec3::new(x, y, storey.floor)));
        }
    }
}

fn doors(storey: &Storey, points: &mut Vec<Vec3>) {
    for door in &storey.doors {
        let gap = door.gap();
        let middle = ((gap.min + gap.max) / 2.).with_z(gap.min.z);
        let mut across = Vec3::ZERO;
        let axis = door.outward.axis;
        across[axis] = (gap.max[axis] - gap.min[axis]) / 2. + APPROACH;
        points.extend([middle - across, middle, middle + across]);
    }
}

/// Points either side of a facade opening, and out on the ground before it.
fn through((facing, depth, rect): Opening, points: &mut Vec<Vec3>) {
    let (a, b) = facing.tangents();
    let mut middle = Vec3::ZERO;
    (middle[a], middle[b]) = ((rect.min.x + rect.max.x) / 2., rect.min.y);
    let (inner, face) = match facing.sign > 0. {
        true => depth,
        false => (depth.1, depth.0),
    };
    let mut at = |plane: f32| {
        let mut point = middle;
        point[facing.axis] = plane;
        points.push(point);
    };
    at(inner - facing.sign * APPROACH);
    at((inner + face) / 2.);
    for out in OUTDOORS {
        at(face + facing.sign * out);
    }
}

/// Every other step of the flight from `foot` to `arrive`, and where it starts and ends.
fn stairs(
    link: &PlacedLink,
    (foot, arrive): (f32, f32),
    catalog: &Catalog,
    points: &mut Vec<Vec3>,
) {
    let Some(kit) = catalog.stairs(&link.link) else {
        return;
    };
    let rise = arrive - foot;
    let steps = (rise / kit.max_rise).ceil().max(1.) as usize;
    let (sin, cos) = link.yaw.to_radians().sin_cos();
    let forward = Vec2::new(cos.round(), sin.round());
    let origin = Vec2::new(link.origin[0], link.origin[1]);
    let at = |along: f32, z: f32| (origin + forward * along).extend(z);
    let length = steps as f32 * kit.tread;
    points.push(at(-INSET, foot));
    points.extend((0..steps).step_by(2).map(|n| {
        let z = foot + rise * (n + 1) as f32 / steps as f32;
        at((n as f32 + 0.5) * kit.tread, z)
    }));
    points.extend([
        at(length + INSET, arrive),
        at(length + APPROACH * 2., arrive),
    ]);
}
