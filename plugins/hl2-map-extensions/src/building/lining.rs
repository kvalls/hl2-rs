//! The solid and face of a floor, ceiling or wall that curves, standing off the room's box.

use super::doors::less;
use super::{Catalog, Shell, footprint, outline};
use crate::format::Panel;
use crate::geometry::{Aabb, Facing};
use crate::wall::sides::{Line, Wall};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, World};

/// Builds what of the shell curves, open where `holes` and its stairwells and hatches are.
pub(super) fn build(shell: &Shell, holes: &[Brush], catalog: &Catalog, world: &mut World) -> usize {
    let inner = shell.inner;
    let lining = shell.lining;
    let mut edits = 0;
    let rect =
        |min: Vec2, max: Vec2| vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    let room = footprint(inner);
    let ground = match shell.outline {
        [] => vec![rect(room.min, room.max)],
        outline => super::footprint::parts(outline),
    };
    let flats = [
        (&lining.floor, 1f32, inner.min.z, &shell.panels.floor),
        (&lining.ceiling, -1., inner.max.z, &shell.panels.ceiling),
    ];
    for (line, sign, at, panel) in flats {
        let Some((line, panel)) = line.as_ref().zip(catalog.panel(panel)) else {
            continue;
        };
        let facing = Facing { axis: 2, sign };
        let mut cut = holes.to_vec();
        let middle = (inner.min.z + inner.max.z) / 2.;
        for (hole_facing, hole, _) in &shell.holes {
            if *hole_facing == facing {
                let z = (at.min(middle) - 1., at.max(middle) + 1.);
                cut.push(crate::compose::prism(facing, z, hole.rect).brush(super::SOLID));
            }
        }
        edits += side((line, facing, at), (&ground, &cut), panel, world);
    }
    for (i, line) in lining.walls.iter().enumerate() {
        let (axis, low) = (i / 2, i % 2 == 0);
        let Some((line, panel)) = line
            .as_ref()
            .zip(catalog.panel(&shell.panels.wall(axis, low).0))
        else {
            continue;
        };
        let facing = Facing {
            axis,
            sign: if low { 1. } else { -1. },
        };
        let at = if low {
            inner.min[axis]
        } else {
            inner.max[axis]
        };
        let (x, y) = facing.tangents();
        let area = rect(
            Vec2::new(inner.min[x], inner.min[y]),
            Vec2::new(inner.max[x], inner.max[y]),
        );
        edits += side((line, facing, at), (&[area], holes), panel, world);
    }
    edits
}

/// One curved side: from the box's plane at `at` in to `line`, over the convex `parts`.
fn side(
    (line, facing, at): (&Line, Facing, f32),
    (parts, holes): (&[Vec<Vec2>], &[Brush]),
    panel: &Panel,
    world: &mut World,
) -> usize {
    let wall = Wall {
        facing,
        front: line.clone(),
        back: Line::flat(at),
    };
    let mut edits = 0;
    let (a, b) = facing.tangents();
    for part in parts {
        for brush in less(wall.solids(part), holes) {
            let sides = brush.planes.len();
            let material = panel.material.to_ascii_lowercase();
            world.brush_side_materials.push(vec![material; sides]);
            world.brushes.push(brush);
            edits += 1;
        }
        let shown = vec![true; part.len()];
        for (piece, _) in line.cut(part, &shown) {
            let inside = piece.iter().sum::<Vec2>() / piece.len() as f32;
            let normal = line
                .slope(inside)
                .normal(facing.normal(), facing)
                .normalize();
            let lift = |p: &Vec2| {
                let mut v = Vec3::ZERO;
                (v[a], v[b], v[facing.axis]) = (p.x, p.y, line.at(*p));
                v
            };
            let corners: Vec<Vec3> = piece.iter().map(lift).collect();
            let Some(mut part) = panel.face(&corners, normal, Vec3::AXES[a]) else {
                continue;
            };
            for v in &mut part.vertices {
                v.uv = panel.texture().uv(v.position, facing);
            }
            // Each straight piece is a face of its own: a lightmap chart is flat.
            holes.iter().for_each(|h| outline::cut_face(&mut part, h));
            if !part.indices.is_empty() {
                world.surfaces.push(part);
                edits += 1;
            }
        }
    }
    edits
}

/// The box a hole through the floors and ceilings of a storey pair goes through, as a wall that
/// faces up: from the upper floor's line to the lower ceiling's.
pub(super) fn slab(floor: f32, under: f32, above: Option<&Line>, below: Option<&Line>) -> Wall {
    let mut slab = Wall::flat(Facing { axis: 2, sign: 1. }, floor, under);
    if let Some(line) = above {
        slab.front = line.clone();
    }
    if let Some(line) = below {
        slab.back = line.clone();
    }
    slab
}

/// Whether a box's inside covers a place.
pub(super) fn over(inner: Aabb, at: Vec2) -> bool {
    at.cmpge(inner.min.truncate()).all() && at.cmple(inner.max.truncate()).all()
}
