//! Control points: the places a system is hung on. Point 0 is where the effect is; the others are
//! what the owner names (an `info_particle_system`'s `cpoint1`, ...) and what the system sets
//! itself, from fixed offsets or from the places of its own particles.
use super::Instance;
use glam::{Quat, Vec3};
use serde::Serialize;
use source_assets::pcf::ParticleSystem;

/// The most control points an owner gives: point 0, and the installed maps use no more than two
/// others.
pub const OWNED: usize = 8;
/// The SDK's MAX_PARTICLE_CONTROL_POINTS.
const MOST: usize = 64;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Point {
    pub origin: Vec3,
    pub rotation: Quat,
    /// Somebody gave it a place.
    pub set: bool,
}

impl Point {
    pub fn new(origin: Vec3, rotation: Quat) -> Self {
        Self {
            origin,
            rotation,
            set: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ControlPoints {
    pub points: [Point; OWNED],
    pub count: usize,
    /// The model an effect is on: its world bounds (for Position on Model Random).
    pub model: (Vec3, Vec3),
}

impl ControlPoints {
    /// An effect at one place.
    pub fn at(origin: Vec3) -> Self {
        Self::around(origin, origin)
    }
    /// An effect on a model, in the middle of its bounds.
    pub fn around(low: Vec3, high: Vec3) -> Self {
        let mut points = Self::placed(Point::new((low + high) * 0.5, Quat::IDENTITY));
        points.model = (low, high);
        points
    }
    /// An effect at a point that has a direction too.
    pub fn placed(point: Point) -> Self {
        let mut points = [Point::default(); OWNED];
        points[0] = point;
        Self {
            points,
            count: 1,
            model: (point.origin, point.origin),
        }
    }
    pub fn set(&mut self, number: usize, point: Point) {
        if let Some(own) = self.points.get_mut(number) {
            *own = point;
            self.count = self.count.max(number + 1);
        }
    }
    pub(super) fn all(&self) -> &[Point] {
        &self.points[..self.count]
    }
}

/// Puts a point of a list somewhere; it is turned as point 0 is.
pub(super) fn set(points: &mut Vec<Point>, number: usize, origin: Vec3) {
    if number >= MOST {
        return;
    }
    if points.len() <= number {
        points.resize(number + 1, Point::default());
    }
    let rotation = points[0].rotation;
    points[number] = Point::new(origin, rotation);
}

/// Set Control Point Positions: up to four points at fixed places, in the world or from a point.
pub(super) fn set_points(def: &ParticleSystem, points: &mut Vec<Point>) {
    let sets = def.operators.iter();
    for op in sets.filter(|op| op.function == "Set Control Point Positions") {
        let from = op
            .int("Control Point to offset positions from")
            .unwrap_or(0);
        let from = points.get(from.max(0) as usize).copied();
        let from = from.filter(|p| p.set).unwrap_or(points[0]);
        let world = op.int("Set positions in world space").unwrap_or(0) != 0;
        for [number, place] in [
            ["First Control Point Number", "First Control Point Location"],
            [
                "Second Control Point Number",
                "Second Control Point Location",
            ],
            ["Third Control Point Number", "Third Control Point Location"],
            [
                "Fourth Control Point Number",
                "Fourth Control Point Location",
            ],
        ] {
            let (Some(number), Some(place)) = (op.int(number), op.vector(place)) else {
                continue;
            };
            let at = if world {
                place
            } else {
                from.origin + from.rotation * place
            };
            set(points, number.max(0) as usize, at);
        }
    }
}

/// Set child control points from particle positions: the children whose group it names hang on
/// this system's particles, from the oldest.
pub(super) fn give_points(def: &ParticleSystem, instance: &mut Instance) {
    let gives = def.operators.iter();
    for op in gives.filter(|op| op.function == "Set child control points from particle positions") {
        let get = |name: &str, default: i32| op.int(name).unwrap_or(default).max(0) as usize;
        let group = op.int("Group ID to affect").unwrap_or(0);
        let first = get("First control point to set", 0);
        let count = get("# of control points to set", 1);
        let skip = get("first particle to copy", 0);
        let Instance {
            particles,
            children,
            ..
        } = &mut *instance;
        let of_group = |c: &&mut Instance| c.system.group() == group;
        for child in children.iter_mut().filter(of_group) {
            let given = particles.iter().skip(skip).take(count).enumerate();
            child.given.clear();
            (child.given).extend(given.map(|(i, p)| (first + i, p.position)));
        }
    }
}
