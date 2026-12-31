//! Free rotation. What spins in the air keeps its angular momentum, so a can knocked off a bin
//! tumbles while it turns about its axis. Rapier steps that implicitly, which eats up a fast spin
//! (a fifth of that can's in a third of a second); the retail game's can follows the exact motion
//! to a few hundredths of a degree and loses only what the air takes. So whatever spins fast and
//! touches nothing gets the exact motion after Rapier's step.

use super::pre_step::PreStep;
use super::Physics;
use glam::{Quat, Vec3};
use rapier3d::prelude::{Pose, RigidBody, RigidBodyHandle};
use std::collections::HashMap;

/// What turns less than this in a step (radians) stays with Rapier, which does it well enough.
const SLOW: f32 = 0.05;
/// The longest turn (radians) of one part of a step.
const PART: f32 = 0.1;

/// Bodies with their rotation and spin.
pub(super) type Tumbling = Vec<(RigidBodyHandle, Quat, Vec3)>;

/// The change of a free body's `spin` along its principal axes.
fn change(inertia: Vec3, spin: Vec3) -> Vec3 {
    -spin.cross(inertia * spin) / inertia
}

/// How a free body turned (from its principal axes to the world) goes on for `dt`.
fn turn(inertia: Vec3, (mut turned, mut spin): (Quat, Vec3), dt: f32) -> (Quat, Vec3) {
    let parts = (spin.length() * dt / PART).ceil().max(1.);
    let h = dt / parts;
    for _ in 0..parts as usize {
        let a = change(inertia, spin);
        let b = change(inertia, spin + a * (0.5 * h));
        let c = change(inertia, spin + b * (0.5 * h));
        let d = change(inertia, spin + c * h);
        turned *= Quat::from_scaled_axis((spin + b * (0.5 * h)) * h);
        spin += (a + 2. * (b + c) + d) * (h / 6.);
    }
    (turned.normalize(), spin)
}

impl Physics {
    fn touches(&self, body: &RigidBody) -> bool {
        body.colliders().iter().any(|&collider| {
            let mut pairs = self.narrow.contact_pairs_with(collider);
            pairs.any(|pair| pair.has_any_active_contact())
        })
    }

    /// What goes into Rapier's step spinning fast, and is free to.
    pub(super) fn tumbling(&self, before: &HashMap<RigidBodyHandle, PreStep>, dt: f32) -> Tumbling {
        let sides = &self.world_sides;
        let fast = |(&body, start): (&RigidBodyHandle, &PreStep)| {
            let b = self.bodies.get(body)?;
            let spin = b.angvel();
            let free = spin.length_squared() * dt * dt > SLOW * SLOW
                && !sides.held.contains(&body)
                && !sides.ragdoll_bodies.contains_key(&body)
                && b.user_torque() == Vec3::ZERO;
            free.then_some((body, start.rotation, spin))
        };
        before.iter().filter_map(fast).collect()
    }

    /// Turns what flew free through the step the way it really does.
    pub(super) fn tumble(&mut self, tumbling: Tumbling, dt: f32) {
        let turned = |(body, rotation, spin): (RigidBodyHandle, Quat, Vec3)| {
            let b = self.bodies.get(body).filter(|b| !self.touches(b))?;
            let props = b.mass_properties().local_mprops;
            let inertia = props.principal_inertia();
            if !(inertia.min_element() > 0. && inertia.is_finite()) {
                return None;
            }
            let own = props.principal_inertia_local_frame;
            let axes = rotation * own;
            let (axes, spin) = turn(inertia, (axes, axes.inverse() * spin), dt);
            let spin = spin / (1. + dt * b.angular_damping());
            let rotation = axes * own.inverse();
            let place = b.center_of_mass() - rotation * b.local_center_of_mass();
            Some((body, Pose::from_parts(place, rotation), axes * spin))
        };
        let free: Vec<_> = tumbling.into_iter().filter_map(turned).collect();
        for (body, pose, spin) in free {
            if let Some(b) = self.bodies.get_mut(body) {
                b.set_position(pose, false);
                b.set_angvel(spin, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A can: a third of the inertia about its axis. Turning about it and tilting at once.
    #[test]
    fn a_free_spin_keeps_its_energy_and_its_angular_momentum() {
        let inertia = Vec3::new(1., 1., 0.3);
        let start = (Quat::IDENTITY, Vec3::new(10., 0., 38.));
        let momentum = |(turned, spin): (Quat, Vec3)| turned * (inertia * spin);
        let energy = |(_, spin): (Quat, Vec3)| (inertia * spin).dot(spin);
        let end = (0..40).fold(start, |now, _| turn(inertia, now, 0.015));
        assert!(momentum(end).distance(momentum(start)) < 0.02 * momentum(start).length());
        assert!((energy(end) / energy(start) - 1.).abs() < 1e-3);
        // Its axis went round a cone meanwhile.
        assert!((end.0 * Vec3::Z).distance(Vec3::Z) > 0.3);
    }
}
