use crate::compose::BLOCKS;
use crate::geometry::{Aabb, axis_of};
use glam::Vec3;
use hl2_map_edit::polygon;
use modkit_core::{Brush, Plane, World};

const CUT_MATERIAL: &str = "tools/toolsnodraw";
const EPS: f32 = 0.02;

struct Volume<'a> {
    planes: &'a [Plane],
    corners: &'a [Vec3],
    bounds: Aabb,
}

#[derive(Clone)]
struct Piece {
    planes: Vec<Plane>,
    materials: Vec<String>,
}

pub(super) fn subtract(world: &mut World, volume: &Brush) -> Vec<usize> {
    if volume.planes.is_empty() {
        return Vec::new();
    }
    let corners = brush_vertices(volume);
    if corners.is_empty() || !has_volume(&corners) {
        return Vec::new();
    }
    let volume = Volume {
        planes: &volume.planes,
        corners: &corners,
        bounds: bounds_of(&corners),
    };
    let original_count = world.brushes.len();
    let mut intersecting = Vec::new();
    for index in 0..original_count {
        let contents = world.brushes[index].contents;
        let Some(pieces) = subtract_one(world, index, &volume) else {
            continue;
        };
        intersecting.push(index);
        apply(world, index, contents, pieces);
    }
    intersecting
}

/// What of a brush is outside a convex volume.
pub(crate) fn minus(brush: Brush, volume: &Brush) -> Vec<Brush> {
    let mut alone = World::default();
    alone.brush_side_materials.push(Vec::new());
    alone.brushes.push(brush);
    subtract(&mut alone, volume);
    alone.brushes.retain(|b| !b.planes.is_empty());
    alone.brushes
}

fn subtract_one(world: &World, index: usize, volume: &Volume) -> Option<Vec<Piece>> {
    let brush = world.brushes.get(index)?;
    if brush.planes.is_empty() || brush.contents & BLOCKS == 0 {
        return None;
    }
    let bounds = Aabb::enclosing(brush);
    if bounds.is_some_and(|b| !overlaps(b, volume.bounds)) {
        return None;
    }
    if separated(volume.corners, &brush.planes) {
        return None;
    }
    if bounds.is_some_and(|b| separated(&corners_of(b), volume.planes)) {
        return None;
    }
    let points = brush_vertices(brush);
    if points.is_empty() || !has_volume(&points) {
        return None;
    }
    if bounds.is_none() {
        let b = bounds_of(&points);
        if !overlaps(b, volume.bounds) || separated(&corners_of(b), volume.planes) {
            return None;
        }
    }
    if separated(&points, volume.planes) {
        return None;
    }
    let materials = world.brush_side_materials.get(index).map(Vec::as_slice);
    let original = original_piece(brush, materials);
    let pieces = carve(original, volume)?;
    let finished = pieces.into_iter().filter_map(finish_piece).collect();
    Some(finished)
}

fn apply(world: &mut World, index: usize, contents: u32, pieces: Vec<Piece>) {
    pad_materials(world);
    let mut pieces = pieces.into_iter();
    let Some(first) = pieces.next() else {
        world.brushes[index] = Brush {
            planes: Vec::new(),
            contents: 0,
        };
        world.brush_side_materials[index].clear();
        return;
    };
    world.brushes[index] = Brush {
        planes: first.planes,
        contents,
    };
    world.brush_side_materials[index] = first.materials;
    for piece in pieces {
        world.brushes.push(Brush {
            planes: piece.planes,
            contents,
        });
        world.brush_side_materials.push(piece.materials);
    }
}

fn pad_materials(world: &mut World) {
    if world.brush_side_materials.len() < world.brushes.len() {
        world
            .brush_side_materials
            .resize(world.brushes.len(), Vec::new());
    }
}

fn original_piece(brush: &Brush, materials: Option<&[String]>) -> Piece {
    let materials = (0..brush.planes.len())
        .map(|i| {
            materials
                .and_then(|m| m.get(i))
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    Piece {
        planes: brush.planes.clone(),
        materials,
    }
}

fn carve(original: Piece, volume: &Volume) -> Option<Vec<Piece>> {
    let volume_planes = volume.planes;
    // polygon_brush puts its perimeter in winding order, followed by the two
    // ends. Split off the ends first so the joints stop at floor and ceiling.
    let (rim, cuts) = if volume_planes.len() > 6 {
        volume_planes.split_at(volume_planes.len() - 2)
    } else {
        (&[][..], volume_planes)
    };
    let mut rest = original;
    let mut pieces = Vec::new();
    let border = arch_border(rim, volume.corners);
    for &plane in cuts.iter().chain(&border) {
        let points = vertices_of(&rest.planes);
        if points.is_empty() {
            return None;
        }
        let (lo, hi) = heights(&points, &plane);
        if hi <= EPS {
            continue;
        }
        if lo >= -EPS {
            return None;
        }
        let opposite = Plane {
            normal: -plane.normal,
            distance: -plane.distance,
        };
        let outside = clipped(&rest, opposite);
        if has_volume(&vertices_of(&outside.planes)) {
            pieces.push(outside);
        }
        rest = clipped(&rest, plane);
    }
    if !rim.is_empty() {
        let mut intersection = rest.planes.clone();
        intersection.extend_from_slice(rim);
        if !has_volume(&vertices_of(&intersection)) {
            return None;
        }
        pieces.extend(mitres(&rest, rim));
    } else if !has_volume(&vertices_of(&rest.planes)) {
        return None;
    }
    Some(pieces)
}

/// Keep the wedge joints local to the window. A vertical arch starts with
/// the sill and has a jamb on each side. A horizontal room has no sill.
fn arch_border(rim: &[Plane], points: &[Vec3]) -> Vec<Plane> {
    if rim.first().is_none_or(|p| p.normal.z > -0.9999) {
        return Vec::new();
    }
    let side = rim[1].normal;
    [Vec3::Z, Vec3::NEG_Z, side, -side]
        .map(|normal| {
            let distance = points
                .iter()
                .map(|p| normal.dot(*p))
                .fold(f32::NEG_INFINITY, f32::max);
            Plane {
                normal,
                distance: distance + 16.,
            }
        })
        .to_vec()
}

/// Divide the outside of a convex polygon at the angle bisectors. Each
/// adjacent pair uses the same joint plane with opposite signs.
fn mitres(slab: &Piece, rim: &[Plane]) -> Vec<Piece> {
    let mut parts = Vec::new();
    let points = vertices_of(&slab.planes);
    for (i, &edge) in rim.iter().enumerate() {
        if heights(&points, &edge).1 <= EPS {
            continue;
        }
        let mut part = clipped(
            slab,
            Plane {
                normal: -edge.normal,
                distance: -edge.distance,
            },
        );
        for j in [(i + rim.len() - 1) % rim.len(), (i + 1) % rim.len()] {
            let delta = rim[j].normal - edge.normal;
            part = clipped(
                &part,
                Plane {
                    normal: delta.normalize(),
                    distance: (rim[j].distance - edge.distance) / delta.length(),
                },
            );
        }
        parts.push(part);
    }
    parts
}

fn clipped(piece: &Piece, plane: Plane) -> Piece {
    let mut planes = piece.planes.clone();
    planes.push(plane);
    let mut materials = piece.materials.clone();
    materials.push(CUT_MATERIAL.to_owned());
    Piece { planes, materials }
}

fn finish_piece(piece: Piece) -> Option<Piece> {
    let points = vertices_of(&piece.planes);
    if points.is_empty() || !has_volume(&points) {
        return None;
    }
    let bounds = bounds_of(&points);
    Some(with_bevels(piece, bounds))
}

fn with_bevels(mut piece: Piece, bounds: Aabb) -> Piece {
    for axis in 0..3 {
        for sign in [-1f32, 1.] {
            let distance = if sign > 0. {
                bounds.max[axis]
            } else {
                -bounds.min[axis]
            };
            let existing = piece
                .planes
                .iter()
                .position(|p| is_axis_normal(p.normal, axis, sign));
            if let Some(i) = existing {
                if piece.planes[i].distance > distance {
                    piece.planes[i].distance = distance;
                }
            } else {
                piece.planes.push(Plane {
                    normal: Vec3::AXES[axis] * sign,
                    distance,
                });
                piece.materials.push(CUT_MATERIAL.to_owned());
            }
        }
    }
    piece
}

fn vertices_of(planes: &[Plane]) -> Vec<Vec3> {
    let brush = Brush {
        planes: planes.to_vec(),
        contents: 0,
    };
    brush_vertices(&brush)
}

pub(super) fn brush_vertices(brush: &Brush) -> Vec<Vec3> {
    let mut points = Vec::new();
    for i in 0..brush.planes.len() {
        points.extend(polygon::side(brush, i));
    }
    points
}

fn heights(points: &[Vec3], plane: &Plane) -> (f32, f32) {
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for &p in points {
        let height = plane.normal.dot(p) - plane.distance;
        lo = lo.min(height);
        hi = hi.max(height);
    }
    (lo, hi)
}

pub(super) fn bounds_of(points: &[Vec3]) -> Aabb {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for &p in points {
        min = min.min(p);
        max = max.max(p);
    }
    Aabb { min, max }
}

fn has_volume(points: &[Vec3]) -> bool {
    if points.len() < 4 {
        return false;
    }
    let p0 = points[0];
    let p1 = points
        .iter()
        .copied()
        .max_by(|a, b| {
            (*a - p0)
                .length_squared()
                .total_cmp(&(*b - p0).length_squared())
        })
        .unwrap();
    let axis = p1 - p0;
    if axis.length_squared() < 1e-8 {
        return false;
    }
    let p2 = points
        .iter()
        .copied()
        .max_by(|a, b| {
            let da = (*a - p0).cross(axis).length_squared();
            let db = (*b - p0).cross(axis).length_squared();
            da.total_cmp(&db)
        })
        .unwrap();
    let normal = (p2 - p0).cross(axis);
    let area = normal.length();
    if area < 1e-6 {
        return false;
    }
    let furthest = points
        .iter()
        .map(|p| normal.dot(*p - p0).abs())
        .fold(0f32, f32::max);
    furthest / area > EPS * 0.5
}

fn separated(points: &[Vec3], planes: &[Plane]) -> bool {
    planes.iter().any(|plane| {
        points
            .iter()
            .all(|&p| plane.normal.dot(p) - plane.distance >= -EPS)
    })
}

fn overlaps(a: Aabb, b: Aabb) -> bool {
    (0..3).all(|axis| a.min[axis] < b.max[axis] - EPS && a.max[axis] > b.min[axis] + EPS)
}

fn corners_of(bounds: Aabb) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        Vec3::new(
            if i & 1 == 0 {
                bounds.min.x
            } else {
                bounds.max.x
            },
            if i & 2 == 0 {
                bounds.min.y
            } else {
                bounds.max.y
            },
            if i & 4 == 0 {
                bounds.min.z
            } else {
                bounds.max.z
            },
        )
    })
}

fn is_axis_normal(normal: Vec3, axis: usize, sign: f32) -> bool {
    axis_of(normal) == Some(axis) && normal[axis] * sign > 0.
}

#[cfg(test)]
mod tests;
