//! Applies one map extension to a decoded world: cuts facade openings through faces and brushes, lines them with reveals and builds the rooms behind them from descriptors.

use crate::Catalog;
use crate::building::{FacadeCut, Hole};
use crate::format::{MapExtension, Panel};
use crate::geometry::{Aabb, Facing, Rect, triangle_in_rect, triangle_minus_rect};
use crate::leaf::Leaf;
use crate::plan::{Building, Facade};
use glam::{Vec2, Vec3};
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
    glows: &mut Vec<crate::fixtures::Glow>,
) -> (usize, Vec<String>, Vec<Leaf>) {
    let (removed, mut problems) = crate::props::remove(ext, world);
    let mut cut = Vec::new();
    let mut leaves = Vec::new();
    let buildings = ext.buildings.iter();
    let edits = buildings
        .filter_map(|b| Some((crate::lower::building(b, catalog).ok()?, b.pose)))
        .map(|(b, pose)| apply_building(&b, catalog, (world, &mut leaves), &mut cut, pose, glows))
        .sum::<usize>();
    let file = ext.stem();
    problems.extend(cut.iter().map(|p| format!("map_ext: {file} {p}")));
    (removed + edits, problems, leaves)
}

/// Cuts a building's facades, then builds its storeys of rooms behind them.
fn apply_building(
    building: &Building,
    catalog: &Catalog,
    (world, leaves): (&mut World, &mut Vec<Leaf>),
    problems: &mut Vec<String>,
    pose: Option<[f32; 3]>,
    glows: &mut Vec<crate::fixtures::Glow>,
) -> usize {
    let Some(kit) = catalog.room(&building.kit) else {
        return 0;
    };
    let reveal = catalog.panel(&kit.reveal);
    let mut edits = 0;
    let mut cuts = Vec::new();
    let arched = building
        .facades
        .iter()
        .any(|f| f.placed.iter().any(|slot| slot.choices.arch.is_some()));
    let transform = (pose.is_some()
        || arched
        || building
            .storeys
            .iter()
            .flat_map(|s| &s.rooms)
            .any(|r| !r.outline.is_empty()))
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
        edits += crate::placed::place(facade, cut.depth, catalog, world, leaves);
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
            edits += line_openings(&cut, &facade.profile, panel, world);
        }
        if !cut.holes.is_empty() {
            cuts.push(cut);
        }
    }
    let facades: Vec<FacadeCut> = cuts
        .iter()
        .map(|c| FacadeCut {
            facing: c.facing,
            inner: if c.facing.sign > 0. {
                c.depth.0
            } else {
                c.depth.1
            },
            depth: c.depth.1 - c.depth.0,
            holes: &c.holes,
        })
        .collect();
    edits += crate::building::build(building, (kit, catalog), &facades, leaves, world, glows);
    // The rooms read the map's leaf data outside the building's first opening.
    let anchor = cuts
        .first()
        .and_then(|c| c.holes.first().map(|h| outside(c, h.rect)));
    if let (Some(b), Some(anchor)) = (crate::building::bounds(building), anchor) {
        world.opened.push(OpenedRegion {
            min: b.min,
            max: b.max,
            anchor,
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
        .map(|door| door.gap)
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
        if let Some(volume) = crate::building::outline::volume(room, outline) {
            edits += pose.carve(world, &volume);
        }
    }
    for gap in passages(building) {
        edits += pose.carve(world, &gap.brush(SOLID));
    }
    for facade in &building.facades {
        let cut = Cut::of(facade);
        for hole in &cut.holes {
            let n = pose.carve(world, &hole_volume(&cut, *hole));
            if n == 0 {
                problems.push(format!("{}: no wall at opening", facade.path));
            }
            edits += n;
        }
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
        let holes = facade.placed.iter().map(|slot| {
            let (width, height) = (slot.opening.width, slot.opening.height);
            let min = Vec2::new(slot.at[0] - width / 2., slot.at[1]);
            Hole {
                rect: Rect {
                    min,
                    max: min + Vec2::new(width, height),
                },
                rise: slot.choices.arch.as_ref().map(|a| a.rise),
            }
        });
        Self {
            facing: facade.facing,
            holes: holes.collect(),
            depth: (facade.face.min(facade.inner), facade.face.max(facade.inner)),
        }
    }
}

/// What a hole takes out of the wall: its box, or the arched volume of its rise.
fn hole_volume(cut: &Cut, hole: Hole) -> modkit_core::Brush {
    let b = hole_box(cut, hole.rect);
    let Some(rise) = hole.rise else {
        return b.brush(SOLID);
    };
    let (a, c) = cut.facing.tangents();
    let mut centre = Vec3::ZERO;
    (centre[a], centre[c]) = ((b.min[a] + b.max[a]) / 2., (b.min[c] + b.max[c]) / 2.);
    centre[cut.facing.axis] = (cut.depth.0 + cut.depth.1) / 2.;
    let size = Vec2::new(b.max[a] - b.min[a], b.max[c] - b.min[c]);
    crate::arch::hole(centre, cut.facing, size, rise, cut.depth).unwrap_or(b.brush(SOLID))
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

/// The four sides of each opening through the wall's depth; an arched one keeps its top to the
/// arch's band.
fn line_openings(
    cut: &Cut,
    profile: &crate::wall::Profile,
    panel: &Panel,
    world: &mut World,
) -> usize {
    let (a, b) = cut.facing.tangents();
    let mut edits = 0;
    for hole in &cut.holes {
        let prism = hole_box(cut, hole.rect);
        if !profile.is_empty() {
            let size = hole.rect.max - hole.rect.min;
            let outline = if let Some(rise) = hole.rise {
                crate::arch::outline(size, rise)
            } else {
                let half = size / 2.;
                vec![
                    -half,
                    Vec2::new(half.x, -half.y),
                    half,
                    Vec2::new(-half.x, half.y),
                ]
            };
            let along = Vec3::AXES[a];
            let axis = Vec3::AXES[cut.facing.axis];
            let centre = (prism.min + prism.max) / 2.;
            let point = |p: Vec2, d: f32| {
                let mut v = centre + along * p.x + Vec3::Z * p.y;
                v[cut.facing.axis] = d;
                v
            };
            let (lo, hi) = cut.depth;
            for (&p, &q) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                let quad = [point(p, lo), point(q, lo), point(q, hi), point(p, hi)];
                let edge = q - p;
                let normal = Vec3::Z * edge.x - along * edge.y;
                let pieces = profile.clip(&quad);
                let sides = pieces
                    .iter()
                    .filter_map(|piece| crate::arch::face(piece, normal, axis, panel));
                let before = world.surfaces.len();
                world.surfaces.extend(sides);
                edits += world.surfaces.len() - before;
            }
            continue;
        }
        for (axis, lo, hi) in [
            (a, hole.rect.min.x, hole.rect.max.x),
            (b, hole.rect.min.y, hole.rect.max.y),
        ] {
            for (sign, at) in [(1., lo), (-1., hi)] {
                if hole.rise.is_some() && axis == b && sign < 0. {
                    continue;
                }
                let facing = Facing { axis, sign };
                let side = panel.box_face(facing, at, prism);
                world.surfaces.push(side);
                edits += 1;
            }
        }
    }
    edits
}
