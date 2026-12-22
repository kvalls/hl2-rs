//! Doors between two rooms of a storey, through the wall between them: its sides are those of
//! the two rooms, which may bend.

use super::{FacadeCut, SOLID, Shell, front, label, outline};
use crate::Catalog;
use crate::angled::carve::{bounds_of, brush_vertices, minus};
use crate::format::{Panel, RoomKit};
use crate::geometry::{Aabb, Facing, Rect};
use crate::leaf::Leaf;
use crate::placed::{Frame, place_opening};
use crate::plan::{InteriorDoor, Storey};
use crate::wall::sides::Hole;
use glam::Vec2;
use modkit_core::{Brush, World};

/// The insides of all openings around a storey: nothing that fills a wall may stand in them.
pub(super) fn holes(storey: &Storey, facades: &[FacadeCut]) -> Vec<Brush> {
    let doors = storey.doors.iter().filter_map(InteriorDoor::volume);
    let outside = facades.iter().flat_map(|f| {
        let face = f.inner + f.facing.sign * f.depth;
        let own = f.placed.iter();
        own.filter_map(move |o| o.wall.volume(o.hole(), face))
    });
    doors.chain(outside).collect()
}

/// The hole in both walls, its sides and sill with a threshold under it, and the opening's
/// entities facing the first room.
pub(super) fn build(
    door: &InteriorDoor,
    (storey, name): (usize, String),
    (kit, reveal, holes): (&RoomKit, &Panel, &[Brush]),
    catalog: &Catalog,
    shells: &mut [Shell],
    (world, leaves): (&mut World, &mut Vec<Leaf>),
) -> usize {
    let find = |id: &str| shells.iter().position(|r| r.storey == storey && r.id == id);
    let (Some(a), Some(b)) = (find(&door.rooms[0]), find(&door.rooms[1])) else {
        return 0;
    };
    // The sill shows the first room's floor.
    let Some(sill) = catalog.panel(&shells[a].panels.floor) else {
        return 0;
    };
    let (wall, hole) = (&door.placed.wall, door.placed.hole());
    let out = door.outward;
    open(shells, (a, wall.facing), b, door);
    open(shells, (b, out), a, door);
    let sides = wall.sides(hole, |n| if n.z > 0. { sill } else { reveal });
    let mut edits = sides.len();
    world.surfaces.extend(sides);
    let first = world.brushes.len();
    let Rect { min, max } = hole.rect;
    let under = Hole::plain(Vec2::new(min.x, min.y - kit.slab), Vec2::new(max.x, min.y));
    for threshold in less(wall.solids(&under.outline()), holes) {
        push(world, threshold, sill);
    }
    edits += world.brushes.len() - first;
    let room = shells[a].inner;
    let listed = front(room, wall.facing);
    let near = hl2_map_edit::brush::side_at(room, out);
    label(world, &door.path, first, listed.frame(near));
    let frame = Frame {
        facing: wall.facing,
        depth_mid: door.placed.middle.at((min + max) / 2.),
        inward: wall.facing.sign,
        front: listed.facing,
    };
    edits + place_opening(&door.placed, (&frame, &name), catalog, world, leaves)
}

/// Opens the wall of room `at` that faces `facing`, into it, for a door to room `to`.
fn open(shells: &mut [Shell], (at, facing): (usize, Facing), to: usize, door: &InteriorDoor) {
    let (wall, hole) = (&door.placed.wall, door.placed.hole());
    if !wall.is_flat() {
        // Its slab is made for a wall of one thickness, and this one has several.
        let there = &shells[to];
        let keep_out = outline::volume(there.inner, there.outline);
        shells[at].keep_out.extend(keep_out);
        if !shells[at].outline.is_empty() {
            // Its own slabs may be thicker than the wall.
            let past = shells[at].panels.walls.iter().map(|w| w.1);
            let past = past.fold(0., f32::max) * 6. + 1.;
            let volume = wall.through(hole, wall.reach(hole.rect), past);
            shells[at].bent.extend(volume.map(|v| (facing, v)));
            return;
        }
    }
    let depth = wall.thinnest(hole.rect);
    shells[at].holes.push((facing, hole, depth));
}

/// Fills the wall around the doors of a storey that go through bent walls: the slabs of two
/// rooms that turn away from each other leave a space between them, open to the hole. The
/// building's own brushes start at `own`; until it is turned they alone are where it is.
pub(super) fn close(
    storey: &Storey,
    (kit, reveal, holes): (&RoomKit, &Panel, &[Brush]),
    shells: &[Shell],
    (world, own): (&mut World, usize),
) -> usize {
    let first = world.brushes.len();
    for door in storey.doors.iter().filter(|d| !d.placed.wall.is_flat()) {
        let hole = door.placed.hole();
        let (Rect { min, max }, by) = (hole.rect, kit.slab);
        let beside = [(min.x - by, min.x), (max.x, max.x + by)];
        let mut around: Vec<Vec<Vec2>> = beside
            .into_iter()
            .map(|(from, to)| (Vec2::new(from, min.y), Vec2::new(to, max.y + by)))
            .chain([(Vec2::new(min.x, max.y), Vec2::new(max.x, max.y + by))])
            .map(|(min, max)| Hole::plain(min, max).outline())
            .collect();
        if let Some(rise) = hole.rise {
            let middle = (min + max) / 2.;
            let caps = crate::arch::caps(max - min, rise);
            around.extend(caps.map(|cap| cap.map(|p| p + middle).to_vec()));
        }
        let new = world.brushes.len();
        for solid in around.iter().flat_map(|o| door.placed.wall.solids(o)) {
            let rooms = shells.iter();
            let rooms = rooms.filter_map(|s| outline::volume(s.inner, s.outline));
            let left = less(vec![solid], &rooms.collect::<Vec<_>>());
            for piece in left_of(less(left, holes), &world.brushes[own..]) {
                push(world, piece, reveal);
            }
        }
        let room = shells.iter().find(|s| s.id == door.rooms[0]);
        if let Some(room) = room {
            let near = hl2_map_edit::brush::side_at(room.inner, door.outward);
            let frame = front(room.inner, door.placed.wall.facing).frame(near);
            label(world, &door.path, new, frame);
        }
    }
    world.brushes.len() - first
}

/// What of `pieces` is outside the convex `volumes`.
pub(super) fn less(mut pieces: Vec<Brush>, volumes: &[Brush]) -> Vec<Brush> {
    for volume in volumes {
        pieces = pieces.into_iter().flat_map(|p| minus(p, volume)).collect();
    }
    pieces
}

/// What of `pieces` no brush that blocks the way stands in.
fn left_of(pieces: Vec<Brush>, brushes: &[Brush]) -> Vec<Brush> {
    let corners: Vec<_> = pieces.iter().flat_map(brush_vertices).collect();
    if corners.is_empty() {
        return Vec::new();
    }
    let reach = bounds_of(&corners);
    let meets = |b: &&Brush| {
        let blocks = b.contents & crate::compose::BLOCKS != 0 && !b.planes.is_empty();
        blocks
            && Aabb::enclosing(b)
                .is_none_or(|b| b.min.cmplt(reach.max).all() && reach.min.cmplt(b.max).all())
    };
    let solid: Vec<Brush> = brushes.iter().filter(meets).cloned().collect();
    less(pieces, &solid)
}

fn push(world: &mut World, brush: Brush, panel: &Panel) {
    debug_assert_eq!(brush.contents, SOLID);
    let sides = brush.planes.len();
    let material = panel.material.to_ascii_lowercase();
    world.brush_side_materials.push(vec![material; sides]);
    world.brushes.push(brush);
}
