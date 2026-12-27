//! Convex polygons in space, cut by planes: what a brush side leaves uncovered, or a box side
//! outside the faces it came with.

use glam::Vec3;
use modkit_core::{Brush, Plane};

/// A convex polygon's corners, in order.
pub type Polygon = Vec<Vec3>;

/// How far a corner may lie past a plane and still count as on it.
const ON_PLANE: f32 = 0.02;
/// A piece narrower than this is a rounding sliver.
const NARROW: f32 = 0.1;
/// Half the size of the square a brush side is cut from: past any map's edge.
const BEYOND: f32 = 65536.;

/// The parts of `polygon` behind and in front of `plane`.
fn split(polygon: &[Vec3], plane: &Plane) -> (Polygon, Polygon) {
    let (mut back, mut front) = (Vec::new(), Vec::new());
    let height = |p: Vec3| plane.normal.dot(p) - plane.distance;
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let (da, db) = (height(a), height(b));
        if da <= ON_PLANE {
            back.push(a);
        }
        if da >= -ON_PLANE {
            front.push(a);
        }
        if da.min(db) < -ON_PLANE && da.max(db) > ON_PLANE {
            let cut = a.lerp(b, da / (da - db));
            back.push(cut);
            front.push(cut);
        }
    }
    (back, front)
}

/// Whether a polygon has no area to speak of.
pub fn is_sliver(polygon: &[Vec3]) -> bool {
    let mut doubled = Vec3::ZERO;
    let mut longest = 0f32;
    for (i, &a) in polygon.iter().enumerate() {
        doubled += (a - polygon[0]).cross(polygon[(i + 1) % polygon.len()] - polygon[0]);
        longest = polygon.iter().fold(longest, |l, &b| l.max(a.distance(b)));
    }
    polygon.len() < 3 || doubled.length() * 0.5 <= longest * NARROW * 0.5
}

/// The part of `polygon` behind every plane; empty when nothing of it is.
pub fn inside(polygon: &[Vec3], planes: &[Plane]) -> Polygon {
    let mut rest = polygon.to_vec();
    for plane in planes {
        rest = split(&rest, plane).0;
        if is_sliver(&rest) {
            return Vec::new();
        }
    }
    rest
}

/// The parts of `polygons` not behind every one of `planes`. One the planes only graze stays
/// whole.
pub fn outside(polygons: Vec<Polygon>, planes: &[Plane]) -> Vec<Polygon> {
    let mut pieces = Vec::new();
    for polygon in polygons {
        if inside(&polygon, planes).is_empty() {
            pieces.push(polygon);
            continue;
        }
        let mut rest = polygon;
        for plane in planes {
            let (back, front) = split(&rest, plane);
            if !is_sliver(&front) {
                pieces.push(front);
            }
            rest = back;
        }
    }
    pieces
}

/// The planes a triangle's edges make along `normal`, facing out of it.
pub fn prism(triangle: [Vec3; 3], normal: Vec3) -> [Plane; 3] {
    let centre = (triangle[0] + triangle[1] + triangle[2]) / 3.;
    std::array::from_fn(|i| {
        let (a, b) = (triangle[i], triangle[(i + 1) % 3]);
        let out = (b - a).cross(normal).normalize_or_zero();
        let out = if out.dot(a - centre) < 0. { -out } else { out };
        Plane {
            normal: out,
            distance: out.dot(a),
        }
    })
}

/// Side `index` of a brush: its plane cut by the others. Empty for a bevel plane, which only
/// touches the brush.
pub fn side(brush: &Brush, index: usize) -> Polygon {
    let Plane { normal, distance } = brush.planes[index];
    let (u, v) = normal.any_orthonormal_pair();
    let corner = |a: f32, b: f32| normal * distance + (u * a + v * b) * BEYOND;
    let mut polygon = vec![
        corner(-1., -1.),
        corner(1., -1.),
        corner(1., 1.),
        corner(-1., 1.),
    ];
    for (i, plane) in brush.planes.iter().enumerate() {
        if i != index {
            polygon = split(&polygon, plane).0;
            if is_sliver(&polygon) {
                return Vec::new();
            }
        }
    }
    polygon
}

/// The polygon's triangles, wound clockwise seen from the side `normal` points to (as decoded
/// BSP faces are), or the other way; none without an area.
pub fn triangles(polygon: &[Vec3], normal: Vec3, clockwise: bool) -> Vec<[Vec3; 3]> {
    let fan =
        (1..polygon.len().saturating_sub(1)).map(|i| [polygon[0], polygon[i], polygon[i + 1]]);
    let wound = fan.filter(|t| area(*t) > 1e-3).map(|[a, b, c]| {
        if is_clockwise([a, b, c], normal) == clockwise {
            [a, b, c]
        } else {
            [a, c, b]
        }
    });
    wound.collect()
}

pub fn is_clockwise([a, b, c]: [Vec3; 3], normal: Vec3) -> bool {
    (b - a).cross(c - a).dot(normal) < 0.
}

pub fn area([a, b, c]: [Vec3; 3]) -> f32 {
    (b - a).cross(c - a).length() * 0.5
}
