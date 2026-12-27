//! The map's overlays (stains, ivy, road marks) on faces an extension changed. The map compiler
//! only notes which faces an overlay lies on (Source SDK `utils/vbsp/overlay.cpp`), and it shows
//! their light: one whose face is cut, taken out or lit anew is cut and lit with it. It belongs to
//! brush sides and has its own place on the map, from where it is projected on them, so on a side
//! that moves it goes in or out with the side but not along it.

use crate::geometry::{Aabb, Facing};
use glam::Vec3;
use hl2_map_edit::brush::{self, SIDES, side_at};
use hl2_map_edit::edit::{self, Edit};
use hl2_map_edit::polygon::{area, inside, prism, triangles};
use modkit_core::{Plane, Surface, Vertex, World};
use std::collections::{BTreeMap, HashSet};

/// How much farther than its triangle an overlay is looked for.
const OFF: f32 = 0.5;
/// An overlay lies a tenth of a unit in front of its face, so at most this far.
const HIGH: f32 = 0.2;
/// A side that moves less than this keeps its overlays as they are.
const STAYS: f32 = 0.1;
/// The least a face must share with an overlay, in square units.
const SHARED: f32 = 0.05;

type Triangle = [Vertex; 3];

/// Where the sides of the brushes that a file's edits cut or reshape were before: the box each
/// side is from, in [`SIDES`] order, or `None` for one that a cut made.
#[derive(Default)]
pub(crate) struct Sides(BTreeMap<usize, [Option<Aabb>; 6]>);

impl Sides {
    /// Makes a brush edit and notes what becomes of the brush's sides.
    pub(crate) fn edit(&mut self, world: &mut World, edit: &Edit) -> Result<usize, String> {
        let named = match edit {
            Edit::Cut { brush, .. } | Edit::Reshape { brush, .. } => {
                brush::by_bounds(world, Aabb::from_bounds(*brush))
            }
            _ => None,
        };
        let was = named.and_then(|i| Some((i, brush::bounds(world, i)?)));
        let count = world.brushes.len();
        let changed = edit::apply(world, edit)?;
        let Some((index, whole)) = was else {
            return Ok(changed);
        };
        let from = *self.0.entry(index).or_insert([Some(whole); 6]);
        if matches!(edit, Edit::Cut { .. }) {
            // A piece has the sides of the brush where it reaches them.
            for piece in std::iter::once(index).chain(count..world.brushes.len()) {
                let own = |i: usize| {
                    let b = brush::bounds(world, piece)?;
                    let there = side_at(b, SIDES[i]) == side_at(whole, SIDES[i]);
                    from[i].filter(|_| there)
                };
                self.0.insert(piece, std::array::from_fn(own));
            }
        }
        Ok(changed)
    }

    /// The overlays' triangles on sides that moved in or out, where those sides are now, with
    /// the overlay each is of.
    fn carried(&self, world: &World) -> Vec<(usize, Triangle)> {
        let mut carried = Vec::new();
        for (&index, sides) in &self.0 {
            let Some(now) = brush::bounds(world, index) else {
                continue;
            };
            for (facing, was) in SIDES.into_iter().zip(sides) {
                let Some(was) = *was else { continue };
                let by = side_at(now, facing) - side_at(was, facing);
                if by.abs() <= STAYS {
                    continue;
                }
                for (n, overlay) in world.overlays.iter().enumerate() {
                    if !overlay.background {
                        let moved = carry(overlay, facing, (was, now));
                        carried.extend(moved.into_iter().map(|t| (n, t)));
                    }
                }
            }
        }
        carried
    }
}

/// The planes around a box's side.
fn around(b: Aabb, facing: Facing) -> Vec<Plane> {
    let mut planes = b.brush(0).planes;
    planes.retain(|p| p.normal[facing.axis] == 0.);
    planes
}

/// An overlay that touches a side of the box `was`, on that side of the box `now`.
fn carry(overlay: &Surface, facing: Facing, (was, now): (Aabb, Aabb)) -> Vec<Triangle> {
    let (from, to) = (side_at(was, facing), side_at(now, facing));
    let on = |t: &Triangle| {
        let high =
            |v: &Vertex| (0.0..HIGH).contains(&((v.position[facing.axis] - from) * facing.sign));
        t[0].normal.dot(facing.normal()) > 0.99 && t.iter().all(high)
    };
    let on: Vec<Triangle> = all(overlay).filter(on).collect();
    let (old, new) = (around(was, facing), around(now, facing));
    if on.iter().all(|t| inside(&places(t), &old).is_empty()) {
        return Vec::new();
    }
    let parts = on.into_iter().flat_map(|mut t| {
        for v in &mut t {
            v.position[facing.axis] += to - from;
        }
        pieces(&t, &inside(&places(&t), &new))
    });
    parts.collect()
}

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
    let front = up * up.dot(face[0].normal).signum();
    let high = |p: &Vec3| (0.0..HIGH).contains(&(*p - on[0]).dot(front));
    let off = ![a, b, c].iter().all(high);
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

/// A part of an overlay's triangle as triangles of their own, wound as it is.
fn pieces(overlay: &Triangle, part: &[Vec3]) -> Vec<Triangle> {
    let [a, b, c] = places(overlay);
    let vertex = |p: Vec3| {
        let own = overlay.iter().zip(shares(overlay, p));
        Vertex {
            position: p,
            uv: own.map(|(v, s)| v.uv * s).sum(),
            ..overlay[0].clone()
        }
    };
    let wound = triangles(part, (b - a).cross(c - a), false).into_iter();
    wound.map(|t| t.map(vertex)).collect()
}

/// The piece of an overlay's triangle on a face's, lit as the face is.
fn lay(overlay: &Triangle, face: &Triangle) -> Vec<Vertex> {
    let pieces = pieces(overlay, &shared(overlay, face));
    let lit = pieces.into_iter().flatten().map(|mut v| {
        let on = face.iter().zip(shares(face, v.position));
        v.light_uv = on.map(|(v, s)| v.light_uv * s).sum();
        v
    });
    lit.collect()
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

/// Lays the overlays anew where the faces under them are not those of `before`, and on the
/// `sides` that moved.
pub(crate) fn follow(world: &mut World, before: &[Surface], sides: &Sides) {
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
    let carried = sides.carried(world).into_iter();
    let mut loose: Vec<_> = carried
        .map(|(n, t)| (bounds(&t), n, t, Vec::new()))
        .collect();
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
        follow(&mut world, &first.surfaces, &Sides::default());
        assert_eq!(shown(&world).len(), 2, "a change elsewhere leaves it alone");

        // Lit anew on page 1.
        let mut world = stained();
        world.surfaces[0].indices.clear();
        world.surfaces.push(face(rect(0., 256.), 1));
        follow(&mut world, &first.surfaces, &Sides::default());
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
        follow(&mut world, &first.surfaces, &Sides::default());
        assert!((size(&world) - 3072.).abs() < 1., "{}", size(&world));
        let hole = |p: Vec3| p.x > 64.1 && p.y > 64.1;
        assert!(
            !shown(&world)
                .iter()
                .any(|(_, t)| places(t).iter().any(|p| hole(*p)))
        );
        let mut world = stained();
        world.surfaces[0].indices.clear();
        follow(&mut world, &first.surfaces, &Sides::default());
        assert!(shown(&world).is_empty());
    }

    /// A wall of two brushes side by side, its front at y 0 facing -y, with a stain across both.
    fn walls() -> World {
        let front = Facing { axis: 1, sign: -1. };
        let side = |min: [f32; 2], max: [f32; 2]| Rect {
            min: Vec2::from(min),
            max: Vec2::from(max),
        };
        let mut world = World::default();
        let sides = brush::Sides::all("a/wall", brush::Texture::default());
        for x in [0., 128.] {
            let b = Aabb::from_bounds([[x, 0., 0.], [x + 128., 16., 128.]]);
            brush::add(&mut world, b, &sides, brush::SOLID);
        }
        let mut stain = quad("a/stain", front, -0.1, side([96., 32.], [160., 96.]), 64.);
        for t in stain.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        world.overlays = vec![stain];
        world
    }

    const LEFT: [[f32; 3]; 2] = [[0., 0., 0.], [128., 16., 128.]];

    fn moved(brush: [[f32; 3]; 2], by: [f32; 3]) -> (Edit, [[f32; 3]; 2]) {
        let [min, max] = brush.map(|p| (Vec3::from(p) + Vec3::from(by)).to_array());
        let edit = Edit::Reshape {
            brush,
            min,
            max,
            texture: None,
        };
        (edit, [min, max])
    }

    /// The walls after `edits`, and the stain's area at each depth, in whole units.
    fn edited(edits: &[Edit]) -> (World, BTreeMap<i32, i32>) {
        let (first, mut world, mut sides) = (walls(), walls(), Sides::default());
        for edit in edits {
            sides.edit(&mut world, edit).unwrap();
        }
        // Faces made anew are lit from a page of their own.
        for s in &mut world.surfaces[first.surfaces.len()..] {
            s.lightmap = Some(7);
            for v in &mut s.vertices {
                v.light_uv = Vec2::new(v.position.x, v.position.z) / 256.;
            }
        }
        follow(&mut world, &first.surfaces, &sides);
        let mut depths = BTreeMap::new();
        for (_, t) in shown(&world) {
            let depth = (places(&t)[0].y + 0.1).round() as i32;
            *depths.entry(depth).or_insert(0.) += area(places(&t));
        }
        let whole = depths
            .into_iter()
            .map(|(d, a): (i32, f32)| (d, a.round() as i32));
        (world, whole.collect())
    }

    #[test]
    fn a_stain_goes_in_and_out_with_its_side_but_not_along_it() {
        // The stain has 2048 square units on each wall.
        for by in [16., -16., 8.25] {
            let (world, depths) = edited(&[moved(LEFT, [0., by, 0.]).0]);
            let depth = by.round() as i32;
            assert_eq!(depths, BTreeMap::from([(0, 2048), (depth, 2048)]), "{by}");
            for (page, t) in shown(&world) {
                if (places(&t)[0].y + 0.1 - by).abs() > 0.01 {
                    continue;
                }
                assert_eq!(page, Some(7), "lit as its new face");
                for v in &t {
                    let p = Vec2::new(v.position.x, v.position.z);
                    assert!(v.light_uv.distance(p / 256.) < 1e-4);
                }
                let [a, b, c] = places(&t);
                assert!((b - a).cross(c - a).y < 0., "wound as before");
            }
        }

        // Along itself: the stain stays where it was and the wall goes from under it.
        let (_, depths) = edited(&[moved(LEFT, [-16., 0., 0.]).0]);
        assert_eq!(depths, BTreeMap::from([(0, 3072)]));
        // Out of its reach, and back again.
        let (away, there) = moved(LEFT, [-256., 4., 0.]);
        assert_eq!(
            edited(std::slice::from_ref(&away)).1,
            BTreeMap::from([(0, 2048)])
        );
        let (back, _) = moved(there, [256., -4., 0.]);
        assert_eq!(edited(&[away, back]).1, BTreeMap::from([(0, 4096)]));
        // Two moves in a row.
        let (first, there) = moved(LEFT, [0., 16., 0.]);
        let (second, _) = moved(there, [0., 16., 0.]);
        let (_, depths) = edited(&[first, second]);
        assert_eq!(depths, BTreeMap::from([(0, 2048), (32, 2048)]));
    }

    #[test]
    fn a_stain_follows_the_pieces_of_a_cut_wall_but_not_onto_the_hole() {
        // The left wall loses z 64 to 128; what is left of it goes 16 back.
        let cut = Edit::Cut {
            brush: LEFT,
            hole: [[-1., -1., 64.], [129., 17., 129.]],
            material: "a/hole".into(),
            texture: Default::default(),
        };
        let low = [[0., 0., 0.], [128., 16., 64.]];
        let (_, depths) = edited(&[cut, moved(low, [0., 16., 0.]).0]);
        assert_eq!(depths, BTreeMap::from([(0, 2048), (16, 1024)]));
        // A niche in the front: the piece behind it has no front of the wall.
        let niche = Edit::Cut {
            brush: LEFT,
            hole: [[-1., -1., -1.], [129., 8., 129.]],
            material: "a/hole".into(),
            texture: Default::default(),
        };
        let behind = [[0., 8., 0.], [128., 16., 128.]];
        let (_, depths) = edited(&[niche, moved(behind, [0., 16., 0.]).0]);
        assert_eq!(depths, BTreeMap::from([(0, 2048)]));
    }
}
