//! Objects that start asleep (SF_PHYSPROP_START_ASLEEP, SF_PHYSBOX_ASLEEP) or are put to sleep by
//! an input stay as they are, in the air if need be, until something touches or moves them.
//!
//! IVP tests nothing against such an object but what moves, and wakes it when that reaches it.
//! Rapier wakes a body for every new contact and for every collider near it that is moved, shown
//! or hidden from outside, whether they touch or not. d1_trainstation_02's cupcop_can fell into
//! the trash can under it and set off the cop's scene; d1_trainstation_01's suitcases woke as
//! they appeared, where the native ones sleep until a passenger's box is within 0.05 units, one of
//! them for good. So until it is touched such an object weighs nothing here, meets only what
//! reaches it, and sleeps again after a step that has not moved it.

use super::Physics;
use glam::Vec3;
use rapier3d::parry::query;
use rapier3d::prelude::{ActiveHooks, ColliderHandle, PairFilterContext, RigidBodyHandle};
use std::collections::{HashMap, HashSet};

/// Slower than this (m/s and rad/s, squared) and nearer than this to where it slept (m) nothing has
/// pushed it: rounding alone moves what stands 100 m from the map's middle by 0.00001 m.
const STILL: f32 = 1e-6;
const IN_PLACE: f32 = 1e-4;

/// The objects that nothing has touched yet.
#[derive(Default)]
pub struct Untouched {
    /// Where each sleeps (m).
    bodies: HashMap<RigidBodyHandle, Vec3>,
    /// The colliders of doors, people and the like that went somewhere since the last step.
    moved: HashSet<ColliderHandle>,
}

impl Untouched {
    pub(super) fn note_moved(&mut self, colliders: &[ColliderHandle]) {
        if !self.bodies.is_empty() {
            self.moved.extend(colliders);
        }
    }

    /// Takes the object out: it is like any other from now on.
    pub(super) fn remove(&mut self, body: RigidBodyHandle) -> bool {
        !self.bodies.is_empty() && self.bodies.remove(&body).is_some()
    }

    /// Whether a pair makes no contact because one of the two is such an object and the other does
    /// not reach it. What stands still never does: d2_coast_04's road signs stand on constraints
    /// that bear less than they weigh.
    pub(super) fn undisturbed(&self, context: &PairFilterContext) -> bool {
        if self.bodies.is_empty() {
            return false;
        }
        let pair = [
            (context.rigid_body1, context.collider1),
            (context.rigid_body2, context.collider2),
        ];
        let (body, collider) =
            match pair.map(|(b, _)| b.is_some_and(|b| self.bodies.contains_key(&b))) {
                [false, false] => return false,
                [true, true] => return true,
                [true, false] => pair[1],
                [false, true] => pair[0],
            };
        let body = body.and_then(|b| context.bodies.get(b));
        !body.is_some_and(|b| b.is_dynamic()) && !(self.moved.contains(&collider) && meet(context))
    }
}

fn meet(context: &PairFilterContext) -> bool {
    let pair = [context.collider1, context.collider2].map(|c| context.colliders.get(c));
    let [Some(a), Some(b)] = pair else {
        return false;
    };
    let test = query::intersection_test(a.position(), a.shape(), b.position(), b.shape());
    test.map_or(true, |found| found.intersecting)
}

impl Physics {
    /// The objects of a new map that are asleep.
    pub(super) fn leave_all_asleep(&mut self) {
        let asleep = self.bodies.iter().filter(|(_, b)| b.is_sleeping());
        for handle in asleep.map(|(handle, _)| handle).collect::<Vec<_>>() {
            self.leave_asleep(handle);
        }
    }

    /// An object that sleeps is left alone until it is touched.
    pub(super) fn leave_asleep(&mut self, handle: RigidBodyHandle) {
        let body = self.bodies.get_mut(handle);
        let body = body.filter(|b| b.is_dynamic() && b.is_sleeping() && b.gravity_scale() == 1.);
        let Some(body) = body else {
            return;
        };
        body.set_gravity_scale(0., false);
        for &c in body.colliders() {
            if let Some(collider) = self.colliders.get_mut(c) {
                collider
                    .set_active_hooks(collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS);
            }
        }
        let place = body.translation();
        self.world_sides.untouched.bodies.insert(handle, place);
    }

    /// Something is about to move the object.
    pub(crate) fn touch(&mut self, handle: RigidBodyHandle) {
        if self.world_sides.untouched.remove(handle) {
            if let Some(body) = self.bodies.get_mut(handle) {
                body.set_gravity_scale(1., false);
            }
        }
    }

    /// After a step: what it set moving is touched, the others sleep on.
    pub(super) fn rest_untouched(&mut self) {
        let untouched = &mut self.world_sides.untouched;
        untouched.moved.clear();
        let bodies = &self.bodies;
        let awake = |h: &RigidBodyHandle| bodies.get(*h).is_some_and(|b| !b.is_sleeping());
        let woken = untouched.bodies.iter().filter(|(handle, _)| awake(handle));
        let mut woken: Vec<_> = woken.map(|(handle, place)| (*handle, *place)).collect();
        woken.sort_unstable_by_key(|(handle, _)| handle.into_raw_parts());
        for (handle, place) in woken {
            let body = &mut self.bodies[handle];
            let speed = body.linvel().length_squared() + body.angvel().length_squared();
            if speed > STILL || body.translation().distance(place) > IN_PLACE {
                self.touch(handle);
            } else {
                body.sleep();
            }
        }
    }

    /// IPhysicsObject::Wake and Sleep.
    pub fn rest_object(&mut self, id: usize, rest: bool) {
        let Some(&handle) = self.dynamic.get(&id) else {
            return;
        };
        match (self.bodies.get_mut(handle), rest) {
            (Some(body), true) => {
                body.sleep();
                self.leave_asleep(handle);
            }
            (Some(body), false) => body.wake_up(true),
            (None, _) => {}
        }
    }

    /// The entity's body mass (kg) and whether it is asleep and moveable (IsAsleep, IsMoveable:
    /// simulated, not motion-disabled), for CZombieSwatEntitiesEnum.
    pub fn entity_rest_state(&self, id: usize) -> Option<(f32, bool, bool)> {
        let body = self.bodies.get(*self.dynamic.get(&id)?)?;
        Some((
            body.mass(),
            body.is_sleeping(),
            body.is_dynamic() && body.is_enabled(),
        ))
    }
}
