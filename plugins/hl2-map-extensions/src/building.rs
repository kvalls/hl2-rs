//! A building: every room built as a shell on its storey, with the holes that facades, doors
//! between rooms, stairs and ladders need through its walls, floors and ceilings; then the
//! rooms' fixtures and one bake of all of it.

use crate::Catalog;
use crate::fixtures::{self, Lighting};
use crate::format::{Building, InteriorDoor, Panel, PlacedOpening, RoomFixture, RoomKit};
use crate::geometry::{Aabb, Facing, Rect, box_face, quad, rect_minus};
use crate::links;
use crate::placed::{Frame, place_opening};
use glam::{Vec2, Vec3};
use modkit_core::World;

const SOLID: u32 = 1;

/// One room's box and fixtures.
pub struct Level<'a> {
    pub inner: Aabb,
    pub fixtures: &'a [RoomFixture],
}

/// What a facade cut: its outward facing, the plane of its inner face, and its holes in its
/// tangent plane. A room wall in that plane takes the holes and has no slab of its own.
pub struct FacadeCut<'a> {
    pub facing: Facing,
    pub inner: f32,
    pub holes: &'a [Rect],
}

/// A hole through the floor at height `floor` and the ceiling under it.
pub struct Cutout {
    pub floor: f32,
    pub rect: Rect,
}

/// A room being built: its storey, box and fixtures, and the holes through its faces (each
/// face named by its inward facing).
struct Shell<'a> {
    id: &'a str,
    storey: usize,
    inner: Aabb,
    fixtures: &'a [RoomFixture],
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
                id: &room.id,
                storey: s,
                inner: Aabb {
                    min: Vec2::from(room.min).extend(storey.floor),
                    max: Vec2::from(room.max).extend(storey.ceiling),
                },
                fixtures: &room.fixtures,
                holes: Vec::new(),
            });
        }
    }
    shells
}

/// Builds the building's links, doors, rooms and fixtures, and bakes them.
pub fn build(
    building: &Building,
    kit: &RoomKit,
    facades: &[FacadeCut],
    catalog: &Catalog,
    world: &mut World,
) -> usize {
    let (Some(reveal), Some(walls)) = (catalog.panel(&kit.reveal), catalog.panel(&kit.walls))
    else {
        return 0;
    };
    let first = world.surfaces.len();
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
            let site = links::Site {
                name: format!("{}_{}_{s}_{n}", building.id, link.link),
                span: (pair[0].ceiling, pair[1].floor),
                bounds: room.inner,
            };
            edits += links::place(link, &site, catalog, world, &mut cutouts);
        }
    }
    let floors: Vec<(f32, f32)> = building
        .storeys
        .iter()
        .map(|s| (s.floor, s.ceiling))
        .collect();
    edits += open_cutouts(&cutouts, &floors, &mut shells, (reveal, walls), world);
    let mut occluders = Vec::new();
    for (s, storey) in building.storeys.iter().enumerate() {
        let floor = storey.floor_panel.as_deref().unwrap_or(&kit.floor);
        let ceiling = storey.ceiling_panel.as_deref().unwrap_or(&kit.ceiling);
        let (Some(floor), Some(ceiling)) = (catalog.panel(floor), catalog.panel(ceiling)) else {
            continue;
        };
        for (n, door) in storey.doors.iter().enumerate() {
            let name = format!("{}_door_{s}_{n}", building.id);
            let kit = (kit, reveal, floor);
            edits += interior_door(
                door,
                (s, storey.floor, name),
                kit,
                catalog,
                &mut shells,
                world,
            );
        }
        for shell in shells.iter().filter(|r| r.storey == s) {
            let panels = ShellPanels {
                floor,
                ceiling,
                walls,
                slab: kit.slab,
            };
            edits += build_shell(shell, &panels, facades, world, &mut occluders);
        }
    }
    let levels: Vec<Level> = shells
        .iter()
        .map(|r| Level {
            inner: r.inner,
            fixtures: r.fixtures,
        })
        .collect();
    let lighting = Lighting {
        ambient: Vec3::from(kit.ambient),
        occluders: &occluders,
    };
    let surfaces = first..world.surfaces.len();
    edits + fixtures::furnish(&building.id, &levels, catalog, (surfaces, lighting), world)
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
    (reveal, walls): (&Panel, &Panel),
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
                    let on_wall = at <= room.min[axis] || at >= room.max[axis];
                    let panel = if on_wall { walls } else { reveal };
                    let facing = Facing { axis, sign };
                    world
                        .surfaces
                        .push(box_face(&panel.material, facing, at, prism, panel.repeat));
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
    (kit, reveal, sill): (&RoomKit, &Panel, &Panel),
    catalog: &Catalog,
    shells: &mut [Shell],
    world: &mut World,
) -> usize {
    let find = |id: &str| shells.iter().position(|r| r.storey == storey && r.id == id);
    let (Some(a), Some(b)) = (find(&door.rooms[0]), find(&door.rooms[1])) else {
        return 0;
    };
    let Some(opening) = catalog.opening(&door.opening) else {
        return 0;
    };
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
        min: Vec2::new(door.at - opening.width / 2., floor),
        max: Vec2::new(door.at + opening.width / 2., floor + opening.height),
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
        world
            .surfaces
            .push(box_face(&panel.material, facing, at, gap, panel.repeat));
    }
    let mut threshold = gap;
    (threshold.min.z, threshold.max.z) = (floor - kit.slab, floor);
    world.brushes.push(threshold.brush(SOLID));
    world
        .brush_side_materials
        .push(vec![sill.material.to_ascii_lowercase(); 6]);
    let frame = Frame {
        facing: Facing { axis, sign: -sign },
        depth_mid: (near + far) / 2.,
    };
    let slot = PlacedOpening {
        opening: door.opening.clone(),
        at: [door.at, floor],
    };
    5 + place_opening(&slot, (&frame, &name), catalog, world)
}

/// The panels of one storey's rooms and the slab thickness under floors and over ceilings.
struct ShellPanels<'a> {
    floor: &'a Panel,
    ceiling: &'a Panel,
    walls: &'a Panel,
    slab: f32,
}

/// A room's six faces, inward, minus their holes; and a slab outside each (walls the
/// thickness of their panel), cut around the holes, except where a facade's brushes stand.
fn build_shell(
    shell: &Shell,
    panels: &ShellPanels,
    facades: &[FacadeCut],
    world: &mut World,
    occluders: &mut Vec<Aabb>,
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
            let (panel, thickness) = match (axis, sign > 0.) {
                (2, true) => (panels.floor, panels.slab),
                (2, false) => (panels.ceiling, panels.slab),
                _ => (panels.walls, panels.walls.thickness),
            };
            let facing = Facing { axis, sign };
            let (x, y) = facing.tangents();
            let outer = Rect {
                min: Vec2::new(inner.min[x], inner.min[y]),
                max: Vec2::new(inner.max[x], inner.max[y]),
            };
            let against: Vec<&FacadeCut> = facades
                .iter()
                .filter(|f| f.facing.axis == axis && f.facing.sign == -sign)
                .filter(|f| (f.inner - at).abs() < 0.5)
                .collect();
            let own = shell
                .holes
                .iter()
                .filter(|(f, _)| *f == facing)
                .map(|(_, r)| *r);
            let holes: Vec<Rect> = against
                .iter()
                .flat_map(|f| f.holes.iter().copied())
                .chain(own)
                .filter_map(|h| clip(h, outer))
                .collect();
            for rect in rect_minus(outer, &holes) {
                world
                    .surfaces
                    .push(quad(&panel.material, facing, at, rect, panel.repeat));
                edits += 1;
            }
            if !against.is_empty() || thickness <= 0. {
                continue;
            }
            let mut slab = inner;
            (slab.min[axis], slab.max[axis]) = if sign > 0. {
                (at - thickness, at)
            } else {
                (at, at + thickness)
            };
            let mut pieces = vec![slab];
            for hole in &holes {
                let mut prism = slab.expanded(1.);
                (prism.min[x], prism.min[y]) = (hole.min.x, hole.min.y);
                (prism.max[x], prism.max[y]) = (hole.max.x, hole.max.y);
                pieces = pieces.into_iter().flat_map(|p| p.subtract(prism)).collect();
            }
            for piece in &pieces {
                world.brushes.push(piece.brush(SOLID));
                world
                    .brush_side_materials
                    .push(vec![panel.material.to_ascii_lowercase(); 6]);
            }
            edits += pieces.len();
            occluders.extend(pieces);
        }
    }
    edits
}

/// A rectangle from two corners in any order.
pub fn rect_of(a: Vec2, b: Vec2) -> Rect {
    Rect {
        min: a.min(b),
        max: a.max(b),
    }
}
