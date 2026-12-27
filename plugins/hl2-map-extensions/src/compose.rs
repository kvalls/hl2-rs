//! Applies one map extension to a decoded world: cuts facade openings through faces and brushes, lines them with reveals and builds the rooms behind them from descriptors.

use crate::Catalog;
use crate::building::FacadeCut;
use crate::format::{MapExtension, Panel};
use crate::geometry::{Aabb, Facing, Rect, triangle_in_rect, triangle_minus_rect};
use crate::leaf::Leaf;
use crate::miniature::{NO_SKY, Space};
use crate::plan::{Building, Facade, InteriorDoor, PlacedOpening};
use crate::wall::sides::Hole;
use glam::Vec3;
use modkit_core::{OpenedRegion, World};
use std::collections::BTreeSet;

const SOLID: u32 = 1;
/// Contents a player, a shot or a look stops at (Source SDK `public/bspflags.h`): solid, window,
/// grate, player clip and monster clip.
pub(crate) const BLOCKS: u32 = SOLID | 2 | 8 | 0x10000 | 0x20000;

/// Openings of one facade in its tangent plane, and the depth they go through.
struct Cut {
    facing: Facing,
    holes: Vec<Hole>,
    /// From the plane of one side to that of the other.
    depth: (f32, f32),
}

/// Lowers and builds every building of the file (checked when it was read: one that no longer
/// lowers is skipped) and takes out the static props it names. Returns the edits made, a
/// console line for each facade that does not fit the map and each prop that is not there, and
/// the moving leaves, whose light is made with the rest.
pub(crate) fn apply(
    ext: &MapExtension,
    catalog: &Catalog,
    world: &mut World,
) -> (usize, Vec<String>, Vec<Leaf>) {
    let (changed, mut problems) = crate::entities::apply(ext, world);
    let (removed, missing) = crate::props::remove(ext, world);
    problems.extend(missing);
    let (dressed, missing) = crate::props::dress(ext, world);
    problems.extend(missing);
    let mut cut = Vec::new();
    let mut leaves = Vec::new();
    let mut edits = build(ext, catalog, Space::Map, (world, &mut leaves), &mut cut);
    edits += crate::placing::models(&ext.models, Space::Map, world);
    let skyward = |b: &crate::layout::Building| b.space == Space::Sky;
    if ext.buildings.iter().any(skyward) || ext.models.iter().any(|m| m.space == Space::Sky) {
        let found = crate::miniature::within(world, |sky| {
            // The leaves of its doors never move, and are not lit as if they did.
            edits += build(ext, catalog, Space::Sky, (sky, &mut Vec::new()), &mut cut);
            edits += crate::placing::models(&ext.models, Space::Sky, sky);
            Default::default()
        });
        if !found {
            let buildings = ext.buildings.iter().filter(|b| skyward(b));
            cut.extend(buildings.map(|b| format!("{}: {NO_SKY}", b.id)));
            let models = ext.models.iter().filter(|m| m.space == Space::Sky);
            cut.extend(models.map(|m| format!("{}: {NO_SKY}", m.model)));
        }
    }
    let file = ext.stem();
    problems.extend(cut.iter().map(|p| format!("map_ext: {file} {p}")));
    (changed + removed + dressed + edits, problems, leaves)
}

/// Builds the file's buildings of one space.
fn build(
    ext: &MapExtension,
    catalog: &Catalog,
    space: Space,
    (world, leaves): (&mut World, &mut Vec<Leaf>),
    cut: &mut Vec<String>,
) -> usize {
    let first = world.brushes.len();
    let all = &ext.buildings;
    let edits = (0..all.len())
        .filter(|&n| all[n].space == space)
        .filter_map(|n| Some((crate::lower::building(all, n, catalog).ok()?, all[n].pose)))
        .map(|(b, pose)| apply_building(&b, catalog, (world, &mut *leaves), cut, pose))
        .sum::<usize>();
    // What is built around them takes every wall for a solid one.
    for (brush, sides) in
        std::iter::zip(&mut world.brushes, &world.brush_side_materials).skip(first)
    {
        brush.contents = hl2_map_edit::brush::contents(brush.contents, sides);
    }
    edits
}

/// Adds the points characters may walk over in what `building` adds.
fn walk_points(building: &Building, cuts: &[(Cut, &Facade)], catalog: &Catalog, world: &mut World) {
    let openings: Vec<_> = cuts
        .iter()
        .flat_map(|(c, _)| c.holes.iter().map(|h| (c.facing, c.depth, h.rect)))
        .collect();
    let points = crate::nav::points(building, &openings, catalog);
    world.nav.points.extend(points);
}

/// Cuts a building's facades, then builds its storeys of rooms behind them.
fn apply_building(
    building: &Building,
    catalog: &Catalog,
    (world, leaves): (&mut World, &mut Vec<Leaf>),
    problems: &mut Vec<String>,
    pose: Option<[f32; 3]>,
) -> usize {
    let Some(kit) = catalog.room(&building.kit) else {
        return 0;
    };
    let reveal = catalog.panel(&kit.reveal);
    let mut edits = 0;
    let mut cuts = Vec::new();
    // A box is all that the plain cut takes, out of boxes.
    let shaped = building
        .facades
        .iter()
        .any(|f| !f.wall.is_flat() || f.placed.iter().any(|slot| slot.opening.rise.is_some()));
    let transform = (pose.is_some()
        || shaped
        || building
            .storeys
            .iter()
            .flat_map(|s| &s.rooms)
            .any(|r| !r.outline.is_empty() || !r.lining.is_flat()))
    .then(|| crate::angled::Pose::new(pose.unwrap_or([0.; 3])));
    let start = if let Some(pose) = &transform {
        edits += carve_building(building, pose, world, problems);
        Some(crate::angled::Start::new(world, leaves))
    } else {
        let mut rooms = crate::building::rooms(building);
        rooms.extend(passages(building));
        edits += hollow(&rooms, world);
        None
    };
    for facade in &building.facades {
        let cut = Cut::of(facade);
        if !cut.holes.is_empty() && transform.is_none() {
            edits += cut_brushes(facade, &cut, reveal, world, problems);
            edits += cut_faces(&cut, world);
        }
        edits += repaint(facade, catalog, world, problems);
        edits += crate::placed::place(facade, catalog, world, leaves);
        edits += facade.stairs.iter().map(|s| s.build(world)).sum::<usize>();
        // The map's visibility data calls the opened space solid: each hole reads it from just
        // outside the facade.
        for hole in &cut.holes {
            let b = hole_box(&cut, hole.rect);
            world.opened.push(OpenedRegion {
                min: b.min,
                max: b.max,
                anchor: outside(&cut, hole.rect),
            });
        }
        if let Some(panel) = reveal {
            for slot in &facade.placed {
                let sides = slot.wall.sides(slot.hole(), |_| panel);
                edits += sides.len();
                world.surfaces.extend(sides);
            }
        }
        if !cut.holes.is_empty() {
            cuts.push((cut, facade));
        }
    }
    let facades: Vec<FacadeCut> = cuts
        .iter()
        .map(|(c, facade)| FacadeCut {
            facing: c.facing,
            inner: if c.facing.sign > 0. {
                c.depth.0
            } else {
                c.depth.1
            },
            depth: c.depth.1 - c.depth.0,
            wall: &facade.wall,
            area: facade.area,
            holes: &c.holes,
            placed: &facade.placed,
        })
        .collect();
    edits += crate::building::build(building, (kit, catalog), &facades, leaves, world);
    walk_points(building, &cuts, catalog, world);
    // The rooms read the map's leaf data outside the building's first opening. Rooms with no
    // opening still keep what stands in them from being culled.
    let anchor = cuts
        .first()
        .and_then(|(c, _)| c.holes.first().map(|h| outside(c, h.rect)));
    if let Some(b) = crate::building::bounds(building) {
        world.opened.push(OpenedRegion {
            min: b.min,
            max: b.max,
            anchor: anchor.unwrap_or((b.min + b.max) / 2.),
        });
    }
    if let (Some(pose), Some(start)) = (transform, start) {
        pose.finish(start, world, leaves);
    }
    edits
}

/// The original map can be solid between two newly hollowed rooms.
fn passages(building: &Building) -> impl Iterator<Item = Aabb> + '_ {
    building
        .storeys
        .iter()
        .flat_map(|s| &s.doors)
        .map(|door| door.gap())
        .filter(|gap| !gap.is_empty())
}

/// Cuts a placed building's rooms and openings out of the map.
fn carve_building(
    building: &Building,
    pose: &crate::angled::Pose,
    world: &mut World,
    problems: &mut Vec<String>,
) -> usize {
    let mut edits = 0;
    for (mut room, outline) in crate::building::volumes(building) {
        if let Some(lower) = building
            .storeys
            .iter()
            .rev()
            .find(|s| s.ceiling < room.min.z)
        {
            room.min.z = lower.ceiling;
        }
        for volume in crate::building::outline::volumes(room, outline) {
            edits += pose.carve(world, &volume).len();
        }
    }
    let doors = building.storeys.iter().flat_map(|s| &s.doors);
    for volume in doors.filter_map(InteriorDoor::volume) {
        edits += pose.carve(world, &volume).len();
    }
    for facade in &building.facades {
        let first = world.brushes.len();
        let mut changed = BTreeSet::new();
        for (n, slot) in facade.placed.iter().enumerate() {
            let volume = slot.wall.volume(slot.hole(), facade.face);
            let cut = volume.map_or(Vec::new(), |v| pose.carve(world, &v));
            if cut.is_empty() {
                let path = &facade.path;
                problems.push(format!("{path}/openings/{n}: no wall of the map is there"));
            }
            edits += cut.len();
            changed.extend(cut.into_iter().filter(|&i| i < first));
        }
        for index in changed {
            made_by(world, facade, index..index + 1);
        }
        made_by(world, facade, first..world.brushes.len());
    }
    edits
}

/// A point 16 units outside the facade, in front of the middle of `hole`.
fn outside(cut: &Cut, hole: Rect) -> Vec3 {
    let (a, b) = cut.facing.tangents();
    let centre = (hole.min + hole.max) / 2.;
    let mut point = Vec3::ZERO;
    (point[a], point[b]) = (centre.x, centre.y);
    let face = if cut.facing.sign > 0. {
        cut.depth.1
    } else {
        cut.depth.0
    };
    point[cut.facing.axis] = face + 16. * cut.facing.sign;
    point
}

impl Cut {
    fn of(facade: &Facade) -> Self {
        let holes = facade.placed.iter().map(PlacedOpening::hole);
        Self {
            facing: facade.facing,
            holes: holes.collect(),
            depth: (facade.face.min(facade.inner), facade.face.max(facade.inner)),
        }
    }
}

fn hole_box(cut: &Cut, hole: Rect) -> Aabb {
    prism(cut.facing, cut.depth, hole)
}

pub(crate) fn prism(facing: Facing, depth: (f32, f32), hole: Rect) -> Aabb {
    let (a, b) = facing.tangents();
    let (mut min, mut max) = (Vec3::ZERO, Vec3::ZERO);
    (min[a], max[a], min[b], max[b]) = (hole.min.x, hole.max.x, hole.min.y, hole.max.y);
    (min[facing.axis], max[facing.axis]) = depth;
    Aabb { min, max }
}

/// Takes the map's brushes out of the rooms, as nothing solid may stand in one: the part of a
/// brush that reaches into a room goes, with its faces there, and the rest stays.
fn hollow(rooms: &[Aabb], world: &mut World) -> usize {
    use hl2_map_edit::brush::{bounds, erase, find, side_at, side_rect, split};
    let mut edits = 0;
    for &room in rooms {
        let reach = room.expanded(0.01);
        for index in find(world, room.expanded(-0.1)) {
            let blocks = world.brushes[index].contents & BLOCKS != 0;
            let Some(b) = bounds(world, index).filter(|_| blocks) else {
                continue;
            };
            edits += usize::from(split(world, index, &[room], ""));
            let inside = Aabb {
                min: b.min.max(room.min),
                max: b.max.min(room.max),
            };
            for facing in hl2_map_edit::brush::SIDES {
                let (at, axis) = (side_at(b, facing), facing.axis);
                if (reach.min[axis]..=reach.max[axis]).contains(&at) {
                    edits += erase(world, facing, at, side_rect(inside, facing));
                }
            }
        }
    }
    edits
}

/// Splits every brush that blocks the way through an opening (`hl2_map_edit::brush::split`);
/// new sides get the reveal material.
fn cut_brushes(
    facade: &Facade,
    cut: &Cut,
    reveal: Option<&Panel>,
    world: &mut World,
    problems: &mut Vec<String>,
) -> usize {
    use hl2_map_edit::brush::{find, split};
    let holes: Vec<Aabb> = cut.holes.iter().map(|h| hole_box(cut, h.rect)).collect();
    let mut blocking = BTreeSet::new();
    for (n, &hole) in holes.iter().enumerate() {
        let mut found = find(world, hole);
        found.retain(|&i| world.brushes[i].contents & BLOCKS != 0);
        if found.is_empty() {
            let path = &facade.path;
            problems.push(format!("{path}/openings/{n}: no wall of the map is there"));
        }
        blocking.extend(found);
    }
    let new_side = reveal.map_or("", |r| r.material.as_str());
    let first = world.brushes.len();
    let mut edits = 0;
    for index in blocking {
        edits += usize::from(split(world, index, &holes, new_side));
        made_by(world, facade, index..index + 1);
    }
    made_by(world, facade, first..world.brushes.len());
    edits
}

/// Paints the map's wall with the facade's panel: the outer sides in its face of the brushes
/// (or of what the openings left of them) that lie in the painted area. Their baked light
/// stays.
fn repaint(
    facade: &Facade,
    catalog: &Catalog,
    world: &mut World,
    problems: &mut Vec<String>,
) -> usize {
    use hl2_map_edit::brush::{Paint, bounds, find, paint, side_at, side_rect};
    let Some((id, area)) = &facade.repaint else {
        return 0;
    };
    let Some(panel) = catalog.panel(id) else {
        return 0;
    };
    let look = Paint {
        material: Some(panel.material.clone()),
        texture: Some(panel.texture()),
    };
    let facing = facade.facing;
    let flat = Cut {
        facing,
        holes: Vec::new(),
        depth: (facade.face - 1., facade.face + 1.),
    };
    let mut painted = 0;
    for index in find(world, hole_box(&flat, *area)) {
        let Some(b) = bounds(world, index).filter(|&b| {
            world.brushes[index].contents & SOLID != 0
                && (side_at(b, facing) - facade.face).abs() < 1.
        }) else {
            continue;
        };
        let side = side_rect(b, facing);
        let within = side.min.cmpge(area.min - 0.5).all() && side.max.cmple(area.max + 0.5).all();
        if within {
            painted += paint(world, index, facing, &look).unwrap_or(0);
        } else {
            problems.push(format!(
                "{}: not repainted from {} to {}, a wall brush that reaches out of the facade",
                facade.path, side.min, side.max
            ));
        }
    }
    painted
}

/// Records brushes of the facade's cut as made by it.
fn made_by(world: &mut World, facade: &Facade, brushes: std::ops::Range<usize>) {
    if !brushes.is_empty() {
        world.provenance.push(modkit_core::Provenance {
            path: facade.path.clone(),
            brushes,
            frame: None,
        });
    }
}

/// Cuts the openings out of every map face they go through, front, back and between, keeping
/// UVs and baked lightmap coordinates (both affine on a planar face).
fn cut_faces(cut: &Cut, world: &mut World) -> usize {
    let axes = cut.facing.tangents();
    let depth = cut.depth.0 - 0.5..=cut.depth.1 + 0.5;
    let mut edits = 0;
    for surface in &mut world.surfaces {
        let mut keep = Vec::new();
        let mut added = Vec::new();
        for tri in surface.indices.as_chunks::<3>().0 {
            let corners = tri.map(|i| surface.vertices[i as usize].clone());
            let at = corners.each_ref().map(|v| v.position[cut.facing.axis]);
            let flat = (at[0] - at[1]).abs() < 0.5 && (at[0] - at[2]).abs() < 0.5;
            let through = |hole: &Rect| !triangle_in_rect(corners.clone(), axes, *hole).is_empty();
            let holes: Vec<Rect> = match flat && depth.contains(&at[0]) {
                true => cut.holes.iter().map(|h| h.rect).filter(through).collect(),
                false => Vec::new(),
            };
            if holes.is_empty() {
                keep.extend_from_slice(tri);
                continue;
            }
            let mut pieces = vec![corners];
            for hole in holes {
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| triangle_minus_rect(p, axes, hole))
                    .collect();
            }
            added.extend(pieces);
        }
        if keep.len() == surface.indices.len() {
            continue;
        }
        for tri in added {
            let base = surface.vertices.len() as u32;
            surface.vertices.extend(tri);
            keep.extend([base, base + 1, base + 2]);
        }
        surface.indices = keep;
        edits += 1;
    }
    edits
}
