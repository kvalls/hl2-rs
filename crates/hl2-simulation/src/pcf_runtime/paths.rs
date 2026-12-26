//! Paths between two control points (the SDK's CPathParameters: a start, an end, a middle point
//! and its bulge), which hold particles to a curve: lightning, arcs and streams.
use super::{lerp, particle_random, Frame, Particle};
use glam::Vec3;
use source_assets::pcf::Operator;

const BULGE: &str = "bulge control 0=random 1=orientation of start pnt 2=orientation of end point";

pub(super) struct Path {
    start: Vec3,
    middle: Vec3,
    end: Vec3,
    /// How far each particle's own middle may be off, each way.
    random: f32,
}

impl Path {
    /// The path an operator names; `bulge` is the key of its size. Along a control point's
    /// direction the size is a part of the path's length, at random it is in units.
    pub fn new(op: &Operator, bulge: &str, frame: &Frame) -> Self {
        let point =
            |name: &str, default: i32| frame.point(op.int(name).unwrap_or(default).max(0) as usize);
        let from = point("start control point number", 0);
        let to = point("end control point number", 1);
        let (start, end) = (from.origin, to.origin);
        let size = op.float(bulge).unwrap_or(0.);
        let middle = start.lerp(end, op.float("mid point position").unwrap_or(0.5));
        let along = |rotation: glam::Quat| rotation * Vec3::X * size * start.distance(end);
        let (offset, random) = match op.int(BULGE).unwrap_or(0) {
            1 => (along(from.rotation), 0.),
            2 => (along(to.rotation), 0.),
            _ => (Vec3::ZERO, size),
        };
        Self {
            start,
            middle: middle + offset,
            end,
            random,
        }
    }
    /// A particle's place on it, `f` of the way.
    pub fn at(&self, p: &Particle, f: f32) -> Vec3 {
        let off = |axis: usize| particle_random(p.seed, 0x7000 + axis) * 2. - 1.;
        let middle = if self.random == 0. {
            self.middle
        } else {
            self.middle + Vec3::new(off(0), off(1), off(2)) * self.random
        };
        let (a, b) = (self.start.lerp(middle, f), middle.lerp(self.end, f));
        a.lerp(b, f)
    }
}

/// Constrain distance to path between two control points: a particle travels the path in "travel
/// time" and stays within the distances given for its start, middle and end.
pub(super) fn constrain(op: &Operator, particles: &mut [Particle], frame: &Frame) {
    let path = Path::new(op, "random bulge", frame);
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let least = get("minimum distance", 0.);
    let first = get("maximum distance", 100.);
    let or_first = |v: f32| if v < 0. { first } else { v };
    let middle = or_first(get("maximum distance middle", -1.));
    let last = or_first(get("maximum distance end", -1.));
    let time = get("travel time", 10.).max(1e-3);
    for p in particles {
        let f = ((frame.t - p.created) / time).clamp(0., 1.);
        let on = path.at(p, f);
        let most = if f < 0.5 {
            lerp(first, middle, f * 2.)
        } else {
            lerp(middle, last, f * 2. - 1.)
        };
        let off = p.position - on;
        let far = off.length();
        p.position = if far > 1e-4 {
            on + off / far * far.clamp(least.min(most), most)
        } else {
            on
        };
    }
}

/// Position Along Path Sequential: the `made`th particle's place, there and back or from the
/// start again after so many.
pub(super) fn sequential(op: &Operator, p: &Particle, made: u32, frame: &Frame) -> Vec3 {
    let path = Path::new(op, "bulge", frame);
    let count = op.float("particles to map from start to end");
    let steps = (count.unwrap_or(100.) - 1.).max(1.);
    let turn = op.int("restart behavior (0 = bounce, 1 = loop )");
    let along = if turn.unwrap_or(1) != 0 {
        (made as f32 % (steps + 1.)) / steps
    } else {
        let f = (made as f32 / steps) % 2.;
        if f > 1. {
            2. - f
        } else {
            f
        }
    };
    path.at(p, along)
}

#[cfg(test)]
mod tests {
    use super::super::{ControlPoints, Point};
    use super::*;
    use glam::Quat;
    use source_assets::pcf::Value;

    fn particle(position: Vec3) -> Particle {
        Particle {
            position,
            ..Particle::new(position, 0.)
        }
    }
    fn op(params: &[(&str, Value)]) -> Operator {
        Operator {
            function: String::new(),
            params: (params.iter())
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        }
    }

    #[test]
    fn a_particle_travels_the_bulging_path_and_stays_near_it() {
        let mut points = ControlPoints::at(Vec3::ZERO);
        // The end looks up.
        let up = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        points.set(1, Point::new(Vec3::X * 100., up));
        let frame = |t: f32| Frame {
            light: Vec3::ONE,
            t,
            dt: 0.1,
            ratio: 1.,
            points: points.all(),
            last: &[],
            model: points.model,
        };
        let on = op(&[
            (BULGE, Value::Int(2)),
            ("random bulge", Value::Float(0.5)),
            ("maximum distance", Value::Float(0.)),
            ("travel time", Value::Float(2.)),
        ]);
        let mut p = [particle(Vec3::new(7., 9., 3.))];
        for (t, at) in [
            (0., Vec3::ZERO),
            (1., Vec3::new(50., 0., 25.)),
            (2., Vec3::X * 100.),
            (9., Vec3::X * 100.),
        ] {
            constrain(&on, &mut p, &frame(t));
            assert!(
                p[0].position.abs_diff_eq(at, 1e-3),
                "{t}: {}",
                p[0].position
            );
        }
        // A ring around it: no nearer and no farther.
        let ring = op(&[
            ("minimum distance", Value::Float(8.)),
            ("maximum distance", Value::Float(8.)),
        ]);
        p[0].position = Vec3::new(0., 1., 0.);
        constrain(&ring, &mut p, &frame(0.));
        assert!((p[0].position.y - 8.).abs() < 1e-3);
        // Three to a run: there, and back.
        let line = op(&[
            ("particles to map from start to end", Value::Float(3.)),
            (
                "restart behavior (0 = bounce, 1 = loop )",
                Value::Bool(false),
            ),
        ]);
        let x: Vec<f32> = (0..5)
            .map(|made| sequential(&line, &p[0], made, &frame(0.)).x)
            .collect();
        assert_eq!(x, [0., 50., 100., 50., 0.]);
    }
}
