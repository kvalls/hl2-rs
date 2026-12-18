//! Applies one map extension to a decoded world: cuts recognized facade openings through faces and
//! brushes, lines them with reveals and builds the rooms behind them from descriptors.

use crate::Catalog;
use crate::format::{Facade, MapExtension, Panel, Room};
use crate::geometry::{Aabb, Facing, Rect, quad, rect_minus, triangle_minus_rect};
use glam::{Vec2, Vec3};
use modkit_core::{Entity, OpenedRegion, Surface, Vertex, World};

const SOLID: u32 = 1;

/// Openings of one facade in its tangent plane, and the depth they go through.
struct Cut {
    facing: Facing,
    holes: Vec<Rect>,
    depth: (f32, f32),
}

pub fn apply(ext: &MapExtension, catalog: &Catalog, world: &mut World) -> usize {
    let mut edits = 0;
    let mut room_holes: Vec<(String, Cut)> = Vec::new();
    for facade in &ext.facades {
        let Some(cut) = plan_cut(facade, catalog, world) else {
            continue;
        };
        let reveal = facade
            .room
            .as_deref()
            .and_then(|r| ext.rooms.iter().find(|room| room.id == r))
            .and_then(|room| catalog.room(&room.room))
            .and_then(|kit| catalog.panel(&kit.reveal));
        edits += cut_brushes(facade, &cut, reveal, world);
        edits += cut_faces(facade, &cut, world);
        edits += place_entities(facade, &cut, catalog, world);
        // The map's visibility data calls the opened space solid: each hole reads it from just
        // outside the facade.
        for &hole in &cut.holes {
            let b = hole_box(&cut, hole);
            world.opened.push(OpenedRegion {
                min: b.min,
                max: b.max,
                anchor: outside(&cut, hole),
            });
        }
        if let Some(panel) = reveal {
            edits += line_openings(&cut, panel, world);
        }
        if let Some(room) = &facade.room {
            room_holes.push((room.clone(), cut));
        }
    }
    for room in &ext.rooms {
        let cuts: Vec<&Cut> = room_holes
            .iter()
            .filter(|(id, _)| *id == room.id)
            .map(|(_, c)| c)
            .collect();
        edits += build_room(room, catalog, &cuts, world);
        // A room reads the map's leaf data outside its first opening.
        if let Some(anchor) = cuts
            .first()
            .and_then(|c| c.holes.first().map(|&h| outside(c, h)))
        {
            world.opened.push(OpenedRegion {
                min: Vec3::from(room.min),
                max: Vec3::from(room.max),
                anchor,
            });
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

fn matches(material: &str, wanted: &str) -> bool {
    material
        .to_ascii_lowercase()
        .contains(&wanted.to_ascii_lowercase())
}

/// Triangles of `surface` (as index triples) whose vertices all lie in `region` on one plane of `facing`.
fn planar_triangles(surface: &Surface, region: Aabb, facing: Facing) -> Vec<usize> {
    (0..surface.indices.len() / 3)
        .filter(|&t| {
            let p: Vec<Vec3> = (0..3)
                .map(|k| surface.vertices[surface.indices[t * 3 + k] as usize].position)
                .collect();
            p.iter().all(|&v| region.contains(v))
                && (p[0][facing.axis] - p[1][facing.axis]).abs() < 0.5
                && (p[0][facing.axis] - p[2][facing.axis]).abs() < 0.5
        })
        .collect()
}

/// The facade's openings: recognized pixel openings and placed doors, with the depth they cut.
fn plan_cut(facade: &Facade, catalog: &Catalog, world: &World) -> Option<Cut> {
    let facing = Facing::parse(&facade.normal)?;
    let mut holes = recognized_holes(facade, facing, world);
    holes.extend(facade.doors.iter().filter_map(|door| {
        let size = catalog.opening(&door.opening)?;
        let min = Vec2::new(door.at[0] - size.width / 2., door.at[1]);
        Some(Rect {
            min,
            max: min + Vec2::new(size.width, size.height),
        })
    }));
    let boxes: Vec<Aabb> = facade
        .cut_brushes
        .iter()
        .map(|&b| Aabb::from_bounds(b))
        .collect();
    let depth = boxes.iter().fold((f32::MAX, f32::MIN), |(d0, d1), b| {
        (d0.min(b.min[facing.axis]), d1.max(b.max[facing.axis]))
    });
    (!holes.is_empty() && !boxes.is_empty()).then_some(Cut {
        facing,
        holes,
        depth,
    })
}

/// Maps the facade's pixel openings to tangent-plane rectangles through the face's own UVs.
fn recognized_holes(facade: &Facade, facing: Facing, world: &World) -> Vec<Rect> {
    let (Some(texture_px), false) = (facade.texture_px, facade.openings_px.is_empty()) else {
        return Vec::new();
    };
    let region = Aabb::from_bounds(facade.face_box).expanded(1.);
    let (a, b) = facing.tangents();
    let mut corners: Vec<&Vertex> = Vec::new();
    for surface in world
        .surfaces
        .iter()
        .filter(|s| matches(&s.material, &facade.material))
    {
        for t in planar_triangles(surface, region, facing) {
            corners.extend((0..3).map(|k| &surface.vertices[surface.indices[t * 3 + k] as usize]));
        }
    }
    let (Some(v0), Some(v1), Some(v2)) = (corners.first(), corners.get(1), corners.get(2)) else {
        return Vec::new();
    };
    // Tangent position is affine in UV on a planar face: p = p0 + M (uv - uv0).
    let du = [v1.uv - v0.uv, v2.uv - v0.uv];
    let det = du[0].x * du[1].y - du[1].x * du[0].y;
    if det.abs() < 1e-8 {
        return Vec::new();
    }
    let tp = |v: &Vertex| Vec2::new(v.position[a], v.position[b]);
    let dp = [tp(v1) - tp(v0), tp(v2) - tp(v0)];
    let to_plane = |uv: Vec2| {
        let d = uv - v0.uv;
        let s = (d.x * du[1].y - du[1].x * d.y) / det;
        let r = (du[0].x * d.y - d.x * du[0].y) / det;
        tp(v0) + dp[0] * s + dp[1] * r
    };
    let (lo, hi) = corners.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
        (lo.min(v.uv), hi.max(v.uv))
    });
    let size = Vec2::from_array(texture_px);
    let mut holes = Vec::new();
    for px in &facade.openings_px {
        let (o0, o1) = (
            Vec2::new(px[0], px[1]) / size,
            Vec2::new(px[2], px[3]) / size,
        );
        // The face may repeat the texture: every whole copy of the opening inside it is cut.
        for ky in lo.y.floor() as i32..hi.y.ceil() as i32 {
            for kx in lo.x.floor() as i32..hi.x.ceil() as i32 {
                let k = Vec2::new(kx as f32, ky as f32);
                let (u0, u1) = (o0 + k, o1 + k);
                if u0.cmpge(lo - 1e-3).all() && u1.cmple(hi + 1e-3).all() {
                    let (p0, p1) = (to_plane(u0), to_plane(u1));
                    holes.push(Rect {
                        min: p0.min(p1),
                        max: p0.max(p1),
                    });
                }
            }
        }
    }
    holes
}

/// Appends the entity of each placed opening that names one (a door in its doorway).
fn place_entities(facade: &Facade, cut: &Cut, catalog: &Catalog, world: &mut World) -> usize {
    let (a, b) = cut.facing.tangents();
    // Turns the template's local +y onto the opening's first tangent axis.
    let yaw = if a == 1 { 0. } else { 270. };
    let mut placed = 0;
    for (n, door) in facade.doors.iter().enumerate() {
        let Some(opening) = catalog.opening(&door.opening) else {
            continue;
        };
        let Some(kit) = opening.entity.as_deref().and_then(|e| catalog.entity(e)) else {
            continue;
        };
        let mut origin = Vec3::ZERO;
        origin[a] = door.at[0] - opening.width / 2. + kit.offset[0];
        origin[b] = door.at[1] + kit.offset[1];
        origin[cut.facing.axis] =
            (cut.depth.0 + cut.depth.1) / 2. + kit.offset[2] * cut.facing.sign;
        let mut properties = vec![
            ("classname".to_owned(), kit.classname.clone()),
            ("targetname".to_owned(), format!("{}_{n}", facade.id)),
            (
                "origin".to_owned(),
                format!("{} {} {}", origin.x, origin.y, origin.z),
            ),
            ("angles".to_owned(), format!("0 {yaw} 0")),
        ];
        properties.extend(kit.keyvalues.iter().map(|(k, v)| (k.clone(), v.clone())));
        world.entities.push(Entity { properties });
        placed += 1;
    }
    placed
}

fn hole_box(cut: &Cut, hole: Rect) -> Aabb {
    let (a, b) = cut.facing.tangents();
    let (mut min, mut max) = (Vec3::ZERO, Vec3::ZERO);
    (min[a], max[a], min[b], max[b]) = (hole.min.x, hole.max.x, hole.min.y, hole.max.y);
    (min[cut.facing.axis], max[cut.facing.axis]) = cut.depth;
    Aabb { min, max }
}

/// Replaces each listed brush by its pieces around the openings: the first piece in place, the
/// rest appended with their side materials (index-keyed data stays valid).
fn cut_brushes(facade: &Facade, cut: &Cut, reveal: Option<&Panel>, world: &mut World) -> usize {
    let targets: Vec<Aabb> = facade
        .cut_brushes
        .iter()
        .map(|&b| Aabb::from_bounds(b))
        .collect();
    let mut edits = 0;
    for index in 0..world.brushes.len() {
        let Some(bounds) = Aabb::of_brush(&world.brushes[index]) else {
            continue;
        };
        let near = |t: &Aabb| {
            (t.min - bounds.min).abs().max_element() < 1.
                && (t.max - bounds.max).abs().max_element() < 1.
        };
        if !targets.iter().any(near) {
            continue;
        }
        let mut pieces = vec![bounds];
        for &hole in &cut.holes {
            pieces = pieces
                .into_iter()
                .flat_map(|p| p.subtract(hole_box(cut, hole)))
                .collect();
        }
        if pieces.len() == 1 && pieces[0] == bounds {
            continue;
        }
        let old = world.brushes[index].clone();
        let old_materials = world
            .brush_side_materials
            .get(index)
            .cloned()
            .unwrap_or_default();
        let side_materials = |brush: &modkit_core::Brush| -> Vec<String> {
            brush
                .planes
                .iter()
                .map(|p| {
                    old.planes
                        .iter()
                        .position(|o| o.normal.dot(p.normal) > 0.999)
                        .and_then(|i| old_materials.get(i).cloned())
                        .unwrap_or_else(|| {
                            reveal
                                .map(|r| r.material.to_ascii_lowercase())
                                .unwrap_or_default()
                        })
                })
                .collect()
        };
        let contents = old.contents;
        let mut bricks = pieces.into_iter().map(|p| p.brush(contents));
        let Some(first) = bricks.next() else {
            continue;
        };
        if index < world.brush_side_materials.len() {
            world.brush_side_materials[index] = side_materials(&first);
        }
        world.brushes[index] = first;
        for brick in bricks {
            world.brush_side_materials.push(side_materials(&brick));
            world.brushes.push(brick);
        }
        edits += 1;
    }
    edits
}

/// Cuts the openings out of the facade face and the listed backing faces, keeping their UVs and
/// baked lightmap coordinates (both affine on a planar face).
fn cut_faces(facade: &Facade, cut: &Cut, world: &mut World) -> usize {
    let region = facade
        .cut_brushes
        .iter()
        .map(|&b| Aabb::from_bounds(b))
        .fold(Aabb::from_bounds(facade.face_box), |u, b| Aabb {
            min: u.min.min(b.min),
            max: u.max.max(b.max),
        })
        .expanded(0.5);
    let wanted = |m: &str| {
        matches(m, &facade.material) || facade.cut_materials.iter().any(|c| matches(m, c))
    };
    let mut edits = 0;
    for surface in world.surfaces.iter_mut().filter(|s| wanted(&s.material)) {
        let hits = planar_triangles(surface, region, cut.facing);
        if hits.is_empty() {
            continue;
        }
        let mut keep = Vec::with_capacity(surface.indices.len());
        let mut added = Vec::new();
        for t in 0..surface.indices.len() / 3 {
            let tri = &surface.indices[t * 3..t * 3 + 3];
            if !hits.contains(&t) {
                keep.extend_from_slice(tri);
                continue;
            }
            let mut pieces = vec![[0, 1, 2].map(|k| surface.vertices[tri[k] as usize].clone())];
            for &hole in &cut.holes {
                pieces = pieces
                    .into_iter()
                    .flat_map(|p| triangle_minus_rect(p, cut.facing.tangents(), hole))
                    .collect();
            }
            added.extend(pieces);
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

fn box_face(material: &str, facing: Facing, at: f32, b: Aabb, repeat: f32) -> Surface {
    let (x, y) = facing.tangents();
    let rect = Rect {
        min: Vec2::new(b.min[x], b.min[y]),
        max: Vec2::new(b.max[x], b.max[y]),
    };
    quad(material, facing, at, rect, repeat)
}

/// The four sides of each opening through the wall's depth.
fn line_openings(cut: &Cut, panel: &Panel, world: &mut World) -> usize {
    let (a, b) = cut.facing.tangents();
    for &hole in &cut.holes {
        let prism = hole_box(cut, hole);
        for (axis, lo, hi) in [(a, hole.min.x, hole.max.x), (b, hole.min.y, hole.max.y)] {
            let up = Facing { axis, sign: 1. };
            let down = Facing { axis, sign: -1. };
            world
                .surfaces
                .push(box_face(&panel.material, up, lo, prism, panel.repeat));
            world
                .surfaces
                .push(box_face(&panel.material, down, hi, prism, panel.repeat));
        }
    }
    cut.holes.len() * 4
}

/// Floor, ceiling and walls of a room (faces inward, slabs outward); the wall against a facade
/// keeps the facade's openings and no slab (the facade's own brushes close it).
fn build_room(room: &Room, catalog: &Catalog, cuts: &[&Cut], world: &mut World) -> usize {
    let Some(kit) = catalog.room(&room.room) else {
        return 0;
    };
    let inner = Aabb {
        min: Vec3::from_array(room.min),
        max: Vec3::from_array(room.max),
    };
    let mut edits = 0;
    for axis in 0..3 {
        for sign in [1f32, -1.] {
            // `sign` is the face's inward normal: +1 for the low side of the box.
            let at = if sign > 0. {
                inner.min[axis]
            } else {
                inner.max[axis]
            };
            let panel_id = match (axis, sign > 0.) {
                (2, true) => &kit.floor,
                (2, false) => &kit.ceiling,
                _ => &kit.walls,
            };
            let Some(panel) = catalog.panel(panel_id) else {
                continue;
            };
            let facing = Facing { axis, sign };
            // Every facade cut facing into this wall (windows and doors) opens it.
            let against: Vec<&&Cut> = cuts
                .iter()
                .filter(|c| c.facing.axis == axis && c.facing.sign == -sign)
                .collect();
            let (x, y) = facing.tangents();
            let outer = Rect {
                min: Vec2::new(inner.min[x], inner.min[y]),
                max: Vec2::new(inner.max[x], inner.max[y]),
            };
            let holes: Vec<Rect> = against
                .iter()
                .flat_map(|c| c.holes.iter())
                .map(|h| Rect {
                    min: h.min.max(outer.min),
                    max: h.max.min(outer.max),
                })
                .filter(|h| h.min.cmplt(h.max).all())
                .collect();
            for rect in rect_minus(outer, &holes) {
                world
                    .surfaces
                    .push(quad(&panel.material, facing, at, rect, panel.repeat));
                edits += 1;
            }
            if against.is_empty() && panel.thickness > 0. {
                let mut slab = inner;
                if sign > 0. {
                    (slab.min[axis], slab.max[axis]) = (at - panel.thickness, at);
                } else {
                    (slab.min[axis], slab.max[axis]) = (at, at + panel.thickness);
                }
                world.brushes.push(slab.brush(SOLID));
                world
                    .brush_side_materials
                    .push(vec![panel.material.to_ascii_lowercase(); 6]);
                edits += 1;
            }
        }
    }
    edits
}
