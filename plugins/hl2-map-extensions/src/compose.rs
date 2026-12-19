//! Applies one map extension to a decoded world: cuts recognized facade openings through faces and
//! brushes, lines them with reveals and builds the rooms behind them from descriptors.

use crate::Catalog;
use crate::building::FacadeCut;
use crate::format::{Facade, MapExtension, Panel};
use crate::geometry::{Aabb, Facing, Rect, box_face, triangle_minus_rect};
use crate::plan::Building;
use glam::{Vec2, Vec3};
use modkit_core::{OpenedRegion, Surface, Vertex, World};

/// Openings of one facade in its tangent plane, and the depth they go through.
struct Cut {
    facing: Facing,
    holes: Vec<Rect>,
    /// How many of `holes`, from the start, were recognized from the texture.
    recognized: usize,
    depth: (f32, f32),
}

/// Lowers and builds every building of the file (checked when it was read: one that no longer
/// lowers is skipped).
pub fn apply(ext: &MapExtension, catalog: &Catalog, world: &mut World) -> usize {
    ext.buildings
        .iter()
        .filter_map(|b| crate::lower::building(b, catalog).ok())
        .map(|b| apply_building(&b, catalog, world))
        .sum()
}

/// Cuts a building's facades, then builds its storeys of rooms behind them.
fn apply_building(building: &Building, catalog: &Catalog, world: &mut World) -> usize {
    let Some(kit) = catalog.room(&building.kit) else {
        return 0;
    };
    let reveal = catalog.panel(&kit.reveal);
    let mut edits = 0;
    let mut cuts = Vec::new();
    let mut leaves = Vec::new();
    for facade in &building.facades {
        let panel = facade.panel.as_deref().and_then(|p| catalog.panel(p));
        let Some(cut) = plan_cut(facade, catalog, world) else {
            edits += panel.map_or(0, |p| repaint(facade, p, world));
            continue;
        };
        edits += cut_brushes(facade, &cut, reveal, world);
        edits += cut_faces(facade, &cut, world);
        edits += panel.map_or(0, |p| repaint(facade, p, world));
        let site = (cut.facing, cut.depth);
        edits += crate::placed::place(facade, site, catalog, world, &mut leaves);
        let recognized = &cut.holes[..cut.recognized];
        let site = (cut.facing, cut.depth, recognized);
        edits += crate::placed::glaze(facade, site, catalog, world, &mut leaves);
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
        cuts.push(cut);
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
            holes: &c.holes,
        })
        .collect();
    edits += crate::building::build(building, (kit, catalog), &facades, leaves, world);
    // The rooms read the map's leaf data outside the building's first opening.
    let anchor = cuts
        .first()
        .and_then(|c| c.holes.first().map(|&h| outside(c, h)));
    if let (Some(b), Some(anchor)) = (crate::building::bounds(building), anchor) {
        world.opened.push(OpenedRegion {
            min: b.min,
            max: b.max,
            anchor,
        });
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
    let recognized = holes.len();
    holes.extend(facade.placed.iter().filter_map(|door| {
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
        recognized,
        depth,
    })
}

/// Maps the facade's pixel openings to tangent-plane rectangles through the face's own UVs. The
/// face may reach out of the facade's box: only the openings inside it count.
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
        for t in surface.indices.as_chunks::<3>().0 {
            let tri = t.map(|i| &surface.vertices[i as usize]);
            let p = tri.map(|v| v.position);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            let flat = hi[facing.axis] - lo[facing.axis] < 0.5;
            if flat && lo.cmplt(region.max).all() && hi.cmpgt(region.min).all() {
                corners.extend(tri);
            }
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
    let inside = |r: &Rect| {
        (r.min.x >= region.min[a] && r.max.x <= region.max[a])
            && (r.min.y >= region.min[b] && r.max.y <= region.max[b])
    };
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
                    let hole = Rect {
                        min: p0.min(p1),
                        max: p0.max(p1),
                    };
                    holes.extend(inside(&hole).then_some(hole));
                }
            }
        }
    }
    holes
}

fn hole_box(cut: &Cut, hole: Rect) -> Aabb {
    let (a, b) = cut.facing.tangents();
    let (mut min, mut max) = (Vec3::ZERO, Vec3::ZERO);
    (min[a], max[a], min[b], max[b]) = (hole.min.x, hole.max.x, hole.min.y, hole.max.y);
    (min[cut.facing.axis], max[cut.facing.axis]) = cut.depth;
    Aabb { min, max }
}

/// Splits each listed brush around the openings (`hl2_map_edit::brush::split`); new sides get
/// the reveal material.
fn cut_brushes(facade: &Facade, cut: &Cut, reveal: Option<&Panel>, world: &mut World) -> usize {
    let holes: Vec<Aabb> = cut.holes.iter().map(|&h| hole_box(cut, h)).collect();
    let new_side = reveal.map_or("", |r| r.material.as_str());
    let mut edits = 0;
    let first = world.brushes.len();
    for &target in &facade.cut_brushes {
        let target = Aabb::from_bounds(target);
        if let Some(index) = hl2_map_edit::brush::by_bounds(world, target) {
            edits += usize::from(hl2_map_edit::brush::split(world, index, &holes, new_side));
            made_by(world, facade, index..index + 1);
        }
    }
    made_by(world, facade, first..world.brushes.len());
    edits
}

/// Paints the facade's face with `panel`: the outer sides of its brushes (or of what the
/// openings left of them) that lie in the face's box. Their baked light stays.
fn repaint(facade: &Facade, panel: &Panel, world: &mut World) -> usize {
    use hl2_map_edit::brush::{Paint, Texture, bounds, find, paint, side_at};
    let Some(facing) = Facing::parse(&facade.normal) else {
        return 0;
    };
    let face = Aabb::from_bounds(facade.face_box);
    let (from, to) = (face.min[facing.axis] - 1., face.max[facing.axis] + 1.);
    let look = Paint {
        material: Some(panel.material.clone()),
        texture: Some(Texture {
            repeat: panel.repeat,
            offset: Vec2::ZERO,
        }),
    };
    let own: Vec<Aabb> = facade
        .cut_brushes
        .iter()
        .map(|&b| Aabb::from_bounds(b))
        .collect();
    let mut painted = 0;
    for index in find(world, face) {
        let Some(b) = bounds(world, index) else {
            continue;
        };
        let listed = own.iter().any(|o| {
            let o = o.expanded(0.5);
            o.contains(b.min) && o.contains(b.max)
        });
        if listed && (from..=to).contains(&side_at(b, facing)) {
            painted += paint(world, index, facing, &look).unwrap_or(0);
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
