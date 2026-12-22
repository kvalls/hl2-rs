//! Baked light a brush keeps when it leaves the map, and light for faces the map never had
//! one for: the lightmap coordinates of the nearest lit face.

use crate::geometry::Aabb;
use crate::polygon;
use glam::{Vec2, Vec3};
use modkit_core::{Surface, Vertex, World};

/// How much farther a face turned away by a right angle counts when looking for the nearest.
const TURNED: f32 = 64.;

/// A triangle of a lit map face.
#[derive(Clone, Debug, PartialEq)]
pub struct Lit {
    /// The lightmap page.
    pub page: usize,
    pub normal: Vec3,
    pub position: [Vec3; 3],
    pub light_uv: [Vec2; 3],
}

impl Lit {
    pub fn new(surface: &Surface, triangle: [&Vertex; 3]) -> Option<Self> {
        Some(Self {
            page: surface.lightmap?,
            normal: triangle[0].normal,
            position: triangle.map(|v| v.position),
            light_uv: triangle.map(|v| v.light_uv),
        })
    }

    /// Lightmap coordinates at the point of the triangle closest to `p`, so they never leave
    /// the face's own part of the page.
    pub fn at(&self, p: Vec3) -> Vec2 {
        let w = weights(self.position, closest(self.position, p));
        (0..3).map(|i| self.light_uv[i] * w[i]).sum()
    }

    /// The same triangle `by` units away.
    pub fn moved(mut self, by: Vec3) -> Self {
        self.position = self.position.map(|p| p + by);
        self
    }
}

/// The lit triangle to light a face at `p` by: the closest, one facing the same way first.
pub fn nearest(lit: &[Lit], p: Vec3, normal: Vec3) -> Option<&Lit> {
    let far = |l: &&Lit| closest(l.position, p).distance(p) + TURNED * (1. - l.normal.dot(normal));
    lit.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Map triangles (not static props) touching `region`, with their surfaces.
pub fn touching(world: &World, region: Aabb) -> impl Iterator<Item = (&Surface, [&Vertex; 3])> {
    let own = |s: &'_ Surface, t: &[u32; 3]| t.map(|i| s.vertices[i as usize].position);
    let near = move |s: &&Surface, t: &&[u32; 3]| {
        let p = own(s, t);
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        lo.cmple(region.max).all() && hi.cmpge(region.min).all()
    };
    world.surfaces.iter().flat_map(move |s| {
        let triangles = s.indices.as_chunks::<3>().0.iter();
        triangles
            .filter(move |t| near(&s, t))
            .map(move |t| (s, t.map(|i| &s.vertices[i as usize])))
            .filter(|(_, t)| t[0].skin.is_none() && t[0].normal != Vec3::ZERO)
    })
}

/// Barycentric weights of `p`, a point on the triangle's plane (outside it they extrapolate).
pub fn weights([a, b, c]: [Vec3; 3], p: Vec3) -> [f32; 3] {
    let (a, b, c, p) = (a.as_dvec3(), b.as_dvec3(), c.as_dvec3(), p.as_dvec3());
    let normal = (b - a).cross(c - a);
    let whole = normal.length_squared().max(f64::MIN_POSITIVE);
    let v = (p - a).cross(c - a).dot(normal) / whole;
    let w = (b - a).cross(p - a).dot(normal) / whole;
    [(1. - v - w) as f32, v as f32, w as f32]
}

/// The point of a triangle closest to `p`.
pub fn closest(t: [Vec3; 3], p: Vec3) -> Vec3 {
    let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
    let on = p - normal * normal.dot(p - t[0]);
    if polygon::area(t) > 0. && weights(t, on).iter().all(|w| *w >= 0.) {
        return on;
    }
    let edge = |i: usize| {
        let (a, d) = (t[i], t[(i + 1) % 3] - t[i]);
        let along = (p - a).dot(d) / d.length_squared().max(f32::MIN_POSITIVE);
        a + d * along.clamp(0., 1.)
    };
    let edges = [edge(0), edge(1), edge(2)];
    let near = |q: &Vec3| q.distance_squared(p);
    edges
        .into_iter()
        .min_by(|a, b| near(a).total_cmp(&near(b)))
        .unwrap_or(p)
}
