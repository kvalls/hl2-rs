//! The outline that finds a drone through walls: the contour of its body as the camera sees it,
//! or a ring once that would be too small to notice.
use crate::geometry::{Camera, segment};
use glam::{Quat, Vec2, Vec3};
use std::collections::BTreeMap;

/// A body with less than this around its middle, as a part of the image's height, gives way to a
/// ring of this size.
const SMALLEST: f32 = 1. / 80.;
const RING: usize = 12;
/// A contour holds until the eye is this far from where it was found, as a part of its distance.
const HOLDS: f32 = 0.03;

struct Edge {
    ends: [usize; 2],
    /// Of the triangles on its two sides; one at the rim of an open surface.
    normals: (Vec3, Option<Vec3>),
}

/// A model, ready to be asked for its contour from any side.
pub struct Silhouette {
    corners: Vec<Vec3>,
    triangles: Vec<[usize; 3]>,
    edges: Vec<Edge>,
    /// Of the farthest corner from the model's origin.
    radius: f32,
    shade: Shade,
}

/// What was last found of one body.
#[derive(Default)]
pub struct Contour {
    /// The eye it was found from, in the body's space.
    eye: Option<Vec3>,
    lines: Vec<[Vec3; 2]>,
}

impl Silhouette {
    pub fn new(triangles: &[[Vec3; 3]]) -> Self {
        // Texture seams split a corner into several vertices of one place.
        let place = |p: Vec3| (p * 64.).round().as_ivec3().to_array();
        let (mut known, mut corners) = (BTreeMap::new(), Vec::new());
        let mut corner = |p: Vec3| {
            *known.entry(place(p)).or_insert_with(|| {
                corners.push(p);
                corners.len() - 1
            })
        };
        let triangles: Vec<_> = (triangles.iter())
            .map(|t| t.map(&mut corner))
            .filter(|[a, b, c]| a != b && b != c && c != a)
            .collect();
        let mut edges = BTreeMap::new();
        for &[a, b, c] in &triangles {
            let side = |to: usize| corners[to] - corners[a];
            let normal = side(b).cross(side(c)).normalize_or_zero();
            for mut ends in [[a, b], [b, c], [c, a]] {
                ends.sort_unstable();
                let first = Edge {
                    ends,
                    normals: (normal, None),
                };
                (edges.entry(ends))
                    .and_modify(|edge: &mut Edge| edge.normals.1 = Some(normal))
                    .or_insert(first);
            }
        }
        Self {
            radius: corners.iter().fold(0., |r, p| r.max(p.length())),
            corners,
            triangles,
            edges: edges.into_values().collect(),
            shade: Shade::default(),
        }
    }

    /// The image segments of the contour of a body at `origin`; none behind the camera.
    /// `contour` is what was found of the same body before.
    pub fn seen(
        &mut self,
        camera: &Camera,
        (origin, rotation): (Vec3, Quat),
        contour: &mut Contour,
    ) -> Vec<[Vec2; 2]> {
        let Some(centre) = camera.project(origin) else {
            return Vec::new();
        };
        let depth = (origin - camera.origin).dot(camera.forward);
        let scale = camera.size[1] as f32 / 2. / (camera.vertical_fov / 2.).tan();
        let smallest = camera.size[1] as f32 * SMALLEST;
        if self.radius / depth * scale < smallest {
            return ring(centre, smallest);
        }
        let eye = rotation.inverse() * (camera.origin - origin);
        let near = |old: Vec3| old.distance(eye) < eye.length() * HOLDS;
        if !contour.eye.is_some_and(near) {
            contour.eye = Some(eye);
            self.find(eye, &mut contour.lines);
        }
        let place = |p: Vec3| origin + rotation * p;
        let lines = contour.lines.iter();
        lines
            .filter_map(|[a, b]| segment(camera, place(*a), place(*b)))
            .collect()
    }

    /// The outer edges as `eye` sees them.
    fn find(&mut self, eye: Vec3, lines: &mut Vec<[Vec3; 2]>) {
        let turns = |edge: &&Edge| {
            let faces = |normal: Vec3| normal.dot(eye - self.corners[edge.ends[0]]) > 0.;
            let (one, other) = edge.normals;
            other.is_none_or(|other| faces(one) != faces(other))
        };
        let contour: Vec<[usize; 2]> = self.edges.iter().filter(turns).map(|e| e.ends).collect();
        lines.clear();
        let ends = |edge: [usize; 2]| edge.map(|i| self.corners[i]);
        // Right before the body some of it is behind the eye, and nothing is flat.
        if eye.length() < self.radius * 1.5 {
            lines.extend(contour.into_iter().map(ends));
            return;
        }
        let forward = -eye.normalize();
        let (right, up) = forward.any_orthonormal_pair();
        let flat = |p: &Vec3| {
            let way = p - eye;
            Vec2::new(way.dot(right), way.dot(up)) / way.dot(forward)
        };
        let flat: Vec<Vec2> = self.corners.iter().map(flat).collect();
        let shade = &mut self.shade;
        shade.start(flat.iter().fold(0f32, |r, p| r.max(p.length())));
        for triangle in &self.triangles {
            shade.fill(triangle.map(|i| flat[i]));
        }
        let rim = (contour.into_iter()).filter(|edge| shade.at_rim(edge.map(|i| flat[i])));
        lines.extend(rim.map(ends));
    }
}

fn ring(centre: Vec2, radius: f32) -> Vec<[Vec2; 2]> {
    let corner = |i: usize| {
        let turn = std::f32::consts::TAU * i as f32 / RING as f32;
        centre + Vec2::from_angle(turn) * radius
    };
    (0..RING).map(|i| [corner(i), corner(i + 1)]).collect()
}

/// Cells across what a contour covers.
const CELLS: usize = 64;

/// Which cells around a body its triangles cover, to tell its outer line from the folds within.
#[derive(Default)]
struct Shade {
    corner: Vec2,
    cell: f32,
    covered: Vec<bool>,
}

impl Shade {
    fn start(&mut self, radius: f32) {
        // A free cell or two all round.
        let half = radius * 1.08;
        self.corner = Vec2::splat(-half);
        self.cell = half * 2. / CELLS as f32;
        self.covered.clear();
        self.covered.resize(CELLS * CELLS, false);
    }

    fn fill(&mut self, corners: [Vec2; 3]) {
        let [a, b, c] = corners.map(|p| (p - self.corner) / self.cell);
        let limit = Vec2::splat(CELLS as f32 - 1.);
        let low = a.min(b).min(c).floor().clamp(Vec2::ZERO, limit).as_uvec2();
        let high = a.max(b).max(c).floor().clamp(Vec2::ZERO, limit).as_uvec2();
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let p = Vec2::new(x as f32, y as f32) + 0.5;
                let sides = [(a, b), (b, c), (c, a)].map(|(u, v)| (v - u).perp_dot(p - u));
                let inside = sides.iter().all(|s| *s >= 0.) || sides.iter().all(|s| *s <= 0.);
                self.covered[y as usize * CELLS + x as usize] |= inside;
            }
        }
    }

    /// Whether the cells beside the middle of a line are free.
    fn at_rim(&self, [from, to]: [Vec2; 2]) -> bool {
        let middle = (from.midpoint(to) - self.corner) / self.cell;
        let side = (to - from).perp().normalize_or(Vec2::X) * 1.5;
        [middle - side, middle + side].into_iter().any(|p| {
            let on = p.cmpge(Vec2::ZERO).all() && p.cmplt(Vec2::splat(CELLS as f32)).all();
            !on || !self.covered[p.y as usize * CELLS + p.x as usize]
        })
    }
}
