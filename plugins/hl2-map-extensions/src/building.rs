//! A building: every room built as a shell on its storey, with the holes that facades, doors
//! between rooms, stairs and ladders need through its walls, floors and ceilings;
//! then the rooms' fixtures.

pub(crate) mod outline;
use crate::Catalog;
use crate::fixtures;
use crate::format::{Panel, RoomKit};
use crate::geometry::{Aabb, Facing, Rect, rect_minus};
use crate::leaf::Leaf;
use crate::links;
use crate::placed::{Frame, place_opening};
use crate::plan::{Building, InteriorDoor, Panels, PlacedOpening, RoomFixture};
use crate::wall::Front;
use glam::{Vec2, Vec3};
use modkit_core::World;

const SOLID: u32 = 1;

/// One room's box and fixtures.
pub struct Level<'a> {
    pub inner: Aabb,
    pub fixtures: &'a [RoomFixture],
}

/// An opening through a facade: its box in the tangent plane, and the rise of its arch.
#[derive(Clone, Copy)]
pub struct Hole {
    pub rect: Rect,
    pub rise: Option<f32>,
}

/// What a facade cut: its outward facing, the plane of its inner face, how far behind its outer
/// face that is, and its holes in its tangent plane. A room wall in that plane takes the holes,
/// and its slab fills only what the map's own wall leaves open.
pub struct FacadeCut<'a> {
    pub facing: Facing,
    pub inner: f32,
    pub depth: f32,
    pub holes: &'a [Hole],
}

/// A hole through the floor at height `floor` and the ceiling under it.
pub struct Cutout {
    pub floor: f32,
    pub rect: Rect,
}

/// A room being built: its storey, box and fixtures, and the holes through its faces (each
/// face named by its inward facing).
struct Shell<'a> {
    outline: &'a [Vec2],
    id: &'a str,
    /// `building/storey/room`.
    path: String,
    storey: usize,
    inner: Aabb,
    panels: &'a Panels,
    fixtures: &'a [RoomFixture],
    partitions: &'a [crate::partitions::Partition],
    holes: Vec<(Facing, Rect)>,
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
    glows: &mut Vec<fixtures::Glow>,
) -> usize {
    let Some(reveal) = catalog.panel(&kit.reveal) else {
        return 0;
    };
    let mut shells = shells(building);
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
        for (n, door) in storey.doors.iter().enumerate() {
            let name = format!("{}_door_{s}_{n}", building.id);
            edits += interior_door(
                door,
                (s, storey.floor, name),
                (kit, reveal),
                catalog,
                &mut shells,
                (world, leaves),
            );
        }
        for shell in shells.iter().filter(|r| r.storey == s) {
            edits += build_shell(shell, (kit.slab, catalog), facades, world);
            edits += outline::walls(shell, catalog, world);
            edits += crate::partitions::build(shell.partitions, shell.inner, catalog, world);
        }
    }
    let levels: Vec<Level> = shells
        .iter()
        .map(|r| Level {
            inner: r.inner,
            fixtures: r.fixtures,
        })
        .collect();
    edits + fixtures::furnish(&building.id, &levels, catalog, world, glows)
}

fn holds(inner: Aabb, p: Vec2) -> bool {
    p.cmpge(inner.min.truncate()).all() && p.cmple(inner.max.truncate()).all()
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
        let Some(s) = floors.iter().position(|f| (f.0 - cut.floor).abs() < 0.5) else {
            continue;
        };
        let under = s.checked_sub(1).map_or(cut.floor, |b| floors[b].1);
        for shell in shells.iter_mut() {
            let room = footprint(shell.inner);
            let Some(hole) = clip(cut.rect, room) else {
                continue;
            };
            if shell.storey + 1 == s {
                shell.holes.push((Facing { axis: 2, sign: -1. }, hole));
            }
            if shell.storey != s {
                continue;
            }
            shell.holes.push((Facing { axis: 2, sign: 1. }, hole));
            let prism = Aabb {
                min: hole.min.extend(under),
                max: hole.max.extend(cut.floor),
            };
            for axis in 0..2 {
                for (sign, at) in [(1., hole.min[axis]), (-1., hole.max[axis])] {
                    // Along one of the room's walls the hole's side is that wall's panel.
                    let low = at <= room.min[axis];
                    let wall = (low || at >= room.max[axis])
                        .then(|| catalog.panel(&shell.panels.wall(axis, low).0))
                        .flatten();
                    let panel = wall.unwrap_or(reveal);
                    let facing = Facing { axis, sign };
                    world.surfaces.push(panel.box_face(facing, at, prism));
                    edits += 1;
                }
            }
        }
    }
    edits
}

/// A door between two rooms of a storey that face each other across a wall gap: the hole in
/// both walls, the gap's reveals and sill with a threshold under it, and the opening's
/// entities facing the first room.
fn interior_door(
    door: &InteriorDoor,
    (storey, floor, name): (usize, f32, String),
    (kit, reveal): (&RoomKit, &Panel),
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
    let opening = &door.opening;
    let bottom = floor + door.sill;
    let (ra, rb) = (shells[a].inner, shells[b].inner);
    // The axis the rooms face each other across, and the direction from the first room.
    let Some((axis, sign)) = (0..2).find_map(|axis| {
        if ra.max[axis] <= rb.min[axis] {
            Some((axis, 1.))
        } else if rb.max[axis] <= ra.min[axis] {
            Some((axis, -1.))
        } else {
            None
        }
    }) else {
        return 0;
    };
    let (near, far) = if sign > 0. {
        (ra.max[axis], rb.min[axis])
    } else {
        (ra.min[axis], rb.max[axis])
    };
    let hole = Rect {
        min: Vec2::new(door.at - opening.width / 2., bottom),
        max: Vec2::new(door.at + opening.width / 2., bottom + opening.height),
    };
    shells[a].holes.push((Facing { axis, sign: -sign }, hole));
    shells[b].holes.push((Facing { axis, sign }, hole));
    let along = 1 - axis;
    let mut gap = Aabb {
        min: Vec3::splat(near.min(far)),
        max: Vec3::splat(near.max(far)),
    };
    (gap.min[along], gap.max[along]) = (hole.min.x, hole.max.x);
    (gap.min.z, gap.max.z) = (hole.min.y, hole.max.y);
    let faces = [
        (
            reveal,
            Facing {
                axis: along,
                sign: 1.,
            },
            gap.min[along],
        ),
        (
            reveal,
            Facing {
                axis: along,
                sign: -1.,
            },
            gap.max[along],
        ),
        (reveal, Facing { axis: 2, sign: -1. }, gap.max.z),
        (sill, Facing { axis: 2, sign: 1. }, gap.min.z),
    ];
    for (panel, facing, at) in faces {
        world.surfaces.push(panel.box_face(facing, at, gap));
    }
    let first = world.brushes.len();
    let mut threshold = gap;
    (threshold.min.z, threshold.max.z) = (bottom - kit.slab, bottom);
    world.brushes.push(threshold.brush(SOLID));
    world
        .brush_side_materials
        .push(vec![sill.material.to_ascii_lowercase(); 6]);
    let listed = front(ra, Facing { axis, sign: -sign });
    label(world, &door.path, first, listed.frame(near));
    let frame = Frame {
        facing: Facing { axis, sign: -sign },
        span: (near.min(far), near.max(far)),
        depth_mid: (near + far) / 2.,
        face: near,
        inward: -sign,
        front: listed.facing,
    };
    let slot = PlacedOpening {
        opening: door.opening.clone(),
        at: [door.at, bottom],
        choices: door.choices.clone(),
    };
    5 + place_opening(&slot, (&frame, &name), catalog, world, leaves)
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
            let mut outer = Rect {
                min: Vec2::new(inner.min[x], inner.min[y]),
                max: Vec2::new(inner.max[x], inner.max[y]),
            };
            if !outline::span(shell.outline, facing, at, &mut outer) {
                continue;
            }
            let against: Vec<&FacadeCut> = facades
                .iter()
                .filter(|f| f.facing.axis == axis && f.facing.sign == -sign)
                .filter(|f| (f.inner - at).abs() < 0.5)
                .collect();
            let own = shell
                .holes
                .iter()
                .filter(|(f, _)| *f == facing)
                .map(|(_, r)| Hole {
                    rect: *r,
                    rise: None,
                });
            let holes: Vec<Hole> = against
                .iter()
                .flat_map(|f| f.holes.iter().copied())
                .chain(own)
                .filter_map(|h| clip(h.rect, outer).map(|rect| Hole { rect, rise: h.rise }))
                .collect();
            for rect in rect_minus(outer, &holes.iter().map(|h| h.rect).collect::<Vec<_>>()) {
                if let Some(surface) = outline::face(shell.outline, facing, at, rect, panel) {
                    world.surfaces.push(surface);
                    edits += 1;
                }
            }
            if thickness <= 0. {
                edits += arch_caps(&holes, (facing, at, panel), (sign, 0.), world);
                continue;
            }
            // Never out through the facade.
            let thickness = against.iter().fold(thickness, |t, f| t.min(f.depth));
            let mut slab = inner;
            (slab.min[axis], slab.max[axis]) = if sign > 0. {
                (at - thickness, at)
            } else {
                (at, at + thickness)
            };
            let mut pieces = vec![slab];
            for hole in &holes {
                let mut prism = slab.expanded(1.);
                (prism.min[x], prism.min[y]) = (hole.rect.min.x, hole.rect.min.y);
                (prism.max[x], prism.max[y]) = (hole.rect.max.x, hole.rect.max.y);
                pieces = pieces.into_iter().flat_map(|p| p.subtract(prism)).collect();
            }
            edits += arch_caps(&holes, (facing, at, panel), (sign, thickness), world);
            if !against.is_empty() {
                pieces = left_open(pieces, world);
            }
            let first = world.brushes.len();
            let footprint = if axis == 2 { shell.outline } else { &[] };
            add_slabs(pieces, footprint, panel, world);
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

fn add_slabs(pieces: Vec<Aabb>, footprint: &[Vec2], panel: &Panel, world: &mut World) {
    for brush in pieces
        .into_iter()
        .filter_map(|piece| outline::volume(piece, footprint))
    {
        world.brush_side_materials.push(vec![
            panel.material.to_ascii_lowercase();
            brush.planes.len()
        ]);
        world.brushes.push(brush);
    }
}

/// Fills the part of each arched opening above its arch in a room's wall face, and through its
/// slab when it has one: the face keeps the wall's own texture layout.
fn arch_caps(
    holes: &[Hole],
    (facing, at, panel): (Facing, f32, &Panel),
    (sign, thickness): (f32, f32),
    world: &mut World,
) -> usize {
    let (a, z) = facing.tangents();
    let mut edits = 0;
    for hole in holes {
        let Some(rise) = hole.rise else {
            continue;
        };
        let size = hole.rect.max - hole.rect.min;
        let middle = (hole.rect.min + hole.rect.max) / 2.;
        let mut origin = Vec3::ZERO;
        (origin[a], origin[z]) = (middle.x, middle.y);
        origin[facing.axis] = at;
        for outline in crate::arch::caps(size, rise) {
            let depth = if sign > 0. {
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
            if let Some(mut surface) =
                crate::arch::face(&corners, facing.normal(), Vec3::AXES[a], panel)
            {
                let texture = panel.texture();
                for v in &mut surface.vertices {
                    v.uv = texture.uv(v.position, facing);
                }
                world.surfaces.push(surface);
                edits += 1;
            }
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
