//! Storeys inside one room: the slabs between them, cut where the room's stairs and ladders
//! pass, then those links, every storey's fixtures, and one bake of all the room's faces.

use crate::Catalog;
use crate::fixtures::{self, Lighting};
use crate::format::{Panel, Room, RoomFixture, RoomKit};
use crate::geometry::{Aabb, Facing, Rect, box_face, quad, rect_minus};
use crate::links;
use glam::{Vec2, Vec3};
use modkit_core::World;

const SOLID: u32 = 1;

/// One storey's inner box and its fixtures.
pub struct Level<'a> {
    pub inner: Aabb,
    pub fixtures: &'a [RoomFixture],
}

/// A hole through the slab whose top is the floor at `floor`.
pub struct Cutout {
    pub floor: f32,
    pub rect: Rect,
}

/// The room's storeys from the bottom: the first starts at the room's floor and ends under the
/// first slab, the last ends at the room's ceiling.
pub fn levels<'a>(room: &'a Room, kit: &RoomKit) -> Vec<Level<'a>> {
    let whole = Aabb::from_bounds([room.min, room.max]);
    let mut levels = Vec::with_capacity(room.storeys.len() + 1);
    let (mut floor, mut fixtures) = (whole.min.z, &room.fixtures[..]);
    for storey in &room.storeys {
        let mut inner = whole;
        (inner.min.z, inner.max.z) = (floor, storey.floor - kit.slab);
        levels.push(Level { inner, fixtures });
        (floor, fixtures) = (storey.floor, &storey.fixtures[..]);
    }
    let mut inner = whole;
    inner.min.z = floor;
    levels.push(Level { inner, fixtures });
    levels
}

/// Builds the storeys, stairs, ladders and fixtures of `room`, whose walls, floor and ceiling
/// start at surface `first`, and bakes all of them.
pub fn build(
    room: &Room,
    kit: &RoomKit,
    catalog: &Catalog,
    first: usize,
    world: &mut World,
) -> usize {
    let levels = levels(room, kit);
    let bounds = Aabb::from_bounds([room.min, room.max]);
    let mut cutouts = Vec::new();
    let mut edits = 0;
    for (n, link) in room.links.iter().enumerate() {
        let at = links::Site {
            name: format!("{}_{}_{n}", room.id, link.link),
            levels: &levels,
            bounds,
        };
        edits += links::place(link, &at, catalog, world, &mut cutouts);
    }
    let mut occluders = Vec::new();
    for (i, storey) in room.storeys.iter().enumerate() {
        let under = match i {
            0 => &room.ceiling_panel,
            _ => &room.storeys[i - 1].ceiling_panel,
        };
        let top = storey.floor_panel.as_deref().unwrap_or(&kit.floor);
        let bottom = under.as_deref().unwrap_or(&kit.ceiling);
        let panels = (
            catalog.panel(top),
            catalog.panel(bottom),
            catalog.panel(&kit.reveal),
        );
        let (Some(top), Some(bottom), Some(reveal)) = panels else {
            continue;
        };
        let mut slab = bounds;
        (slab.min.z, slab.max.z) = (storey.floor - kit.slab, storey.floor);
        let outer = Rect {
            min: slab.min.truncate(),
            max: slab.max.truncate(),
        };
        let holes: Vec<Rect> = cutouts
            .iter()
            .filter(|c| (c.floor - storey.floor).abs() < 0.5)
            .map(|c| Rect {
                min: c.rect.min.max(outer.min),
                max: c.rect.max.min(outer.max),
            })
            .filter(|h| h.min.cmplt(h.max).all())
            .collect();
        edits += build_slab(slab, &holes, [top, bottom, reveal], world, &mut occluders);
    }
    let lighting = Lighting {
        ambient: Vec3::from(kit.ambient),
        occluders: &occluders,
    };
    let surfaces = first..world.surfaces.len();
    edits + fixtures::furnish(&room.id, &levels, catalog, (surfaces, lighting), world)
}

/// One slab: floor on top, ceiling under, reveals around its holes (none against a wall), and
/// its brush pieces around the holes, which also shadow the bake.
fn build_slab(
    slab: Aabb,
    holes: &[Rect],
    [top, bottom, reveal]: [&Panel; 3],
    world: &mut World,
    occluders: &mut Vec<Aabb>,
) -> usize {
    let outer = Rect {
        min: slab.min.truncate(),
        max: slab.max.truncate(),
    };
    let mut edits = 0;
    for rect in rect_minus(outer, holes) {
        let up = Facing { axis: 2, sign: 1. };
        let down = Facing { axis: 2, sign: -1. };
        world
            .surfaces
            .push(quad(&top.material, up, slab.max.z, rect, top.repeat));
        world.surfaces.push(quad(
            &bottom.material,
            down,
            slab.min.z,
            rect,
            bottom.repeat,
        ));
        edits += 2;
    }
    let mut pieces = vec![slab];
    for hole in holes {
        let prism = Aabb {
            min: hole.min.extend(slab.min.z),
            max: hole.max.extend(slab.max.z),
        };
        pieces = pieces.into_iter().flat_map(|p| p.subtract(prism)).collect();
        for axis in 0..2 {
            for (sign, at) in [(1., hole.min[axis]), (-1., hole.max[axis])] {
                if at <= slab.min[axis] || at >= slab.max[axis] {
                    continue;
                }
                let facing = Facing { axis, sign };
                world
                    .surfaces
                    .push(box_face(&reveal.material, facing, at, prism, reveal.repeat));
                edits += 1;
            }
        }
    }
    for piece in &pieces {
        world.brushes.push(piece.brush(SOLID));
        world
            .brush_side_materials
            .push(vec![top.material.to_ascii_lowercase(); 6]);
    }
    edits += pieces.len();
    occluders.extend(pieces);
    edits
}

/// A rectangle's corners as given, in any order.
pub fn rect_of(a: Vec2, b: Vec2) -> Rect {
    Rect {
        min: a.min(b),
        max: a.max(b),
    }
}
