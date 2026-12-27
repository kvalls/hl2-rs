//! The frame around panes: what they leave of a convex outline, as solid bars with the faces one
//! sees. The same for a fixed window in a wall that bends, for a leaf that moves and for the
//! casing around one.

use crate::format::Panel;
use crate::geometry::{Facing, polygon_brush};
use crate::wall::sides::Line;
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Surface};

const SOLID: u32 = 1;
/// Places nearer to each other than this in an outline are one.
const NEAR: f32 = 1e-3;

type Paint<'a> = &'a dyn Fn(&mut Surface, Facing);

/// What the outline of a frame and those of its panes become. Outlines are convex, go
/// counterclockwise in the wall's tangent plane and count from `at`.
pub(crate) struct Bars<'a> {
    pub facing: Facing,
    /// Where the middle of the frame stands across the wall.
    pub middle: &'a Line,
    /// Where the outlines count from, along the wall and up.
    pub at: Vec2,
    /// From where to where it is about the middle.
    pub depth: (f32, f32),
    pub panel: &'a Panel,
    /// Changes a front or back face, which shows the panel, to show something else.
    pub paint: Option<Paint<'a>>,
}

impl Bars<'_> {
    /// The faces and solids of the frame `outline` with `panes` open through it. Its `outer`
    /// edges show if nothing is around it, which only a flat one can have.
    pub fn build(
        &self,
        outline: &[Vec2],
        panes: &[&[Vec2]],
        outer: bool,
    ) -> (Vec<Surface>, Vec<Brush>) {
        debug_assert!(!outer || self.middle.is_flat());
        let (mut surfaces, mut brushes) = (Vec::new(), Vec::new());
        for bar in between(outline, panes) {
            let bar: Vec<Vec2> = bar.iter().map(|&p| p + self.at).collect();
            for (part, _) in self.middle.cut(&bar, &vec![false; bar.len()]) {
                self.bar(&part, (&mut surfaces, &mut brushes));
            }
        }
        for pane in panes {
            self.edges(pane, -1., &mut surfaces);
        }
        if outer {
            self.edges(outline, 1., &mut surfaces);
        }
        (surfaces, brushes)
    }

    /// One bar in one straight piece of the middle line: its solid, its front and its back.
    fn bar(&self, points: &[Vec2], (surfaces, brushes): (&mut Vec<Surface>, &mut Vec<Brush>)) {
        let facing = self.facing;
        let Some(mut brush) = polygon_brush(points, self.depth, facing, Vec3::ZERO, SOLID) else {
            return;
        };
        let slope = self.middle.slope(centre(points));
        slope.brush(&mut brush, facing);
        brushes.push(brush);
        let (along, across) = (Vec3::AXES[facing.tangents().0], Vec3::AXES[facing.axis]);
        for (depth, sign) in [(self.depth.1, 1.), (self.depth.0, -1.)] {
            let corners: Vec<Vec3> = points
                .iter()
                .map(|&p| self.point(p, depth + slope.at(p)))
                .collect();
            let normal = slope.normal(across * sign, facing);
            if let Some(mut face) = self.panel.face(&corners, normal, along) {
                if let Some(paint) = self.paint {
                    let axis = facing.axis;
                    paint(&mut face, Facing { axis, sign });
                }
                surfaces.push(face);
            }
        }
    }

    /// The faces along an outline, that look out of it (`way` 1) or into it (-1).
    fn edges(&self, outline: &[Vec2], way: f32, surfaces: &mut Vec<Surface>) {
        let (a, b) = self.facing.tangents();
        let slope = self.middle.slope(centre(outline) + self.at);
        for (i, &p) in outline.iter().enumerate() {
            let q = outline[(i + 1) % outline.len()];
            let normal = (Vec3::AXES[a] * (q.y - p.y) - Vec3::AXES[b] * (q.x - p.x)) * way;
            let (near, far) = self.depth;
            let corners = [(p, near), (q, near), (q, far), (p, far)].map(|(p, depth)| {
                let p = p + self.at;
                self.point(p, depth + slope.at(p))
            });
            let across = Vec3::AXES[self.facing.axis];
            surfaces.extend(self.panel.face(&corners, normal, across));
        }
    }

    fn point(&self, place: Vec2, across: f32) -> Vec3 {
        let (a, b) = self.facing.tangents();
        let mut p = Vec3::ZERO;
        (p[a], p[b], p[self.facing.axis]) = (place.x, place.y, across);
        p
    }
}

pub(crate) fn centre(points: &[Vec2]) -> Vec2 {
    points.iter().sum::<Vec2>() / points.len() as f32
}

/// The lowest and the highest corner of a box around an outline.
pub(crate) fn bounds(points: &[Vec2]) -> (Vec2, Vec2) {
    points
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        })
}

/// What `panes` leave of `outline`, in convex pieces that do not overlap: columns between the
/// edges of the panes, split around those they cross. Only the piece over a pane whose top is
/// not level is split again, where that bends. The foot of a pane is level.
fn between(outline: &[Vec2], panes: &[&[Vec2]]) -> Vec<Vec<Vec2>> {
    let boxes: Vec<(Vec2, Vec2)> = panes.iter().map(|p| bounds(p)).collect();
    let (lo, hi) = bounds(outline);
    let mut xs = vec![lo.x, hi.x];
    xs.extend(boxes.iter().flat_map(|(lo, hi)| [lo.x, hi.x]));
    sort(&mut xs);
    let mut pieces = Vec::new();
    let mut push = |piece: Vec<Vec2>| {
        if piece.len() > 2 && area(&piece) > NEAR {
            pieces.push(piece);
        }
    };
    for x in xs.windows(2) {
        let mut rest = strip(outline, [x[0], x[1]]);
        let middle = (x[0] + x[1]) / 2.;
        let mut crossed: Vec<usize> = (0..panes.len())
            .filter(|&i| boxes[i].0.x < middle && middle < boxes[i].1.x)
            .collect();
        crossed.sort_by(|&i, &j| boxes[i].0.y.total_cmp(&boxes[j].0.y));
        for i in crossed {
            push(level(&rest, boxes[i].0.y, -1.));
            let top = top(panes[i]);
            if let [(p, q)] = top[..]
                && p.y == q.y
            {
                rest = level(&rest, p.y, 1.);
                continue;
            }
            for (p, q) in top {
                push(above(&strip(&rest, [p.x, q.x]), p, q));
            }
            rest.clear();
        }
        push(rest);
    }
    pieces
}

/// The upper edges of an outline, from left to right.
fn top(outline: &[Vec2]) -> Vec<(Vec2, Vec2)> {
    let ends = outline.iter().zip(outline.iter().cycle().skip(1));
    let mut top: Vec<(Vec2, Vec2)> = ends
        .filter(|(p, q)| q.x < p.x - NEAR)
        .map(|(&p, &q)| (q, p))
        .collect();
    top.reverse();
    top.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    top
}

fn sort(xs: &mut Vec<f32>) {
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|b, a| *b - *a < NEAR);
}

fn area(points: &[Vec2]) -> f32 {
    let ends = points.iter().zip(points.iter().cycle().skip(1));
    ends.map(|(p, q)| p.perp_dot(*q)).sum::<f32>() / 2.
}

fn strip(points: &[Vec2], [x0, x1]: [f32; 2]) -> Vec<Vec2> {
    clip(&clip(points, |p| p.x - x0), |p| x1 - p.x)
}

/// The part under (`way` -1) or over (1) a height.
fn level(points: &[Vec2], z: f32, way: f32) -> Vec<Vec2> {
    clip(points, |p| (p.y - z) * way)
}

/// The part over the line from `p` to `q`, which goes to the right.
fn above(points: &[Vec2], p: Vec2, q: Vec2) -> Vec<Vec2> {
    let along = (q - p).normalize();
    clip(points, |r| along.perp_dot(r - p))
}

/// The part of a convex outline where `inside` is over 0.
fn clip(points: &[Vec2], inside: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let mut part = Vec::with_capacity(points.len() + 1);
    for (i, &p) in points.iter().enumerate() {
        let q = points[(i + 1) % points.len()];
        let (from, to) = (inside(p), inside(q));
        if from >= -NEAR {
            part.push(p);
        }
        if from.min(to) < -NEAR && from.max(to) > NEAR {
            part.push(p.lerp(q, from / (from - to)));
        }
    }
    part
}

#[cfg(test)]
mod tests {
    use super::{area, between};
    use crate::geometry::{Rect, rect_minus};
    use glam::Vec2;

    fn rect([x0, y0, x1, y1]: [f32; 4]) -> Vec<Vec2> {
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .map(Vec2::from)
            .to_vec()
    }

    #[test]
    fn level_panes_leave_the_pieces_that_rect_minus_does() {
        let holes = [
            [2., 2., 17.4, 62.4],
            [20.4, 2., 36., 62.4],
            [2., 64.9, 17.4, 99.5],
            [20.4, 70., 30., 99.5],
        ];
        let outer = [0., 0., 38., 101.5];
        let panes = holes.map(rect);
        let panes: Vec<&[Vec2]> = panes.iter().map(Vec::as_slice).collect();
        let pieces = between(&rect(outer), &panes);
        let as_rect = |[x0, y0, x1, y1]: [f32; 4]| Rect {
            min: Vec2::new(x0, y0),
            max: Vec2::new(x1, y1),
        };
        let expected = rect_minus(as_rect(outer), &holes.map(as_rect));
        assert_eq!(pieces.len(), expected.len());
        for want in expected {
            let same = |p: &Vec<Vec2>| {
                let (lo, hi) = super::bounds(p);
                lo.distance(want.min) < 1e-3 && hi.distance(want.max) < 1e-3
            };
            assert!(pieces.iter().any(same), "{want:?}");
        }
    }

    /// Every place in the outline is in one pane or one bar, never in two bars.
    #[test]
    fn bars_and_panes_cover_an_arch_once() {
        let size = Vec2::new(64., 96.);
        let outline = crate::arch::outline(size, 16.);
        for (columns, rows) in [(1, 1), (3, 3), (2, 4), (4, 2)] {
            let grid = crate::window::Grid::of(columns, rows);
            let panes = grid.panes(size, Some(16.), 1.5);
            assert_eq!(panes.len(), columns * rows);
            let views: Vec<&[Vec2]> = panes.iter().map(Vec::as_slice).collect();
            let pieces = between(&outline, &views);
            let all: f32 = pieces.iter().chain(&panes).map(|p| area(p)).sum();
            assert!((all - area(&outline)).abs() < 0.1, "{all}");
            let within = |p: Vec2, shape: &[Vec2]| {
                let ends = shape.iter().zip(shape.iter().cycle().skip(1));
                ends.into_iter()
                    .all(|(&a, &b)| (b - a).perp_dot(p - a) > 0.)
            };
            for x in -31..31 {
                for y in -47..47 {
                    let p = Vec2::new(x as f32 + 0.37, y as f32 + 0.41);
                    if within(p, &outline) {
                        let hits = pieces.iter().chain(&panes).filter(|s| within(p, s));
                        assert_eq!(hits.count(), 1, "{columns} {rows} {p}");
                    }
                }
            }
        }
    }
}
