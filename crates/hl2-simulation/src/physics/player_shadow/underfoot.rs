//! What goes along under the feet of a player who walks on it.
//!
//! The retail physics takes the slip out of one contact after the other, once in a step, and the
//! feet come after the floor: a box between the two leaves every step with the speed that the feet
//! gave it. They pull at its top, so a part of the pull only turns it, and what holds it flat takes
//! that part out again. Rapier settles all contacts together, where the floor wins: here the
//! floor's friction carries the body at that speed instead.

use super::{Physics, FRICTION, PRESS, SCALE};
use crate::physics::PLAYER_SHADOW_MASS;
use glam::Vec3;
use rapier3d::prelude::{ColliderHandle, RigidBody, RigidBodyHandle, SolverContacts};

/// This far off its middle (units) a body begins to stay behind, and from the second distance on
/// it stays where it is (measured in the installed game on crates, boxes and a drum).
const OFF_MIDDLE: [f32; 2] = [4., 10.];

/// The player shadow's side of the contact hooks.
#[derive(Default)]
pub struct ShadowSide {
    pub colliders: Vec<ColliderHandle>,
    /// The bodies it must not touch this step (the held object).
    pub excluded: Vec<RigidBodyHandle>,
    /// The body under the feet and how fast they take it along (m/s).
    carried: Option<(RigidBodyHandle, Vec3)>,
    /// What the shadow touched in the last step.
    touched: Vec<RigidBodyHandle>,
}

impl ShadowSide {
    pub fn contains(&self, collider: &ColliderHandle) -> bool {
        self.colliders.contains(collider)
    }

    pub fn touches(&self, body: &RigidBodyHandle) -> bool {
        self.touched.contains(body)
    }

    /// Lets the friction of what the carried body lies on take it along.
    pub fn carry(
        &self,
        colliders: [ColliderHandle; 2],
        bodies: [Option<RigidBodyHandle>; 2],
        contacts: &mut SolverContacts,
    ) {
        if let Some(velocity) = self.pull(colliders, bodies) {
            for contact in contacts.iter_mut() {
                contact.tangent_velocity = velocity;
            }
        }
    }

    /// The velocity of the second body against the first that their friction works for, when one
    /// of them is the carried body and the other does not belong to the feet.
    fn pull(
        &self,
        colliders: [ColliderHandle; 2],
        bodies: [Option<RigidBodyHandle>; 2],
    ) -> Option<Vec3> {
        let (body, velocity) = self.carried?;
        match bodies {
            _ if colliders.iter().any(|c| self.contains(c)) => None,
            [Some(first), _] if first == body => Some(-velocity),
            [_, Some(second)] if second == body => Some(velocity),
            _ => None,
        }
    }
}

/// The share of a pull at the height of the feet that moves the body instead of turning it.
fn moved_share(body: &RigidBody, feet: Vec3, along: Vec3) -> f32 {
    let props = body.mass_properties();
    let above = Vec3::Z * (feet.z * SCALE - body.center_of_mass().z);
    let turn = above.cross(along);
    let turned = turn.dot(props.effective_world_inv_inertia * turn);
    let moved = props.effective_inv_mass.x;
    moved / (moved + turned).max(f32::MIN_POSITIVE)
}

impl Physics {
    /// Notes what the shadow touches as a step begins: its contacts stay with the solver, for
    /// which `carry_underfoot` was fitted.
    pub(in crate::physics) fn note_touched(&mut self) {
        let shadow = &mut self.world_sides.shadow;
        shadow.touched.clear();
        for &own in &shadow.colliders {
            let pairs = self.narrow.contact_pairs_with(own);
            for pair in pairs.filter(|pair| pair.has_any_active_contact()) {
                let sides = [pair.collider1, pair.collider2].into_iter();
                let other = sides.filter(|side| *side != own);
                let bodies = other.filter_map(|side| self.colliders.get(side)?.parent());
                shadow.touched.extend(bodies);
            }
        }
    }

    /// Notes what the feet take along in the next step while the shadow walks at `walk` (units/s).
    pub(super) fn carry_underfoot(
        &mut self,
        ground: Option<RigidBodyHandle>,
        feet: Vec3,
        walk: Vec3,
        dt: f32,
    ) {
        let carried = ground.and_then(|handle| {
            let body = self.bodies.get(handle)?;
            let walk = walk.with_z(0.);
            let speed = walk.length();
            let along = walk.normalize_or_zero();
            let friction = self.colliders.get(*body.colliders().first()?)?.friction();
            let most = FRICTION * friction * PRESS * PLAYER_SHADOW_MASS / body.mass() * dt;
            let off = (feet - body.center_of_mass() / SCALE).dot(along).abs();
            let [near, far] = OFF_MIDDLE;
            let stays = ((far - off) / (far - near)).clamp(0., 1.);
            let speed = (speed * moved_share(body, feet, along)).min(most) * stays;
            (speed > 0.).then_some((handle, along * speed * SCALE))
        });
        self.world_sides.shadow.carried = carried;
    }
}

#[cfg(test)]
mod tests;
