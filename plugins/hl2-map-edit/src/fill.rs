//! Faces for what an edit uncovers. A map has no face where brushes touched or overlapped, as
//! nobody could see it: taking one away leaves the others open there. The uncovered parts of
//! their sides get faces with the side's material and the texture where its other faces have it,
//! with no light yet.

use crate::baked;
use crate::brush::{self, SOLID, Texture};
use crate::geometry::{Aabb, Facing};
use crate::polygon::{self, Polygon};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Plane, Surface, Vertex, World, look};

/// How far around an uncovered region a face may lie to give it its texture.
const TEXTURE_RANGE: f32 = 256.;
/// How far apart faces count as on one plane.
const SAME_PLANE: f32 = 0.1;
/// How far in front of a side a brush must reach to cover it.
const COVERED: f32 = 0.25;

/// A triangle of a map face.
type Face<'a> = (&'a Surface, [&'a Vertex; 3]);

/// A face to add: where, and the side it belongs to.
struct Open {
    polygon: Polygon,
    plane: Plane,
    material: String,
}

/// Gives solid brushes faces where `region` no longer hides them; `fallback` is the material
/// of a brush that shows none of its own. Returns how many surfaces
/// that came to.
pub fn uncovered(world: &mut World, region: Aabb, fallback: &str) -> usize {
    let near = region.expanded(SAME_PLANE);
    let touches = |b: &Brush| {
        let own = Aabb::enclosing(b);
        own.is_none_or(|o| o.min.cmple(near.max).all() && o.max.cmpge(near.min).all())
    };
    let solid = |b: &Brush| b.contents & SOLID != 0 && !b.planes.is_empty() && touches(b);
    let brushes: Vec<usize> = (0..world.brushes.len())
        .filter(|&i| solid(&world.brushes[i]))
        .collect();
    // Every face the new ones are measured against, gathered once.
    let around: Vec<Face> = baked::touching(world, region.expanded(TEXTURE_RANGE)).collect();
    let mut faces: Vec<(Plane, [Vec3; 3])> = around
        .iter()
        .map(|(_, t)| (plane_of(*t), t.map(|v| v.position)))
        // Maps hold triangles without an area, whose edges bound nothing.
        .filter(|(_, t)| !polygon::is_sliver(t))
        .collect();
    let mut open: Vec<Open> = Vec::new();
    for &index in &brushes {
        for side in 0..world.brushes[index].planes.len() {
            let pieces = open_side(world, (index, side), &brushes, region, &faces);
            if pieces.is_empty() {
                continue;
            }
            let Some(material) = material(world, index, side, fallback) else {
                continue;
            };
            let plane = world.brushes[index].planes[side];
            for polygon in pieces {
                // Another brush with a side right here shows no second face.
                let fan = polygon::triangles(&polygon, plane.normal, true);
                faces.extend(fan.into_iter().map(|t| (plane, t)));
                open.push(Open {
                    polygon,
                    plane,
                    material: material.clone(),
                });
            }
        }
    }
    let added = faces_for(&around, &open);
    let count = added.len();
    world.surfaces.extend(added);
    count
}

fn plane_of(t: [&Vertex; 3]) -> Plane {
    Plane {
        normal: t[0].normal,
        distance: t[0].normal.dot(t[0].position),
    }
}

fn same_plane(a: &Plane, b: &Plane) -> bool {
    a.normal.dot(b.normal) > 0.999 && (a.distance - b.distance).abs() <= SAME_PLANE
}

/// The parts of a brush side in `region` with no brush in front and no face.
fn open_side(
    world: &World,
    (index, side): (usize, usize),
    brushes: &[usize],
    region: Aabb,
    faces: &[(Plane, [Vec3; 3])],
) -> Vec<Polygon> {
    let plane = world.brushes[index].planes[side];
    let mut bounds = region.brush(SOLID).planes;
    for limit in &mut bounds {
        // A side lying on the region's own side is in it.
        if limit.normal.dot(plane.normal).abs() > 0.999 {
            limit.distance += SAME_PLANE;
        }
    }
    let within = polygon::inside(&polygon::side(&world.brushes[index], side), &bounds);
    if within.is_empty() {
        return Vec::new();
    }
    let mut open = vec![within];
    for &other in brushes.iter().filter(|&&other| other != index) {
        let mut planes = world.brushes[other].planes.clone();
        for p in &mut planes {
            p.distance -= COVERED * p.normal.dot(plane.normal);
        }
        open = polygon::outside(open, &planes);
    }
    for (_, face) in faces.iter().filter(|(p, _)| same_plane(p, &plane)) {
        open = polygon::outside(open, &polygon::prism(*face, plane.normal));
    }
    open
}

/// What a side shows once uncovered: its own material, or for one that was never to be seen
/// (`tools/toolsnodraw`), another of the brush's. `None` for the sky.
fn material(world: &World, index: usize, side: usize, fallback: &str) -> Option<String> {
    let sides = world.brush_side_materials.get(index);
    let own = sides.and_then(|m| m.get(side)).map_or("", String::as_str);
    if crate::sky::is_sky(own) {
        return None;
    }
    let mut all = std::iter::once(own).chain(sides.into_iter().flatten().map(String::as_str));
    let shown = match brush::is_shown(own) {
        true => own,
        // The look was given to another side.
        false => look::base(all.find(|m| brush::is_shown(m)).unwrap_or(fallback)),
    };
    Some(shown.to_ascii_lowercase())
}

/// The faces, one surface for those of a material on one plane.
fn faces_for(around: &[Face], open: &[Open]) -> Vec<Surface> {
    let first = around.first();
    let clockwise =
        first.is_none_or(|(_, t)| polygon::is_clockwise(t.map(|v| v.position), t[0].normal));
    let mut surfaces: Vec<(Plane, Surface)> = Vec::new();
    for face in open {
        let normal = face.plane.normal;
        let texture = texture(around, face);
        let own = |(plane, s): &(Plane, Surface)| {
            same_plane(plane, &face.plane) && s.material == face.material
        };
        let at = surfaces.iter().position(own).unwrap_or_else(|| {
            let surface = Surface {
                background: false,
                material: face.material.clone(),
                vertices: Vec::new(),
                indices: Vec::new(),
                lightmap: None,
                flex_source: None,
            };
            surfaces.push((face.plane, surface));
            surfaces.len() - 1
        });
        let surface = &mut surfaces[at].1;
        for position in polygon::triangles(&face.polygon, normal, clockwise).concat() {
            surface.indices.push(surface.vertices.len() as u32);
            surface.vertices.push(Vertex {
                position,
                uv: texture(position),
                color: [255; 4],
                light_uv: Vec2::ZERO,
                skin: None,
                normal,
            });
        }
    }
    surfaces.into_iter().map(|(_, surface)| surface).collect()
}

/// Texture coordinates on a side: as its largest near face of the same material has them, else
/// planar ones.
fn texture(around: &[Face], face: &Open) -> impl Fn(Vec3) -> Vec2 + use<> {
    let size = |t: &[&Vertex; 3]| polygon::area(t.map(|v| v.position));
    let own = around
        .iter()
        .filter(|(s, _)| look::base(&s.material).eq_ignore_ascii_case(look::base(&face.material)))
        .map(|(_, t)| *t)
        .filter(|t| same_plane(&plane_of(*t), &face.plane) && size(t) > 1.)
        .max_by(|a, b| size(a).total_cmp(&size(b)))
        .map(|t| (t.map(|v| v.position), t.map(|v| v.uv)));
    let n = face.plane.normal;
    let axis = n.abs().max_position();
    let facing = Facing {
        axis,
        sign: n[axis].signum(),
    };
    move |p| match own {
        Some((corners, uv)) => {
            let w = baked::weights(corners, p);
            uv[0] * w[0] + uv[1] * w[1] + uv[2] * w[2]
        }
        None => Texture::default().uv(p, facing),
    }
}
