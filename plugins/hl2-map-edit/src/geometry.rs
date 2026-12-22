//! Axis-aligned geometry for map edits: boxes, rectangle subtraction, triangle clipping and
//! the surfaces and brushes they become.

use glam::{Vec2, Vec3};
use modkit_core::{Brush, Plane, Surface, Vertex};

/// An axis and a direction: `axis` 0..3 is x, y, z; `sign` is +1 or -1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facing {
    pub axis: usize,
    pub sign: f32,
}

impl Facing {
    pub fn parse(text: &str) -> Option<Self> {
        let sign = match text.as_bytes().first()? {
            b'+' => 1.,
            b'-' => -1.,
            _ => return None,
        };
        let axis = match text.get(1..)? {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            _ => return None,
        };
        Some(Self { axis, sign })
    }
    /// `-x` to `+z`, as `parse` reads it.
    pub fn name(self) -> &'static str {
        let names = [["-x", "+x"], ["-y", "+y"], ["-z", "+z"]];
        names[self.axis][usize::from(self.sign > 0.)]
    }
    pub fn normal(self) -> Vec3 {
        let mut n = Vec3::ZERO;
        n[self.axis] = self.sign;
        n
    }
    /// Which way along the first of its tangents is right for someone who looks at a surface that
    /// faces this way, with the second one up: z on a wall, y on a floor or ceiling.
    pub fn right(self) -> f32 {
        match self.axis {
            2 => self.sign,
            _ => (-self.normal()).cross(Vec3::Z)[1 - self.axis],
        }
    }
    /// The two in-plane axes, in increasing order.
    pub fn tangents(self) -> (usize, usize) {
        match self.axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        }
    }
}

/// Axis-aligned box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_bounds(b: [[f32; 3]; 2]) -> Self {
        Self {
            min: Vec3::from_array(b[0]),
            max: Vec3::from_array(b[1]),
        }
    }
    pub fn union(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }
    pub fn expanded(self, by: f32) -> Self {
        Self {
            min: self.min - Vec3::splat(by),
            max: self.max + Vec3::splat(by),
        }
    }
    pub fn contains(self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
    pub fn is_empty(self) -> bool {
        (self.max - self.min).min_element() <= 0.
    }
    /// The parts of `self` outside `hole` (at most six boxes; `self` when they do not overlap).
    pub fn subtract(self, hole: Aabb) -> Vec<Aabb> {
        let cut = Aabb {
            min: self.min.max(hole.min),
            max: self.max.min(hole.max),
        };
        if cut.is_empty() {
            return vec![self];
        }
        let mut rest = self;
        let mut pieces = Vec::new();
        for axis in 0..3 {
            if rest.min[axis] < cut.min[axis] {
                let mut piece = rest;
                piece.max[axis] = cut.min[axis];
                pieces.push(piece);
                rest.min[axis] = cut.min[axis];
            }
            if rest.max[axis] > cut.max[axis] {
                let mut piece = rest;
                piece.min[axis] = cut.max[axis];
                pieces.push(piece);
                rest.max[axis] = cut.max[axis];
            }
        }
        pieces
    }
    /// Six outward planes, ordered -x, +x, -y, +y, -z, +z.
    pub fn brush(self, contents: u32) -> Brush {
        let mut planes = Vec::with_capacity(6);
        for axis in 0..3 {
            for sign in [-1f32, 1.] {
                let mut normal = Vec3::ZERO;
                normal[axis] = sign;
                let distance = if sign > 0. {
                    self.max[axis]
                } else {
                    -self.min[axis]
                };
                planes.push(Plane { normal, distance });
            }
        }
        Brush { planes, contents }
    }
    /// The box of an axial brush; `None` when a side is missing or is not axis-aligned. A side
    /// that leans less than [`LEANS`] from end to end counts as straight.
    pub fn of_brush(brush: &Brush) -> Option<Self> {
        let b = Self::enclosing(brush)?;
        let straight = |p: &Plane| {
            let farthest = Vec3::select(p.normal.cmpgt(Vec3::ZERO), b.max, b.min);
            axis_of(p.normal).is_some()
                || (p.normal.abs().max_element() > 0.999
                    && p.normal.dot(farthest) - p.distance < LEANS)
        };
        brush.planes.iter().all(straight).then_some(b)
    }
    /// The box of a brush's axis-aligned planes alone, which holds the whole brush when it has
    /// all six (compiled map brushes carry them as bevels); `None` when one is missing.
    pub fn enclosing(brush: &Brush) -> Option<Self> {
        let mut min = Vec3::splat(f32::NEG_INFINITY);
        let mut max = Vec3::splat(f32::INFINITY);
        for plane in &brush.planes {
            let Some(axis) = axis_of(plane.normal) else {
                continue;
            };
            if plane.normal[axis] > 0. {
                max[axis] = max[axis].min(plane.distance);
            } else {
                min[axis] = min[axis].max(-plane.distance);
            }
        }
        (min.is_finite() && max.is_finite()).then_some(Self { min, max })
    }
    /// Where `point` lies on the box's `side`: on a wall, from its bottom left corner as seen
    /// from in front, to the right and up; on a floor or a ceiling, from its lowest x and y.
    pub fn on_side(self, side: Facing, point: Vec3) -> Vec2 {
        let (a, b) = side.tangents();
        let from_min = point - self.min;
        let across = match side.axis != 2 && side.right() < 0. {
            true => self.max[a] - point[a],
            false => from_min[a],
        };
        Vec2::new(across, from_min[b])
    }
    /// Where a ray (unit `direction`) enters the box, if it does before `limit`.
    pub fn ray_entry(self, origin: Vec3, direction: Vec3, limit: f32) -> Option<f32> {
        let inverse = direction.recip();
        let (a, b) = ((self.min - origin) * inverse, (self.max - origin) * inverse);
        // A zero direction component gives infinities (or NaN on a slab face, which max/min
        // drop), which is the slab test's answer.
        let (near, far) = (
            a.min(b).max_element().max(0.),
            a.max(b).min_element().min(limit),
        );
        (near <= far).then_some(near)
    }
}

/// How far a side of a box may lean and still be one.
const LEANS: f32 = 0.5;

/// The axis a unit normal lies along. One that leans is not axial however little: far from the
/// map's origin its plane is elsewhere than its distance says.
pub fn axis_of(normal: Vec3) -> Option<usize> {
    (0..3).find(|&a| {
        let mut rest = normal;
        rest[a] = 0.;
        rest.abs().max_element() < 1e-6
    })
}

/// A convex prism of `contents`: the outline `points` (counterclockwise, in `facing`'s tangent
/// plane about `origin`) across the facing axis from `depth.0` to `depth.1`, both about it.
pub fn polygon_brush(
    points: &[Vec2],
    depth: (f32, f32),
    facing: Facing,
    origin: Vec3,
    contents: u32,
) -> Option<Brush> {
    if points.len() < 3 || depth.1 <= depth.0 {
        return None;
    }
    let (a, b) = facing.tangents();
    let ea = Vec3::AXES[facing.axis];
    let mut planes = Vec::with_capacity(points.len() + 2);
    let mut area = 0f32;
    for (i, &p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        // Small frame pieces far from the origin lose their area if we subtract
        // products of world coordinates. Sum triangles about the first corner.
        area += (p - points[0]).perp_dot(q - points[0]);
        let d = q - p;
        // Outward for a counterclockwise outline.
        let n = Vec2::new(d.y, -d.x);
        if n.length_squared() < 1e-12 {
            continue;
        }
        let n = n.normalize();
        let mut normal = Vec3::ZERO;
        (normal[a], normal[b]) = (n.x, n.y);
        planes.push(Plane {
            normal,
            distance: normal.dot(origin) + n.dot(p),
        });
    }
    if area <= 0. {
        return None;
    }
    planes.push(Plane {
        normal: ea,
        distance: origin[facing.axis] + depth.1,
    });
    planes.push(Plane {
        normal: -ea,
        distance: -(origin[facing.axis] + depth.0),
    });
    Some(Brush { planes, contents })
}

#[cfg(test)]
mod tests {
    use super::{Facing, polygon_brush};
    use glam::{Vec2, Vec3};

    fn holds(brush: &modkit_core::Brush, p: Vec3) -> bool {
        brush
            .planes
            .iter()
            .all(|plane| plane.normal.dot(p) <= plane.distance + 1e-3)
    }

    /// Right, up and out are three axes that no surface mirrors.
    #[test]
    fn right_is_the_viewers_on_walls_floors_and_ceilings() {
        for side in crate::brush::SIDES {
            let (a, b) = side.tangents();
            let right = Vec3::AXES[a] * side.right();
            assert_eq!(right.cross(Vec3::AXES[b]), side.normal(), "{side:?}");
        }
    }

    #[test]
    fn a_small_prism_keeps_its_winding_far_from_the_origin() {
        let base = Vec2::new(12000., 4000.);
        let mut corners = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|p| base + p * 0.5);
        let facing = Facing { axis: 0, sign: 1. };
        let prism = |points: &[Vec2]| polygon_brush(points, (-1., 1.), facing, Vec3::ZERO, 1);
        let brush = prism(&corners).unwrap();
        let middle = Vec3::new(0., base.x + 0.25, base.y + 0.25);
        assert!(holds(&brush, middle));
        assert!(!holds(&brush, middle + Vec3::Y));
        corners.reverse();
        assert!(prism(&corners).is_none());
    }

    #[test]
    fn a_polygon_makes_a_prism_across_its_facing() {
        let facing = Facing { axis: 0, sign: 1. };
        let origin = Vec3::new(10., 20., 30.);
        let square = [
            Vec2::new(-4., -4.),
            Vec2::new(4., -4.),
            Vec2::new(4., 4.),
            Vec2::new(-4., 4.),
        ];
        let brush = polygon_brush(&square, (-2., 6.), facing, origin, 1).unwrap();
        assert_eq!(brush.planes.len(), 6);
        assert!(holds(&brush, origin + Vec3::new(5., 0., 0.)));
        assert!(holds(&brush, origin + Vec3::new(-1.9, 3.9, -3.9)));
        for p in [
            Vec3::new(7., 0., 0.),
            Vec3::new(-3., 0., 0.),
            Vec3::new(0., 5., 0.),
            Vec3::new(0., 0., -5.),
        ] {
            assert!(!holds(&brush, origin + p), "{p:?}");
        }
        // A clockwise outline has no outward planes.
        let turned = [square[3], square[2], square[1], square[0]];
        assert!(polygon_brush(&turned, (-2., 6.), facing, origin, 1).is_none());
    }
}

/// A 2D rectangle in a facing's tangent coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

/// Clips a convex polygon to `coord(axis) * side >= limit * side` (side +1 keeps the high part).
fn clip(poly: &[Vertex], axis: usize, limit: f32, side: f32) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, a) in poly.iter().enumerate() {
        let b = &poly[(i + 1) % poly.len()];
        let da = (a.position[axis] - limit) * side;
        let db = (b.position[axis] - limit) * side;
        if da >= 0. {
            out.push(a.clone());
        }
        if (da >= 0.) != (db >= 0.) {
            out.push(lerp(a, b, da / (da - db)));
        }
    }
    out
}

fn lerp(a: &Vertex, b: &Vertex, t: f32) -> Vertex {
    Vertex {
        position: a.position.lerp(b.position, t),
        uv: a.uv.lerp(b.uv, t),
        light_uv: a.light_uv.lerp(b.light_uv, t),
        color: a.color,
        skin: None,
        normal: a.normal,
    }
}

/// Parts outside a volume, or None when the volume misses the triangle.
pub fn triangle_minus_box(tri: [Vertex; 3], volume: Aabb) -> Option<Vec<[Vertex; 3]>> {
    let mut rest = tri.to_vec();
    let mut out = Vec::new();
    for axis in 0..3 {
        for (limit, sign) in [(volume.min[axis], 1.), (volume.max[axis], -1.)] {
            if rest.iter().all(|v| (v.position[axis] - limit) * sign >= 0.) {
                continue;
            }
            let outside = clip(&rest, axis, limit, -sign);
            rest = clip(&rest, axis, limit, sign);
            if rest.len() < 3 {
                return None;
            }
            if outside.len() >= 3 {
                out.extend(fan(&outside));
            }
        }
    }
    Some(out)
}

/// The parts of triangle `tri` outside the convex volume that the half-spaces
/// `normal . p <= distance` bound: empty when it lies wholly inside.
pub fn triangle_minus_planes(tri: [Vertex; 3], planes: &[Plane]) -> Vec<[Vertex; 3]> {
    let mut rest = tri.to_vec();
    let mut out = Vec::new();
    for &plane in planes {
        let outside = clip_by_plane(&rest, plane, 1.);
        rest = clip_by_plane(&rest, plane, -1.);
        if outside.len() >= 3 {
            out.extend(fan(&outside));
        }
        if rest.is_empty() {
            break;
        }
    }
    out
}

/// The part of triangle `tri` inside the half-spaces `normal . p <= distance`, as triangles.
pub fn triangle_in_planes(tri: [Vertex; 3], planes: &[Plane]) -> Vec<[Vertex; 3]> {
    let mut poly = tri.to_vec();
    for &plane in planes {
        poly = clip_by_plane(&poly, plane, -1.);
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    fan(&poly)
}

/// Clips a convex polygon to `side * (normal . p - distance) >= 0`.
fn clip_by_plane(poly: &[Vertex], plane: Plane, side: f32) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for (i, a) in poly.iter().enumerate() {
        let b = &poly[(i + 1) % poly.len()];
        let da = (plane.normal.dot(a.position) - plane.distance) * side;
        let db = (plane.normal.dot(b.position) - plane.distance) * side;
        if da >= 0. {
            out.push(a.clone());
        }
        if (da >= 0.) != (db >= 0.) {
            out.push(lerp(a, b, da / (da - db)));
        }
    }
    out
}

/// The parts of triangle `tri` outside `hole` (tangent axes `t`), as triangles.
pub fn triangle_minus_rect(tri: [Vertex; 3], t: (usize, usize), hole: Rect) -> Vec<[Vertex; 3]> {
    let base = tri.to_vec();
    let regions = [
        clip(&base, t.0, hole.min.x, -1.),
        clip(&base, t.0, hole.max.x, 1.),
        clip(
            &clip(&clip(&base, t.0, hole.min.x, 1.), t.0, hole.max.x, -1.),
            t.1,
            hole.min.y,
            -1.,
        ),
        clip(
            &clip(&clip(&base, t.0, hole.min.x, 1.), t.0, hole.max.x, -1.),
            t.1,
            hole.max.y,
            1.,
        ),
    ];
    regions
        .iter()
        .filter(|p| p.len() >= 3)
        .flat_map(|p| fan(p))
        .collect()
}

/// The part of triangle `tri` inside `rect` (tangent axes `t`), as triangles.
pub fn triangle_in_rect(tri: [Vertex; 3], t: (usize, usize), rect: Rect) -> Vec<[Vertex; 3]> {
    let mut poly = tri.to_vec();
    for (axis, limit, side) in [
        (t.0, rect.min.x, 1.),
        (t.0, rect.max.x, -1.),
        (t.1, rect.min.y, 1.),
        (t.1, rect.max.y, -1.),
    ] {
        poly = clip(&poly, axis, limit, side);
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    fan(&poly)
}

/// A convex polygon as a triangle fan, without slivers.
fn fan(poly: &[Vertex]) -> Vec<[Vertex; 3]> {
    let mut out: Vec<[Vertex; 3]> = (1..poly.len() - 1)
        .map(|i| [poly[0].clone(), poly[i].clone(), poly[i + 1].clone()])
        .collect();
    out.retain(|t| area(t) > 1e-3);
    out
}

fn area(t: &[Vertex; 3]) -> f32 {
    (t[1].position - t[0].position)
        .cross(t[2].position - t[0].position)
        .length()
        * 0.5
}

/// Unlit vertex at `position` with world-planar texture coordinates.
pub fn planar_vertex(position: Vec3, facing: Facing, repeat: f32) -> Vertex {
    let (a, b) = facing.tangents();
    Vertex {
        position,
        uv: Vec2::new(position[a], -position[b]) / repeat,
        color: [255; 4],
        light_uv: Vec2::ZERO,
        skin: None,
        normal: facing.normal(),
    }
}

/// One quad in the plane `facing.axis = at`, covering `rect`, front side toward `facing`.
/// Wound like decoded BSP faces (clockwise seen from the front): the host flips every world
/// surface after extensions run.
pub fn quad(material: &str, facing: Facing, at: f32, rect: Rect, repeat: f32) -> Surface {
    let (a, b) = facing.tangents();
    let corner = |u: f32, v: f32| {
        let mut p = Vec3::ZERO;
        p[facing.axis] = at;
        p[a] = u;
        p[b] = v;
        planar_vertex(p, facing, repeat)
    };
    let vertices = vec![
        corner(rect.min.x, rect.min.y),
        corner(rect.max.x, rect.min.y),
        corner(rect.max.x, rect.max.y),
        corner(rect.min.x, rect.max.y),
    ];
    let e1 = vertices[1].position - vertices[0].position;
    let e2 = vertices[2].position - vertices[0].position;
    let indices = if e1.cross(e2).dot(facing.normal()) < 0. {
        vec![0, 1, 2, 0, 2, 3]
    } else {
        vec![0, 2, 1, 0, 3, 2]
    };
    Surface {
        background: false,
        material: material.to_owned(),
        vertices,
        indices,
        lightmap: None,
        flex_source: None,
    }
}

/// `outer` minus every rectangle of `holes` (which must lie inside it and not overlap), as
/// rectangles: columns between hole edges, split around the holes they cross.
pub fn rect_minus(outer: Rect, holes: &[Rect]) -> Vec<Rect> {
    let mut xs: Vec<f32> = vec![outer.min.x, outer.max.x];
    xs.extend(holes.iter().flat_map(|h| [h.min.x, h.max.x]));
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    let mut out = Vec::new();
    for pair in xs.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        let mut ys: Vec<(f32, f32)> = holes
            .iter()
            .filter(|h| h.min.x <= x0 && h.max.x >= x1)
            .map(|h| (h.min.y, h.max.y))
            .collect();
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut y = outer.min.y;
        for (h0, h1) in ys.into_iter().chain([(outer.max.y, outer.max.y)]) {
            if h0 > y {
                out.push(Rect {
                    min: Vec2::new(x0, y),
                    max: Vec2::new(x1, h0),
                });
            }
            y = y.max(h1);
        }
    }
    out
}

/// One face of box `b` in the plane `facing.axis = at`, front side toward `facing`.
pub fn box_face(material: &str, facing: Facing, at: f32, b: Aabb, repeat: f32) -> Surface {
    let (x, y) = facing.tangents();
    let rect = Rect {
        min: Vec2::new(b.min[x], b.min[y]),
        max: Vec2::new(b.max[x], b.max[y]),
    };
    quad(material, facing, at, rect, repeat)
}
