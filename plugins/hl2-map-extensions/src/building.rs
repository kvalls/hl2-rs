//! A building: every room built as a shell on its storey, with the holes that facades, doors
//! between rooms, stairs and ladders need through its walls, floors and ceilings;
//! then the rooms' fixtures.

mod doors;
pub(crate) mod footprint;
mod lining;
pub(crate) mod outline;
use crate::Catalog;
use crate::fixtures;
use crate::format::{Panel, RoomKit};
use crate::geometry::{Aabb, Facing, Rect, rect_minus};
use crate::leaf::Leaf;
use crate::links;
use crate::plan::{Building, Panels, PlacedLink, PlacedOpening, RoomFixture};
use crate::wall::{Front, sides::Hole, sides::Wall};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, World};

const SOLID: u32 = 1;

/// One room's box and fixtures.
pub struct Level<'a> {
    pub inner: Aabb,
    pub fixtures: &'a [RoomFixture],
}

/// What a facade cut: its outward facing, the plane of its inner face, its wall
/// and its holes in its tangent plane. A room wall in that plane takes the holes,
/// and its slab fills only what the map's own wall leaves open.
pub struct FacadeCut<'a> {
    pub facing: Facing,
    pub inner: f32,
    /// From the plane of its face to that of its inner face.
    pub depth: f32,
    pub wall: &'a Wall,
    /// How far the facade goes.
    pub area: Rect,
    pub holes: &'a [Hole],
    pub placed: &'a [PlacedOpening],
}

impl FacadeCut<'_> {
    /// How thick a room's wall over `part` of its plane may be and not come out through the
    /// facade.
    fn holds(&self, part: Rect) -> f32 {
        let there = clip(part, self.area).map_or(self.depth, |r| self.wall.thinnest(r));
        there.min(self.depth)
    }
}

/// The slab behind one side of a room, the box `inner`, without its holes: `thickness` deep, or
/// what the facades in front of each part leave.
fn slab(
    (inner, facing, at): (Aabb, Facing, f32),
    thickness: f32,
    holes: &[Hole],
    against: &[&FacadeCut],
) -> Vec<Aabb> {
    let (x, y) = facing.tangents();
    let whole = Rect {
        min: Vec2::new(inner.min[x], inner.min[y]),
        max: Vec2::new(inner.max[x], inner.max[y]),
    };
    let stops = |run: usize| {
        let (lo, hi) = (whole.min[run], whole.max[run]);
        let mut stops = vec![lo, hi];
        for f in against {
            let ends = [f.area.min[run], f.area.max[run]].into_iter();
            stops.extend(ends.filter(|x| lo < *x && *x < hi));
            stops.extend(f.wall.bends(run, lo, hi));
        }
        stops.sort_by(f32::total_cmp);
        stops.dedup();
        stops
    };
    let (across, up) = (stops(0), stops(1));
    let mut parts = Vec::new();
    for x in across.windows(2) {
        for y in up.windows(2) {
            let part = Rect {
                min: Vec2::new(x[0], y[0]),
                max: Vec2::new(x[1], y[1]),
            };
            let holds = against.iter().map(|f| f.holds(part));
            parts.push((part, holds.fold(thickness, f32::min)));
        }
    }
    if parts.iter().all(|(_, t)| *t == parts[0].1) {
        parts = vec![(whole, parts[0].1)];
    }
    parts.retain(|(_, thick)| *thick > 0.);
    let boxes = parts.into_iter().map(|(part, thick)| {
        let back = at - facing.sign * thick;
        crate::compose::prism(facing, (at.min(back), at.max(back)), part)
    });
    let mut pieces: Vec<Aabb> = boxes.collect();
    for hole in holes {
        let mut prism = inner.expanded(thickness + 1.);
        (prism.min[x], prism.min[y]) = (hole.rect.min.x, hole.rect.min.y);
        (prism.max[x], prism.max[y]) = (hole.rect.max.x, hole.rect.max.y);
        pieces = pieces.into_iter().flat_map(|p| p.subtract(prism)).collect();
    }
    pieces
}

/// A hole through the floor at height `floor` and the ceiling under it.
pub struct Cutout {
    pub floor: f32,
    pub rect: Rect,
}

/// A room being built: its storey, box and fixtures, and the holes through its faces (each
/// face named by its inward facing).
struct Shell<'a> {
    lining: &'a crate::profile::Lining,
    outline: &'a [Vec2],
    id: &'a str,
    /// `building/storey/room`.
    path: String,
    storey: usize,
    inner: Aabb,
    panels: &'a Panels,
    fixtures: &'a [RoomFixture],
    partitions: &'a [crate::partitions::Partition],
    /// Each with how thick the wall is there.
    holes: Vec<(Facing, Hole, f32)>,
    /// What doors in walls that bend cut out of the sides of its outline that face so.
    bent: Vec<(Facing, Brush)>,
    /// The rooms behind those doors, which its slabs may not reach into.
    keep_out: Vec<Brush>,
}

/// The box around every room of the building.
pub fn bounds(building: &Building) -> Option<Aabb> {
    shells(building)
        .iter()
        .map(|s| s.inner)
        .reduce(|a, b| Aabb {
            min: a.min.min(b.min),
            max: a.max.max(b.max),
        })
}

fn shells(building: &Building) -> Vec<Shell<'_>> {
    let mut shells = Vec::new();
    for (s, storey) in building.storeys.iter().enumerate() {
        for room in &storey.rooms {
            shells.push(Shell {
                lining: &room.lining,
                outline: &room.outline,
                id: &room.id,
                path: format!("{}/{}", storey.path, room.id),
                storey: s,
                inner: Aabb {
                    min: Vec2::from(room.min).extend(storey.floor),
                    max: Vec2::from(room.max).extend(storey.ceiling),
                },
                panels: &room.panels,
                fixtures: &room.fixtures,
                partitions: &room.partitions,
                holes: Vec::new(),
                bent: Vec::new(),
                keep_out: Vec::new(),
            });
        }
    }
    shells
}

/// The inside of every room.
pub(crate) fn rooms(building: &Building) -> Vec<Aabb> {
    shells(building).iter().map(|s| s.inner).collect()
}

pub(crate) fn volumes(building: &Building) -> impl Iterator<Item = (Aabb, &[Vec2])> {
    shells(building).into_iter().map(|s| (s.inner, s.outline))
}

/// Builds the building's links, doors, rooms and fixtures; its doors' moving leaves go to
/// `leaves`.
pub(crate) fn build(
    building: &Building,
    (kit, catalog): (&RoomKit, &Catalog),
    facades: &[FacadeCut],
    leaves: &mut Vec<Leaf>,
    world: &mut World,
) -> usize {
    let Some(reveal) = catalog.panel(&kit.reveal) else {
        return 0;
    };
    let mut shells = shells(building);
    let own = world.brushes.len();
    let mut edits = 0;
    let mut cutouts = Vec::new();
    for (s, pair) in building.storeys.windows(2).enumerate() {
        for (n, link) in pair[0].links.iter().enumerate() {
            let origin = Vec2::new(link.origin[0], link.origin[1]);
            let Some(room) = shells
                .iter()
                .find(|r| r.storey == s && holds(r.inner, origin))
            else {
                continue;
            };
            let first = world.brushes.len();
            let site = links::Site {
                name: format!("{}_{}_{s}_{n}", building.id, link.link),
                span: (pair[0].ceiling, pair[1].floor),
                bounds: room.inner,
                levels: levels_of(&shells, (room, link), pair[1].floor),
            };
            edits += links::place(link, &site, catalog, world, &mut cutouts);
            let from_corner = measure(room.inner.min, [0, 1]);
            label(world, &link.path, first, from_corner);
        }
    }
    let floors: Vec<(f32, f32)> = building
        .storeys
        .iter()
        .map(|s| (s.floor, s.ceiling))
        .collect();
    edits += open_cutouts(&cutouts, &floors, &mut shells, (reveal, catalog), world);
    for (s, storey) in building.storeys.iter().enumerate() {
        let holes = doors::holes(storey, facades);
        for (n, door) in storey.doors.iter().enumerate() {
            let name = format!("{}_door_{s}_{n}", building.id);
            edits += doors::build(
                door,
                (s, name),
                (kit, reveal, &holes),
                catalog,
                &mut shells,
                (world, leaves),
            );
        }
        for shell in shells.iter().filter(|r| r.storey == s) {
            edits += build_shell(shell, (kit.slab, catalog), facades, world);
            edits += lining::build(shell, &holes, catalog, world);
            edits += outline::walls(shell, facades, catalog, world);
            edits += crate::partitions::build(shell.partitions, shell.inner, catalog, world);
        }
        edits += doors::close(storey, (kit, reveal, &holes), &shells, (world, own));
    }
    let levels: Vec<Level> = shells
        .iter()
        .map(|r| Level {
            inner: r.inner,
            fixtures: r.fixtures,
        })
        .collect();
    edits + fixtures::furnish(&building.id, &levels, catalog, world)
}

fn holds(inner: Aabb, p: Vec2) -> bool {
    lining::over(inner, p)
}

/// Where the foot and the top of a link from `room` stand, and the lowest its ceiling comes.
fn levels_of(shells: &[Shell], (room, link): (&Shell, &PlacedLink), top: f32) -> links::Levels {
    let origin = Vec2::new(link.origin[0], link.origin[1]);
    let forward = Vec2::from_angle(link.yaw.to_radians());
    let ceiling = room.lining.ceiling.as_ref();
    let span = footprint(room.inner);
    let lowest = ceiling.map_or(room.inner.max.z, |line| {
        let run = line.run();
        line.furthest((span.min[run], span.max[run]), -1.)
    });
    let mut upper = shells.iter().filter(|r| r.storey == room.storey + 1);
    let upper = upper.find(|r| holds(r.inner, origin));
    let foot = room.lining.floor_at(origin, room.inner.min.z);
    // Stairs arrive where they end: about twice as far along as they climb.
    let end = origin + forward * ((top - foot) * 1.5);
    let arrive = upper.map_or(top, |r| {
        let at = match link.ladder {
            true => origin,
            false => end.clamp(r.inner.min.truncate(), r.inner.max.truncate()),
        };
        r.lining.floor_at(at, top)
    });
    links::Levels {
        foot,
        arrive,
        under: lowest,
    }
}

fn clip(rect: Rect, to: Rect) -> Option<Rect> {
    let r = Rect {
        min: rect.min.max(to.min),
        max: rect.max.min(to.max),
    };
    r.min.cmplt(r.max).all().then_some(r)
}

fn footprint(inner: Aabb) -> Rect {
    Rect {
        min: inner.min.truncate(),
        max: inner.max.truncate(),
    }
}

/// Opens each cutout in the floor of the rooms it lands in and the ceiling of the rooms under
/// it, with reveals through the slab between (wall faces along a room's wall, which closes the
/// gap between its storeys' walls there).
fn open_cutouts(
    cutouts: &[Cutout],
    floors: &[(f32, f32)],
    shells: &mut [Shell],
    (reveal, catalog): (&Panel, &Catalog),
    world: &mut World,
) -> usize {
    let mut edits = 0;
    for cut in cutouts {
        let middle = (cut.rect.min + cut.rect.max) / 2.;
        let Some(s) = floors.iter().position(|f| (f.0 - cut.floor).abs() < 0.5) else {
            continue;
        };
        let under = s.checked_sub(1).map_or(cut.floor, |b| floors[b].1);
        let mut below = shells.iter().filter(|r| r.storey + 1 == s);
        let below = below.find(|r| holds(r.inner, middle));
        let below = below.and_then(|r| r.lining.ceiling.clone());
        for shell in shells.iter_mut() {
            let room = footprint(shell.inner);
            let Some(hole) = clip(cut.rect, room) else {
                continue;
            };
            if shell.storey + 1 == s {
                let ceiling = Facing { axis: 2, sign: -1. };
                shell
                    .holes
                    .push((ceiling, Hole::plain(hole.min, hole.max), 0.));
            }
            if shell.storey != s {
                continue;
            }
            let floor = Facing { axis: 2, sign: 1. };
            let hole = Hole::plain(hole.min, hole.max);
            shell.holes.push((floor, hole, 0.));
            let above = shell.lining.floor.as_ref();
            let slab = lining::slab(cut.floor, under, above, below.as_ref());
            let sides = slab.sides(hole, |n| {
                // Along one of the room's walls the hole's side is that wall's panel.
                let axis = n.abs().max_position();
                let wall = match n[axis] > 0. {
                    true => hole.rect.min[axis] <= room.min[axis],
                    false => hole.rect.max[axis] >= room.max[axis],
                };
                let wall = wall.then(|| catalog.panel(&shell.panels.wall(axis, n[axis] > 0.).0));
                wall.flatten().unwrap_or(reveal)
            });
            edits += sides.len();
            world.surfaces.extend(sides);
        }
    }
    edits
}

/// A room's six faces, inward, minus their holes; and a slab outside each (`slab` under the
/// floor and over the ceiling, walls their own thickness), cut around the holes, except where
/// the map's own wall stands behind a facade.
fn build_shell(
    shell: &Shell,
    (slab_thickness, catalog): (f32, &Catalog),
    facades: &[FacadeCut],
    world: &mut World,
) -> usize {
    let inner = shell.inner;
    let mut edits = 0;
    for axis in 0..3 {
        for sign in [1f32, -1.] {
            let at = if sign > 0. {
                inner.min[axis]
            } else {
                inner.max[axis]
            };
            let panels = shell.panels;
            let (id, thickness) = match (axis, sign > 0.) {
                (2, true) => (&panels.floor, slab_thickness),
                (2, false) => (&panels.ceiling, slab_thickness),
                (_, low) => {
                    let (id, thickness) = panels.wall(axis, low);
                    (id, *thickness)
                }
            };
            let Some(panel) = catalog.panel(id) else {
                continue;
            };
            let facing = Facing { axis, sign };
            let (x, y) = facing.tangents();
            // A footprint that bends both ways has all its sides built by `outline::walls`.
            if axis != 2 && !footprint::convex(shell.outline) {
                continue;
            }
            let lined = lined(shell, Facing { axis, sign });
            let mut outer = Rect {
                min: Vec2::new(inner.min[x], inner.min[y]),
                max: Vec2::new(inner.max[x], inner.max[y]),
            };
            if !outline::span(shell.outline, facing, at, &mut outer)
                || axis != 2 && outline::joined(shell, facing, outer, facades)
            {
                continue;
            }
            let against: Vec<&FacadeCut> = facades
                .iter()
                .filter(|f| f.facing.axis == axis && f.facing.sign == -sign)
                .filter(|f| (f.inner - at).abs() < 0.5)
                .collect();
            let all = openings(shell, facing, &against);
            let holes = all.iter().filter_map(|&(h, deep)| {
                clip(h.rect, outer).map(|rect| (Hole { rect, ..h }, deep))
            });
            let holes: Vec<(Hole, f32)> = holes.collect();
            let rects: Vec<Rect> = holes.iter().map(|(h, _)| h.rect).collect();
            let shown = if lined {
                Vec::new()
            } else {
                rect_minus(outer, &rects)
            };
            for rect in shown {
                if let Some(surface) = outline::face(shell.outline, facing, at, rect, panel) {
                    world.surfaces.push(surface);
                    edits += 1;
                }
            }
            for (hole, deep) in holes {
                let caps = (facing, at, panel, !lined);
                edits += arch_caps(hole, caps, thickness.min(deep), world);
            }
            if thickness <= 0. {
                continue;
            }
            // It goes on past the straight side of an outline, in the way of holes there.
            let all: Vec<Hole> = all.into_iter().map(|(hole, _)| hole).collect();
            let mut pieces = slab((inner, facing, at), thickness, &all, &against);
            if !against.is_empty() {
                pieces = left_open(pieces, world);
            }
            let first = world.brushes.len();
            let footprint = if axis == 2 { shell.outline } else { &[] };
            add_slabs(pieces, (footprint, &shell.keep_out), panel, world);
            let path = format!("{}/{}", shell.path, surface_key(facing));
            label(world, &path, first, {
                match axis {
                    2 => measure(inner.min, [x, y]),
                    _ => front(inner, facing).frame(at),
                }
            });
            edits += world.brushes.len() - first;
        }
    }
    edits
}

/// Whether that side of the shell curves, and `lining` builds its face.
fn lined(shell: &Shell, facing: Facing) -> bool {
    let low = facing.sign > 0.;
    match facing.axis {
        2 if low => shell.lining.floor.is_some(),
        2 => shell.lining.ceiling.is_some(),
        axis => shell.lining.walls[axis * 2 + usize::from(!low)].is_some(),
    }
}

/// The holes in a side of a shell, those of the facades it is behind too, each with how thick
/// the wall may be there.
fn openings(shell: &Shell, facing: Facing, against: &[&FacadeCut]) -> Vec<(Hole, f32)> {
    let own = shell
        .holes
        .iter()
        .filter(|(f, ..)| *f == facing)
        .map(|&(_, hole, depth)| (hole, depth));
    let deep = |hole: &Hole| {
        let holds = against.iter().map(|f| f.holds(hole.rect));
        (*hole, holds.fold(f32::INFINITY, f32::min))
    };
    against
        .iter()
        .flat_map(|f| f.holes.iter().map(deep))
        .chain(own)
        .collect()
}

fn add_slabs(
    pieces: Vec<Aabb>,
    (footprint, keep_out): (&[Vec2], &[Brush]),
    panel: &Panel,
    world: &mut World,
) {
    let pieces = pieces.into_iter();
    let pieces = pieces.flat_map(|piece| outline::volumes(piece, footprint));
    for brush in doors::less(pieces.collect(), keep_out) {
        world.brush_side_materials.push(vec![
            panel.material.to_ascii_lowercase();
            brush.planes.len()
        ]);
        world.brushes.push(brush);
    }
}

/// Fills the part of an arched opening above its arch in a room's wall face, and through its
/// slab when it has one: the face keeps the wall's own texture layout.
fn arch_caps(
    hole: Hole,
    (facing, at, panel, shown): (Facing, f32, &Panel, bool),
    thickness: f32,
    world: &mut World,
) -> usize {
    let (a, z) = facing.tangents();
    let mut edits = 0;
    let Some(rise) = hole.rise else {
        return 0;
    };
    let size = hole.rect.max - hole.rect.min;
    let middle = (hole.rect.min + hole.rect.max) / 2.;
    let mut origin = Vec3::ZERO;
    (origin[a], origin[z]) = (middle.x, middle.y);
    origin[facing.axis] = at;
    for outline in crate::arch::caps(size, rise) {
        let depth = if facing.sign > 0. {
            (-thickness, 0.)
        } else {
            (0., thickness)
        };
        if thickness > 0.
            && let Some(brush) =
                crate::geometry::polygon_brush(&outline, depth, facing, origin, SOLID)
        {
            let sides = brush.planes.len();
            world.brushes.push(brush);
            world
                .brush_side_materials
                .push(vec![panel.material.to_ascii_lowercase(); sides]);
            edits += 1;
        }
        let corners: Vec<Vec3> = outline
            .iter()
            .map(|p| origin + Vec3::AXES[a] * p.x + Vec3::Z * p.y)
            .collect();
        let face = panel.face(&corners, facing.normal(), Vec3::AXES[a]);
        if let Some(surface) = face.filter(|_| shown) {
            world.surfaces.push(surface);
            edits += 1;
        }
    }
    edits
}

/// What of `pieces` no brush that blocks the way stands in.
fn left_open(mut pieces: Vec<Aabb>, world: &World) -> Vec<Aabb> {
    use hl2_map_edit::brush::{bounds, find};
    let Some(reach) = pieces.iter().copied().reduce(|a, b| Aabb {
        min: a.min.min(b.min),
        max: a.max.max(b.max),
    }) else {
        return pieces;
    };
    for index in find(world, reach) {
        let blocks = world.brushes[index].contents & crate::compose::BLOCKS != 0;
        if let Some(solid) = bounds(world, index).filter(|_| blocks) {
            pieces = pieces.into_iter().flat_map(|p| p.subtract(solid)).collect();
        }
    }
    pieces
}

/// A rectangle from two corners in any order.
pub fn rect_of(a: Vec2, b: Vec2) -> Rect {
    Rect {
        min: a.min(b),
        max: a.max(b),
    }
}

/// The layout key of a room surface, by its inward facing.
fn surface_key(facing: Facing) -> String {
    match (facing.axis, facing.sign > 0.) {
        (2, true) => "floor".into(),
        (2, false) => "ceiling".into(),
        (axis, low) => format!(
            "wall_{}_{}",
            if low { "min" } else { "max" },
            ['x', 'y'][axis]
        ),
    }
}

/// A room's wall that faces `facing`, into the room, as seen from there.
fn front(inner: Aabb, facing: Facing) -> Front {
    let out = Facing {
        axis: facing.axis,
        sign: -facing.sign,
    };
    let footprint = (
        inner.min.truncate().to_array(),
        inner.max.truncate().to_array(),
    );
    Front::inside(out, footprint, inner.min.z)
}

/// A frame from `origin` along two world axes.
fn measure(origin: Vec3, [a, b]: [usize; 2]) -> modkit_core::Frame {
    modkit_core::Frame {
        origin,
        axes: [Vec3::AXES[a], Vec3::AXES[b]],
    }
}

/// Records the brushes added since `first` as made by the layout node at `path`.
fn label(world: &mut World, path: &str, first: usize, frame: modkit_core::Frame) {
    if world.brushes.len() > first {
        world.provenance.push(modkit_core::Provenance {
            path: path.to_owned(),
            brushes: first..world.brushes.len(),
            frame: Some(frame),
        });
    }
}
