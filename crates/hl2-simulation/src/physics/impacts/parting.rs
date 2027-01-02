//! Two objects that are inside each other, as the retail game parts them: no contact holds them,
//! and every step drives their centers apart until they are free. What stays stuck for some
//! seconds goes to sleep.

use crate::physics::{Physics, SCALE};
use glam::Vec3;
use rapier3d::prelude::RigidBodyHandle;

/// What the lighter one gains (m/s) per second: four times gravity.
const PUSH: f32 = 4. * 600. * SCALE;
/// How long (s) two objects try, and how long they have to be apart to begin anew.
const TRIES: f64 = 3.;
const FORGETS: f64 = 1.;

impl Physics {
    /// Pushes these objects apart, once however many of their pieces are inside each other.
    pub(super) fn part(&mut self, inside: &mut Vec<[RigidBodyHandle; 2]>, dt: f32) {
        let now = self.time;
        let stuck = &mut self.world_sides.impacts.stuck;
        stuck.retain(|_, [_, last]| now - *last <= FORGETS);
        for pair in inside.iter_mut() {
            pair.sort_unstable_by_key(|body| body.into_raw_parts());
        }
        inside.sort_unstable_by_key(|pair| pair.map(|body| body.into_raw_parts()));
        inside.dedup();
        for pair in inside.drain(..) {
            self.push_apart(pair, dt);
            let stuck = &mut self.world_sides.impacts.stuck;
            let [since, last] = stuck.entry(pair).or_insert([now; 2]);
            *last = now;
            if now - *since > TRIES {
                *since = now;
                self.give_up(pair);
            }
        }
    }

    fn push_apart(&mut self, pair: [RigidBodyHandle; 2], dt: f32) {
        let [Some(first), Some(second)] = pair.map(|body| self.bodies.get(body)) else {
            return;
        };
        let away = second.center_of_mass() - first.center_of_mass();
        let away = away.try_normalize().unwrap_or(Vec3::X);
        let push = away * PUSH * dt * first.mass().min(second.mass());
        for (body, push) in pair.into_iter().zip([-push, push]) {
            if let Some(body) = self.bodies.get_mut(body) {
                body.apply_impulse(push, true);
            }
        }
    }

    fn give_up(&mut self, pair: [RigidBodyHandle; 2]) {
        for body in pair {
            if let Some(body) = self.bodies.get_mut(body) {
                body.set_linvel(Vec3::ZERO, false);
                body.set_angvel(Vec3::ZERO, false);
                body.sleep();
            }
        }
    }
}
