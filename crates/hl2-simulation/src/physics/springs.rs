//! phys_spring (Source SDK server/physobj.cpp CPhysicsSpring): two objects, or an object and the
//! world, pull at each other the harder the farther apart they are. The pull grows with the
//! stretch; `damping` works against its speed along the spring, `relativedamping` against all of
//! it. Retail's own solver for it was not compared.

use super::{Physics, SCALE};
use glam::Vec3;
use modkit_core::World;
use rapier3d::prelude::RigidBodyHandle;

/// SF_SPRING_ONLYSTRETCH: a rope, which pulls and never pushes.
const ONLY_STRETCH: u32 = 1;

/// Where a spring ends: a point of a body in its frame, or of the world (meters).
#[derive(Clone, Copy)]
struct End {
    body: Option<RigidBodyHandle>,
    point: Vec3,
}

pub(super) struct Spring {
    ends: [End; 2],
    constant: f32,
    length: f32,
    damping: f32,
    relative_damping: f32,
    only_stretch: bool,
}

impl Spring {
    /// The force on the first end (newtons), by how the second stands and moves from it.
    fn pull(&self, apart: Vec3, speed: Vec3) -> Vec3 {
        let stretch = apart.length() - self.length;
        if self.only_stretch && stretch <= 0. {
            return Vec3::ZERO;
        }
        let along = apart.normalize_or_zero();
        let damped = self.damping * speed.dot(along);
        along * (self.constant * stretch + damped) + speed * self.relative_damping
    }
}

impl Physics {
    /// The map's springs. Each end belongs to the object it is nearer to; an end without an
    /// object holds on to the world.
    pub(super) fn add_springs(&mut self, world: &World) {
        for e in world.entities.iter().filter(|e| e.class() == "phys_spring") {
            let number = |key: &str, default: f32| {
                let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
                value.filter(|v| v.is_finite()).unwrap_or(default)
            };
            let object = |key: &str| {
                let name = e.get(key).map(str::trim).filter(|n| !n.is_empty())?;
                let named = |e: &modkit_core::Entity| {
                    (e.get("targetname")).is_some_and(|n| n.eq_ignore_ascii_case(name))
                };
                self.object_body(world.entities.iter().position(named)?)
            };
            let bodies = match (object("attach1"), object("attach2")) {
                (None, None) => continue,
                (Some(only), None) => (None, only),
                (first, Some(second)) => (first, second),
            };
            let start = e.origin() * SCALE;
            let end = e.get("springaxis").and_then(modkit_core::parse_vec3);
            let end = end.map_or(start, |end| end * SCALE);
            let Some(second) = self.bodies.get(bodies.1) else {
                continue;
            };
            let center = second.translation();
            let swap = center.distance_squared(end) >= center.distance_squared(start);
            let (start, end) = if swap { (end, start) } else { (start, end) };
            let length = number("length", 0.) * SCALE;
            let hold = |body: Option<RigidBodyHandle>, point: Vec3| End {
                body,
                point: (body.and_then(|b| self.bodies.get(b)))
                    .map_or(point, |b| b.position().inverse_transform_point(point)),
            };
            let flags = crate::npc_makers::flags(e);
            self.springs.push(Spring {
                ends: [hold(bodies.0, start), hold(Some(bodies.1), end)],
                constant: number("constant", 150.),
                length: if length > 0. {
                    length
                } else {
                    start.distance(end)
                },
                damping: number("damping", 2.),
                relative_damping: number("relativedamping", 0.01),
                only_stretch: flags & ONLY_STRETCH != 0,
            });
        }
    }

    /// One step of every spring whose objects are awake.
    pub(super) fn pull_springs(&mut self, dt: f32) {
        for spring in &self.springs {
            let state = |end: &End| match end.body.and_then(|b| self.bodies.get(b)) {
                Some(body) => {
                    let point = body.position().transform_point(end.point);
                    let awake = body.is_dynamic() && body.is_enabled() && !body.is_sleeping();
                    (point, body.velocity_at_point(point), awake)
                }
                None => (end.point, Vec3::ZERO, false),
            };
            let [(a, a_speed, a_awake), (b, b_speed, b_awake)] = spring.ends.each_ref().map(state);
            if !a_awake && !b_awake {
                continue;
            }
            let impulse = spring.pull(b - a, b_speed - a_speed) * dt;
            if impulse == Vec3::ZERO || !impulse.is_finite() {
                continue;
            }
            for (end, at, impulse) in [(spring.ends[0], a, impulse), (spring.ends[1], b, -impulse)]
            {
                if let Some(body) = end.body.and_then(|b| self.bodies.get_mut(b)) {
                    body.apply_impulse_at_point(impulse, at, true);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_pulls_by_its_stretch_and_a_rope_never_pushes() {
        let end = End {
            body: None,
            point: Vec3::ZERO,
        };
        let mut spring = Spring {
            ends: [end, end],
            constant: 90.,
            length: 4.,
            damping: 2.,
            relative_damping: 0.5,
            only_stretch: true,
        };
        assert_eq!(spring.pull(Vec3::X * 3., Vec3::X), Vec3::ZERO);
        assert_eq!(spring.pull(Vec3::X * 5., Vec3::ZERO), Vec3::X * 90.);
        // Moving apart at 1 m/s: 2 along the spring, 0.5 of all of it.
        assert_eq!(spring.pull(Vec3::X * 5., Vec3::X), Vec3::X * 92.5);
        assert_eq!(spring.pull(Vec3::X * 5., Vec3::Y), Vec3::new(90., 0.5, 0.));
        spring.only_stretch = false;
        assert_eq!(spring.pull(Vec3::X * 3., Vec3::ZERO), Vec3::X * -90.);
    }
}
