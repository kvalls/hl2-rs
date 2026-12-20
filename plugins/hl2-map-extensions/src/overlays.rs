//! The map's overlays (stains, ivy, road marks) on faces an extension changed. The map compiler
//! only notes which faces an overlay lies on (Source SDK `utils/vbsp/overlay.cpp`), and it shows
//! their light: one whose face is cut, taken out or lit anew is cut and lit with it.

use glam::Vec3;
use hl2_map_edit::polygon::{area, inside, prism, triangles};
use modkit_core::{Surface, Vertex, World};
use std::collections::{BTreeMap, HashSet};

/// How far off its face an overlay may lie.
const OFF: f32 = 0.5;
/// The least a face must share with an overlay, in square units.
const SHARED: f32 = 0.05;

type Triangle = [Vertex; 3];

fn all(surface: &Surface) -> impl Iterator<Item = Triangle> + '_ {
    let triangles = surface.indices.as_chunks::<3>().0.iter();
    triangles.map(|t| t.map(|i| surface.vertices[i as usize].clone()))
}

fn places(t: &Triangle) -> [Vec3; 3] {
    t.each_ref().map(|v| v.position)
}

fn bounds(t: &Triangle) -> (Vec3, Vec3) {
    let [a, b, c] = places(t);
    (a.min(b).min(c) - OFF, a.max(b).max(c) + OFF)
}

fn meet(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    a.0.cmple(b.1).all() && b.0.cmple(a.1).all()
}

/// Where a triangle lies and where its light comes from.
fn key(t: &Triangle, page: Option<usize>) -> ([[u32; 5]; 3], Option<usize>) {
    let corner = |v: &Vertex| {
        let ([x, y, z], [s, t]) = (v.position.to_array(), v.light_uv.to_array());
        [x, y, z, s, t].map(f32::to_bits)
    };
    (t.each_ref().map(corner), page)
}

/// The part of an overlay's triangle that lies on a face's.
fn shared(overlay: &Triangle, face: &Triangle) -> Vec<Vec3> {
    let ([a, b, c], on) = (places(overlay), places(face));
    let normal = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).normalize_or_zero();
    let up = normal(on);
    let flat = normal([a, b, c]).dot(up).abs() > 0.99;
    let off = [a, b, c].iter().any(|p| (*p - on[0]).dot(up).abs() > OFF);
    if !flat || off || overlay[0].normal.dot(face[0].normal) <= 0. {
        return Vec::new();
    }
    inside(&[a, b, c], &prism(on, up))
}

fn touches(overlay: &Triangle, face: &Triangle) -> bool {
    let part = shared(overlay, face);
    let fan = (2..part.len()).map(|i| area([part[0], part[i - 1], part[i]]));
    fan.sum::<f32>() > SHARED
}

/// What `t` has at `p`, by the corners' shares.
fn shares(t: &Triangle, p: Vec3) -> [f32; 3] {
    let [a, b, c] = places(t);
    let all = (b - a).cross(c - a);
    let part = |q: Vec3, r: Vec3| (q - p).cross(r - p).dot(all) / all.length_squared();
    [part(b, c), part(c, a), part(a, b)]
}

/// The piece of an overlay's triangle on a face's, lit as the face is.
fn lay(overlay: &Triangle, face: &Triangle) -> Vec<Vertex> {
    let part = shared(overlay, face);
    let [a, b, c] = places(overlay);
    let up = (b - a).cross(c - a);
    let vertex = |p: Vec3| {
        let (own, on) = (shares(overlay, p), shares(face, p));
        let uv = overlay.iter().zip(own).map(|(v, s)| v.uv * s).sum();
        let light_uv = face.iter().zip(on).map(|(v, s)| v.light_uv * s).sum();
        Vertex {
            position: p,
            uv,
            light_uv,
            ..overlay[0].clone()
        }
    };
    let wound = triangles(&part, up, false).into_iter().flatten();
    wound.map(vertex).collect()
}

/// The triangles of the map's faces that are no longer where or as they were.
fn gone(world: &World, before: &[Surface]) -> Vec<Triangle> {
    let spot = |v: &Vertex| (v.position, v.light_uv);
    let same = |a: &Surface, b: &Surface| {
        let spots = a.vertices.iter().map(spot).eq(b.vertices.iter().map(spot));
        a.lightmap == b.lightmap && a.indices == b.indices && spots
    };
    let (old, new) = world
        .surfaces
        .split_at(before.len().min(world.surfaces.len()));
    let changed: Vec<_> = { before.iter().zip(old) }
        .filter(|(a, b)| !a.background && !same(a, b))
        .collect();
    let now = changed.iter().map(|(_, now)| *now).chain(new);
    let now: HashSet<_> = now
        .flat_map(|s| all(s).map(|t| key(&t, s.lightmap)))
        .collect();
    let old = changed.iter().flat_map(|(old, _)| {
        let there = |t: &Triangle| now.contains(&key(t, old.lightmap));
        all(old).filter(move |t| !there(t))
    });
    old.collect()
}

/// Lays the overlays anew where the faces under them are not those of `before`.
pub(crate) fn follow(world: &mut World, before: &[Surface]) {
    if world.overlays.iter().all(|o| o.indices.is_empty()) {
        return;
    }
    let gone: Vec<_> = gone(world, before)
        .into_iter()
        .map(|t| (bounds(&t), t))
        .collect();
    let Some(reach) = { gone.iter().map(|(b, _)| *b) }.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    else {
        return;
    };
    // The triangles to lay anew, with the overlay each is of.
    let mut loose = Vec::new();
    for (n, overlay) in world.overlays.iter_mut().enumerate() {
        if overlay.background {
            continue;
        }
        let hit = |t: &Triangle| {
            let own = bounds(t);
            meet(own, reach)
                && gone
                    .iter()
                    .any(|(b, face)| meet(own, *b) && touches(t, face))
        };
        let hits: Vec<bool> = all(overlay).map(|t| hit(&t)).collect();
        if !hits.contains(&true) {
            continue;
        }
        let each = all(overlay).zip(&hits).filter(|(_, hit)| **hit);
        loose.extend(each.map(|(t, _)| (bounds(&t), n, t, Vec::new())));
        let kept = { overlay.indices.as_chunks::<3>().0.iter().zip(&hits) }
            .filter(|(_, hit)| !**hit)
            .flat_map(|(t, _)| *t);
        overlay.indices = kept.collect();
    }
    let faces = world.surfaces.iter().filter(|s| !s.background);
    for surface in faces {
        for face in all(surface) {
            let place = bounds(&face);
            for (own, _, t, pieces) in &mut loose {
                if meet(*own, place) && touches(t, &face) {
                    pieces.push((surface.lightmap, lay(t, &face)));
                }
            }
        }
    }
    let mut laid = BTreeMap::<(usize, Option<usize>), Vec<Vertex>>::new();
    for (_, n, _, pieces) in loose {
        for (page, vertices) in pieces {
            laid.entry((n, page)).or_default().extend(vertices);
        }
    }
    for ((n, page), vertices) in laid {
        let own = &mut world.overlays[n];
        let piece = Surface {
            indices: (0..vertices.len() as u32).collect(),
            vertices,
            material: own.material.clone(),
            background: false,
            lightmap: page,
            flex_source: None,
        };
        if own.lightmap == page {
            let base = own.vertices.len() as u32;
            own.vertices.extend(piece.vertices);
            own.indices.extend(piece.indices.iter().map(|i| base + i));
        } else {
            world.overlays.push(piece);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Facing, Rect, quad, rect_minus};
    use glam::Vec2;

    const UP: Facing = Facing { axis: 2, sign: 1. };

    fn rect(min: f32, max: f32) -> Rect {
        Rect {
            min: Vec2::splat(min),
            max: Vec2::splat(max),
        }
    }

    fn face(part: Rect, page: usize) -> Surface {
        let mut face = quad("a/floor", UP, 0., part, 64.);
        for v in &mut face.vertices {
            v.light_uv = v.position.truncate() / 256. + page as f32;
        }
        face.lightmap = Some(page);
        face
    }

    /// A floor of 256 by 256 with a stain from 32 to 96 just off it, wound as overlays are.
    fn stained() -> World {
        let mut stain = quad("a/stain", UP, 0.1, rect(32., 96.), 64.);
        for v in &mut stain.vertices {
            v.uv = v.position.truncate() / 64.;
            v.light_uv = v.position.truncate() / 256.;
        }
        for t in stain.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        stain.lightmap = Some(0);
        World {
            surfaces: vec![face(rect(0., 256.), 0)],
            overlays: vec![stain],
            ..World::default()
        }
    }

    fn shown(world: &World) -> Vec<(Option<usize>, Triangle)> {
        let overlays = world.overlays.iter();
        let each = overlays.flat_map(|o| all(o).map(|t| (o.lightmap, t)));
        each.collect()
    }

    fn size(world: &World) -> f32 {
        shown(world).iter().map(|(_, t)| area(places(t))).sum()
    }

    #[test]
    fn a_stain_takes_the_light_of_its_face_and_loses_what_is_cut_out() {
        let first = stained();
        let mut world = stained();
        world.surfaces.push(face(rect(300., 400.), 0));
        follow(&mut world, &first.surfaces);
        assert_eq!(shown(&world).len(), 2, "a change elsewhere leaves it alone");

        // Lit anew on page 1.
        let mut world = stained();
        world.surfaces[0].indices.clear();
        world.surfaces.push(face(rect(0., 256.), 1));
        follow(&mut world, &first.surfaces);
        assert!((size(&world) - 4096.).abs() < 1.);
        for (page, t) in shown(&world) {
            assert_eq!(page, Some(1));
            let [a, b, c] = places(&t);
            assert!((b - a).cross(c - a).z > 0., "wound as before");
            for v in &t {
                let p = v.position.truncate();
                assert!(v.light_uv.distance(p / 256. + 1.) < 1e-4);
                assert!(v.uv.distance(p / 64.) < 1e-4 && (v.position.z - 0.1).abs() < 1e-4);
            }
        }

        // A hole over a quarter of it, then the floor gone.
        let mut world = stained();
        let parts = rect_minus(rect(0., 256.), &[rect(64., 128.)]);
        world.surfaces = parts.into_iter().map(|p| face(p, 0)).collect();
        follow(&mut world, &first.surfaces);
        assert!((size(&world) - 3072.).abs() < 1., "{}", size(&world));
        let hole = |p: Vec3| p.x > 64.1 && p.y > 64.1;
        assert!(
            !shown(&world)
                .iter()
                .any(|(_, t)| places(t).iter().any(|p| hole(*p)))
        );
        let mut world = stained();
        world.surfaces[0].indices.clear();
        follow(&mut world, &first.surfaces);
        assert!(shown(&world).is_empty());
    }
}
