//! A convex footprint uses the same edges for carving, slabs and the inside wall faces.
use super::{Catalog, Panel, SOLID, Shell};
use crate::geometry::{Aabb, Facing, Rect, polygon_brush};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Surface, World};

const UP: Facing = Facing { axis: 2, sign: 1. };

fn edges(p: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}

pub(crate) fn checked(room: &crate::layout::Room) -> Result<Vec<Vec2>, String> {
    let p: Vec<_> = room.outline.iter().copied().map(Vec2::from).collect();
    if p.is_empty() {
        return Ok(p);
    }
    if !(3..=32).contains(&p.len())
        || p.iter().copied().reduce(Vec2::min) != Some(room.min.into())
        || p.iter().copied().reduce(Vec2::max) != Some(room.max.into())
    {
        return Err("outline needs 3 to 32 points spanning min and max".into());
    }
    for (a, b) in edges(&p) {
        let d = b - a;
        if d.length() < 1.
            || p.iter()
                .any(|&v| v != a && v != b && d.perp_dot(v - a) <= 0.)
            || p.iter().filter(|&&v| v == a).count() != 1
        {
            return Err(
                "outline must be strictly convex and counterclockwise with distinct corners".into(),
            );
        }
    }
    Ok(p)
}

fn clipped(p: &[Vec2], rect: Rect, z: f32) -> Vec<Vec3> {
    let slab = Aabb {
        min: rect.min.extend(z - 1.),
        max: rect.max.extend(z + 1.),
    };
    let points: Vec<_> = p.iter().map(|v| v.extend(z)).collect();
    hl2_map_edit::polygon::inside(&points, &slab.brush(SOLID).planes)
}

pub(crate) fn volume(b: Aabb, p: &[Vec2]) -> Option<Brush> {
    if p.is_empty() {
        return Some(b.brush(SOLID));
    }
    let rect = Rect {
        min: b.min.truncate(),
        max: b.max.truncate(),
    };
    let poly: Vec<_> = clipped(p, rect, 0.)
        .into_iter()
        .map(Vec3::truncate)
        .collect();
    polygon_brush(&poly, (b.min.z, b.max.z), UP, Vec3::ZERO, SOLID)
}

pub(super) fn face(
    p: &[Vec2],
    facing: Facing,
    at: f32,
    rect: Rect,
    panel: &Panel,
) -> Option<Surface> {
    if p.is_empty() || facing.axis != 2 {
        return Some(panel.quad(facing, at, rect));
    }
    let points = clipped(p, rect, at);
    let mut face = crate::arch::face(&points, facing.normal(), Vec3::X, panel)?;
    let texture = panel.texture();
    for v in &mut face.vertices {
        v.uv = texture.uv(v.position, facing);
    }
    Some(face)
}

pub(super) fn span(p: &[Vec2], facing: Facing, at: f32, rect: &mut Rect) -> bool {
    let axis = facing.axis;
    if p.is_empty() || axis == 2 {
        return true;
    }
    let Some((a, b)) = edges(p).find(|(a, b)| a[axis] == at && b[axis] == at) else {
        return false;
    };
    rect.min.x = a.min(b)[1 - axis];
    rect.max.x = a.max(b)[1 - axis];
    true
}

/// The axial spans already have their openings. For each oblique wall use
/// the style of the side it faces most nearly, and meet its neighbours at the bisectors.
pub(super) fn walls(shell: &Shell, catalog: &Catalog, world: &mut World) -> usize {
    let p = shell.outline;
    let mut edits = 0;
    let z = (shell.inner.min.z, shell.inner.max.z);
    let outward = |a: Vec2, b: Vec2| -(b - a).normalize().perp();
    for (i, (a, b)) in edges(p).enumerate() {
        if a.x == b.x || a.y == b.y {
            continue;
        }
        let n = outward(a, b);
        let axis = usize::from(n.y.abs() > n.x.abs());
        let (id, t) = shell.panels.wall(axis, n[axis] < 0.);
        let Some(panel) = catalog.panel(id) else {
            continue;
        };
        let corners = [a.extend(z.0), b.extend(z.0), b.extend(z.1), a.extend(z.1)];
        if let Some(face) = crate::arch::face(&corners, (-n).extend(0.), (a - b).extend(0.), panel)
        {
            world.surfaces.push(face);
            edits += 1;
        }
        if *t <= 0. {
            continue;
        }
        let joint = |other: Vec2| (n + other) * (*t / (1. + n.dot(other)));
        let start = a + joint(outward(p[(i + p.len() - 1) % p.len()], a));
        let end = b + joint(outward(b, p[(i + 2) % p.len()]));
        if let Some(brush) = polygon_brush(&[a, start, end, b], z, UP, Vec3::ZERO, SOLID) {
            world.brush_side_materials.push(vec![
                panel.material.to_ascii_lowercase();
                brush.planes.len()
            ]);
            world.brushes.push(brush);
            edits += 1;
        }
    }
    edits
}
