//! A wall by its two sides. Each is a line that says where that side stands across the wall at
//! places along it, so a flat wall, one that bends out, in or both ways, and one whose sides
//! differ are all the same thing. Holes go through it from line to line. Places on it are in
//! its facing's tangent plane, so a floor or a ceiling is a wall too.

use crate::format::Panel;
use crate::geometry::{Facing, Rect, polygon_brush};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Plane, Surface};

/// Places nearer to each other than this along a wall are one.
const NEAR: f32 = 0.01;
/// How far something may be from where it belongs across a wall and still count as there.
const FLUSH: f32 = 0.01;
/// How far a hole goes on past both sides of the wall.
const PAST: f32 = 0.5;
const SOLID: u32 = 1;

/// Where something stands across a wall, in world units, at places along it: straight between
/// them and on past the ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The tangent of the wall it bends along: the first or the second.
    run: usize,
    /// Places along that, ascending, each with where it stands. Only one if it is flat.
    points: Vec<Vec2>,
}

/// One straight piece of a line: a place on it (along, across) and how far it goes across for
/// each unit along.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slope {
    run: usize,
    at: Vec2,
    rate: f32,
}

impl Line {
    pub fn flat(at: f32) -> Self {
        Self {
            run: 0,
            points: vec![Vec2::new(0., at)],
        }
    }

    /// Through points (along, across), in order from either end. One that lies on the straight
    /// way between its neighbours is left out, and what stands in one plane is `flat`.
    pub fn through(run: usize, mut points: Vec<Vec2>) -> Result<Self, String> {
        if points.first().map(|p| p.x) > points.last().map(|p| p.x) {
            points.reverse();
        }
        let ordered = points.windows(2).all(|p| p[1].x > p[0].x);
        let numbers = points.iter().all(|p| p.is_finite());
        let Some(&first) = points.first().filter(|_| ordered && numbers) else {
            return Err("its places must go one way along the wall".into());
        };
        if points.iter().all(|p| (p.y - first.y).abs() < FLUSH / 10.) {
            return Ok(Self::flat(first.y));
        }
        let mut line: Vec<Vec2> = Vec::with_capacity(points.len());
        for (i, &p) in points.iter().enumerate() {
            let from = line.last().copied();
            let straight = points.get(i + 1).zip(from).is_some_and(|(&next, from)| {
                ((p - from).perp_dot(next - from) / (next.x - from.x)).abs() < FLUSH / 100.
            });
            if !straight {
                line.push(p);
            }
        }
        Ok(Self { run, points: line })
    }

    pub fn is_flat(&self) -> bool {
        self.points.len() == 1
    }

    /// The tangent of the wall it bends along.
    pub(crate) fn run(&self) -> usize {
        self.run
    }

    /// The straight piece it has at `place`.
    pub(crate) fn slope(&self, place: Vec2) -> Slope {
        let last = self.points.len() - 1;
        let i = match last {
            0 => 0,
            _ => self.points[1..last].partition_point(|p| p.x <= place[self.run]),
        };
        let (a, b) = (self.points[i], self.points[last.min(i + 1)]);
        Slope {
            run: self.run,
            at: a,
            rate: if last == 0 {
                0.
            } else {
                (b.y - a.y) / (b.x - a.x)
            },
        }
    }

    pub fn at(&self, place: Vec2) -> f32 {
        self.slope(place).at(place)
    }

    /// The straight ways between its places at `knots` along it, as a frame keeps to it.
    pub(crate) fn chords(&self, knots: impl Fn(usize) -> Vec<f32>) -> Self {
        if self.is_flat() {
            return self.clone();
        }
        let knots = knots(self.run).into_iter();
        let points = knots.map(|x| Vec2::new(x, self.at(Vec2::splat(x))));
        Self::through(self.run, points.collect()).unwrap_or_else(|_| self.clone())
    }

    /// Where it stands furthest to the side of `sign` between `lo` and `hi` along it.
    pub(crate) fn furthest(&self, (lo, hi): (f32, f32), sign: f32) -> f32 {
        let inside = self.joints().filter(|x| lo < *x && *x < hi);
        let places = inside.chain([lo, hi]).map(|x| self.at(Vec2::splat(x)));
        places.map(|at| at * sign).fold(f32::NEG_INFINITY, f32::max) * sign
    }

    /// The same line, `by` further across.
    pub fn moved(mut self, by: f32) -> Self {
        for p in &mut self.points {
            p.y += by;
        }
        self
    }

    /// The places between its ends where it bends.
    fn joints(&self) -> impl Iterator<Item = f32> + '_ {
        let inner = self.points.len().saturating_sub(2);
        self.points.iter().skip(1).take(inner).map(|p| p.x)
    }

    /// Cuts a convex outline where the line bends, so that each part is in one straight piece
    /// of it. `shown` tells the edges that start at each corner apart, those of the cuts are not.
    pub(crate) fn cut(&self, outline: &[Vec2], shown: &[bool]) -> Vec<(Vec<Vec2>, Vec<bool>)> {
        let mut rest: Vec<(Vec2, bool)> =
            outline.iter().copied().zip(shown.iter().copied()).collect();
        let mut parts = Vec::new();
        for x in self.joints() {
            let low = rest.iter().any(|(p, _)| p[self.run] < x - NEAR);
            let high = rest.iter().any(|(p, _)| p[self.run] > x + NEAR);
            if low && high {
                parts.push(half(&rest, self.run, x, -1.));
                rest = half(&rest, self.run, x, 1.);
            }
        }
        parts.push(rest);
        parts.into_iter().map(|p| p.into_iter().unzip()).collect()
    }
}

/// The part of a convex outline on one side of `x`; the edge along the cut is not shown.
fn half(outline: &[(Vec2, bool)], run: usize, x: f32, side: f32) -> Vec<(Vec2, bool)> {
    let mut part = Vec::with_capacity(outline.len() + 2);
    for (i, &(p, shown)) in outline.iter().enumerate() {
        let q = outline[(i + 1) % outline.len()].0;
        let (from, to) = ((p[run] - x) * side, (q[run] - x) * side);
        if from > 0. || (from == 0. && to > 0.) {
            part.push((p, shown));
        } else if from == 0. {
            part.push((p, shown && to == 0.));
        }
        if from * to < 0. {
            let mut at = p.lerp(q, from / (from - to));
            at[run] = x;
            part.push((at, shown && to > 0.));
        }
    }
    part
}

impl Slope {
    pub(crate) fn at(self, place: Vec2) -> f32 {
        self.at.y + (place[self.run] - self.at.x) * self.rate
    }

    /// The same as seen from `origin`: a place, and where it is across.
    pub(crate) fn about(mut self, origin: Vec2, across: f32) -> Self {
        self.at -= Vec2::new(origin[self.run], across);
        self
    }

    fn axis(self, facing: Facing) -> usize {
        let (a, b) = facing.tangents();
        [a, b][self.run]
    }

    /// The normal of what was flat once it follows the slope; not of unit length.
    pub(crate) fn normal(self, mut n: Vec3, facing: Facing) -> Vec3 {
        n[self.axis(facing)] -= self.rate * n[facing.axis];
        n
    }

    /// Moves a solid built about 0 across a wall onto the slope.
    pub(crate) fn brush(self, brush: &mut Brush, facing: Facing) {
        for p in &mut brush.planes {
            self.plane(p, facing);
        }
    }

    fn plane(self, p: &mut Plane, facing: Facing) {
        let start = self.at.y - self.at.x * self.rate;
        let normal = self.normal(p.normal, facing);
        p.distance = (p.distance + start * p.normal[facing.axis]) / normal.length();
        p.normal = normal.normalize();
    }

    /// Moves a face built about 0 across a wall onto the slope.
    pub(crate) fn surface(self, surface: &mut Surface, facing: Facing) {
        let (a, b) = facing.tangents();
        for v in &mut surface.vertices {
            let place = Vec2::new(v.position[a], v.position[b]);
            v.position[facing.axis] += self.at(place);
            v.normal = self.normal(v.normal, facing).normalize();
        }
    }
}

/// An opening through a wall: its box in the wall's tangent plane, and the rise of its arch.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub rect: Rect,
    pub rise: Option<f32>,
}

impl Hole {
    /// One without an arch.
    pub fn plain(min: Vec2, max: Vec2) -> Self {
        let rect = Rect { min, max };
        Self { rect, rise: None }
    }

    /// Its corners, counterclockwise from the lowest, round the arch.
    pub fn outline(self) -> Vec<Vec2> {
        let Rect { min, max } = self.rect;
        let Some(rise) = self.rise else {
            return vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
        };
        let middle = (min + max) / 2.;
        let arch = crate::arch::outline(max - min, rise);
        arch.into_iter().map(|p| p + middle).collect()
    }
}

/// The wall one opening goes through. Its sides need not match.
#[derive(Clone, Debug)]
pub struct Wall {
    /// The way its front looks.
    pub facing: Facing,
    pub front: Line,
    pub back: Line,
}

/// What stands in an opening, for `Wall::stand`.
pub(crate) struct Filling {
    /// What `depth` counts from: a line it keeps to, or a plane.
    pub from: Line,
    pub depth: Option<f32>,
    /// Half of how deep it is.
    pub half: f32,
}

impl Wall {
    pub fn flat(facing: Facing, front: f32, back: f32) -> Self {
        let (front, back) = (Line::flat(front), Line::flat(back));
        Self {
            facing,
            front,
            back,
        }
    }

    pub fn is_flat(&self) -> bool {
        self.front.is_flat() && self.back.is_flat()
    }

    /// How far `b` is behind `a`.
    fn behind(&self, a: f32, b: f32) -> f32 {
        (a - b) * self.facing.sign
    }

    /// Where its sides bend between `lo` and `hi` along the first (0) or second tangent.
    pub fn bends(&self, run: usize, lo: f32, hi: f32) -> impl Iterator<Item = f32> + '_ {
        let lines = [&self.front, &self.back].into_iter();
        let bends = lines.filter(move |l| l.run == run).flat_map(Line::joints);
        bends.filter(move |x| lo < *x && *x < hi)
    }

    /// The places of `area` where something between the lines may be nearest to a side: they
    /// are all straight in between.
    fn stops(&self, area: Rect, line: &Line) -> Vec<Vec2> {
        let along = |run: usize| {
            let lines = [&self.front, &self.back, line];
            let bends = lines.into_iter().filter(move |l| l.run == run);
            let (lo, hi) = (area.min[run], area.max[run]);
            let inside = bends.flat_map(Line::joints);
            let inside = inside.filter(move |x| lo < *x && *x < hi);
            inside.chain([lo, hi]).collect::<Vec<f32>>()
        };
        let up = along(1);
        let grid = along(0).into_iter();
        grid.flat_map(|x| up.iter().map(move |&y| Vec2::new(x, y)))
            .collect()
    }

    /// How thick the wall is where it is thinnest in `area`; not over 0 where its sides meet.
    pub fn thinnest(&self, area: Rect) -> f32 {
        let stops = self.stops(area, &self.front).into_iter();
        stops
            .map(|p| self.behind(self.front.at(p), self.back.at(p)))
            .fold(f32::INFINITY, f32::min)
    }

    /// The line through the middle of what stands in `area`, at its depth or halfway between the
    /// depths it fits at. None of it may come out of either side.
    pub(crate) fn stand(&self, area: Rect, filling: Filling) -> Result<Line, String> {
        let Filling { from, depth, half } = filling;
        let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
        for p in self.stops(area, &from) {
            let start = from.at(p);
            near = near.max(self.behind(start, self.front.at(p)) + half);
            far = far.min(self.behind(start, self.back.at(p)) - half);
        }
        if near > far + FLUSH {
            let least = near - far;
            return Err(format!(
                "the wall is {least} too thin there for what stands in it"
            ));
        }
        let depth = depth.unwrap_or((near + far) / 2.);
        if !(near - FLUSH..=far + FLUSH).contains(&depth) {
            return Err(format!(
                "depth {depth}: it sticks out of the wall, where it fits from {near} to {far}"
            ));
        }
        Ok(from.moved(-depth * self.facing.sign))
    }

    /// What a hole takes out of the map: straight through, from the plane at `face` or what
    /// stands out of it to the deepest of the back.
    pub fn volume(&self, hole: Hole, face: f32) -> Option<Brush> {
        let (lo, hi) = self.reach(hole.rect);
        // A face of the map in the plane of either end is cut too.
        self.through(hole, (lo.min(face), hi.max(face)), PAST)
    }

    /// From where to where across it its sides are in `area`.
    pub fn reach(&self, area: Rect) -> (f32, f32) {
        let stops = self.stops(area, &self.front).into_iter();
        let sides = stops.flat_map(|p| [self.front.at(p), self.back.at(p)]);
        let none = (f32::INFINITY, f32::NEG_INFINITY);
        sides.fold(none, |(lo, hi), at| (lo.min(at), hi.max(at)))
    }

    /// The inside of a hole from `lo` to `hi` across, and `past` both.
    pub fn through(&self, hole: Hole, (lo, hi): (f32, f32), past: f32) -> Option<Brush> {
        let reach = (lo - past, hi + past);
        match hole.rise {
            Some(_) => polygon_brush(&hole.outline(), reach, self.facing, Vec3::ZERO, SOLID),
            None => Some(crate::compose::prism(self.facing, reach, hole.rect).brush(SOLID)),
        }
    }

    /// What fills it from side to side over a convex outline: a solid for each straight piece.
    pub fn solids(&self, outline: &[Vec2]) -> Vec<Brush> {
        let shown = vec![true; outline.len()];
        let parts = self.front.cut(outline, &shown).into_iter();
        let parts = parts.flat_map(|(part, shown)| self.back.cut(&part, &shown));
        let solid = |part: Vec<Vec2>| {
            let deep = |p: &Vec2| self.behind(self.front.at(*p), self.back.at(*p));
            if part.iter().map(deep).fold(0., f32::max) < NEAR {
                return None;
            }
            let inside = part.iter().sum::<Vec2>() / part.len() as f32;
            let mut brush = polygon_brush(&part, (-1., 1.), self.facing, Vec3::ZERO, SOLID)?;
            for p in &mut brush.planes {
                let looks = p.normal[self.facing.axis] * self.facing.sign;
                if looks != 0. {
                    let side = if looks > 0. { &self.front } else { &self.back };
                    p.distance = 0.;
                    side.slope(inside).plane(p, self.facing);
                }
            }
            Some(brush)
        };
        parts.filter_map(|(part, _)| solid(part)).collect()
    }

    /// The sides of a hole, one face for each edge of its outline, from the front to the back.
    /// `panel` gives what shows on the side that faces a way.
    pub fn sides<'a>(&self, hole: Hole, panel: impl Fn(Vec3) -> &'a Panel) -> Vec<Surface> {
        let outline = hole.outline();
        let ends = outline.iter().zip(outline.iter().cycle().skip(1));
        ends.filter_map(|(&p, &q)| self.side(p, q, &panel))
            .collect()
    }

    fn side<'a>(&self, p: Vec2, q: Vec2, panel: &impl Fn(Vec3) -> &'a Panel) -> Option<Surface> {
        let (a, b) = self.facing.tangents();
        let edge = q - p;
        let normal = Vec3::AXES[b] * edge.x - Vec3::AXES[a] * edge.y;
        let mut stops = vec![0., 1.];
        for line in [&self.front, &self.back] {
            let (start, long) = (p[line.run], edge[line.run]);
            let near = NEAR / long.abs().max(NEAR);
            let bends = line.joints().map(|x| (x - start) / long);
            stops.extend(bends.filter(|t| near < *t && *t < 1. - near));
        }
        stops.sort_by(f32::total_cmp);
        let near = NEAR / edge.length().max(NEAR);
        stops.dedup_by(|b, a| *b - *a < near);
        let rows = stops.iter().map(|&t| {
            let place = p.lerp(q, t);
            let point = |across: f32| {
                let mut v = Vec3::ZERO;
                (v[a], v[b], v[self.facing.axis]) = (place.x, place.y, across);
                v
            };
            [point(self.front.at(place)), point(self.back.at(place))]
        });
        let rows: Vec<[Vec3; 2]> = rows.collect();
        let panel = panel(normal);
        let parts = rows.windows(2).filter_map(|r| {
            let corners = [r[0][0], r[1][0], r[1][1], r[0][1]];
            panel.face(&corners, normal, Vec3::AXES[self.facing.axis])
        });
        parts.reduce(|mut side, part| {
            join(&mut side, part);
            side
        })
    }
}

/// Makes `part` a part of a face.
pub(crate) fn join(face: &mut Surface, part: Surface) {
    let first = face.vertices.len() as u32;
    face.vertices.extend(part.vertices);
    face.indices.extend(part.indices.iter().map(|i| i + first));
}

#[cfg(test)]
mod tests;
