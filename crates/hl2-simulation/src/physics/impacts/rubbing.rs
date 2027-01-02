//! Friction of the contacts that last, as the retail game solves it: once per step and apart from
//! what holds the objects up. A contact is a spring to where its surfaces met. It pulls them back
//! there within one step as far as friction allows for the load it bore in the last one, and lets
//! go of what lies farther off than the contacts of its pair can pull in that time. The solver
//! keeps the friction of what the player touches (`underfoot`).

use super::{places, Impacts, Lasting, Pair, SAME};
use crate::physics::pre_step::PreStep;
use crate::physics::{Physics, SCALE};
use glam::{Vec2, Vec3};
use rapier3d::prelude::{
    ColliderHandle, ContactData, ContactManifold, ContactPair, RigidBody, RigidBodyHandle,
    SolverContact, TrackedContact,
};
use std::collections::HashMap;

/// What falls gains this much (m/s) per second.
const GRAVITY: Vec3 = Vec3::new(0., 0., -600. * SCALE);

/// The points of a manifold that bore something in the last step. What the solver did not use
/// keeps the load of an earlier one.
pub(in crate::physics) fn bearing(
    manifold: &ContactManifold,
) -> impl Iterator<Item = &TrackedContact<ContactData>> {
    let used = manifold.data.solver_contacts.iter();
    let point = |used: &SolverContact| manifold.points.get(used.contact_indices()[0] as usize);
    used.filter_map(point).filter(|p| p.data.impulse > 0.)
}

/// How easily a push at a contact moves a body (1/kg), by the easiest of its axes.
fn lightness(body: &RigidBody, arm: Vec3) -> f32 {
    let props = body.mass_properties().local_mprops;
    let arm = (body.rotation() * props.principal_inertia_local_frame).inverse() * arm;
    let squares = arm * arm;
    let around = Vec3::splat(squares.element_sum()) - squares;
    props.inv_mass + (around * props.inv_principal_inertia).max_element()
}

/// What a push along each of two directions changes of the speed along both (1/kg): along the
/// first, across, and along the second.
fn give(body: &RigidBody, arm: Vec3, [u, v]: [Vec3; 2]) -> Vec3 {
    let props = body.mass_properties();
    let (mass, ease) = (props.effective_inv_mass, props.effective_world_inv_inertia);
    let [turn_u, turn_v] = [arm.cross(u), arm.cross(v)];
    Vec3::new(
        u.dot(mass * u) + turn_u.dot(ease * turn_u),
        u.dot(mass * v) + turn_u.dot(ease * turn_v),
        v.dot(mass * v) + turn_v.dot(ease * turn_v),
    )
}

/// Whether friction moves this body.
fn loose(body: &RigidBody) -> bool {
    body.is_dynamic() && !body.is_sleeping()
}

impl Physics {
    /// Brings the lasting contacts of what moved in this step up to date with it.
    pub(super) fn note_loads(&mut self, before: &HashMap<RigidBodyHandle, PreStep>, dt: f32) {
        let mut impacts = std::mem::take(&mut self.world_sides.impacts);
        impacts.loaded.clear();
        let stepped = |collider: ColliderHandle| {
            let body = self.colliders.get(collider).and_then(|c| c.parent());
            body.is_some_and(|body| before.contains_key(&body))
        };
        for body in before.keys().filter_map(|body| self.bodies.get(*body)) {
            for &collider in body.colliders() {
                for contact in self.narrow.contact_pairs_with(collider) {
                    let pair = (contact.collider1, contact.collider2);
                    // Two objects that both moved come here from both sides.
                    let again = collider != pair.0 && stepped(pair.0);
                    let bears = |m: &ContactManifold| bearing(m).next().is_some();
                    let bears = || contact.solver_manifolds().iter().any(bears);
                    if !again
                        && (impacts.lasting.contains_key(&pair) || bears())
                        && (self.world_sides).strikes(&self.bodies, &self.colliders, pair)
                    {
                        self.note_pair(&mut impacts, contact, (before, dt));
                    }
                }
            }
        }
        let order = |c: ColliderHandle| c.into_raw_parts();
        (impacts.loaded).sort_unstable_by_key(|pair| (order(pair.0), order(pair.1)));
        self.world_sides.impacts = impacts;
    }

    fn note_pair(
        &self,
        impacts: &mut Impacts,
        contact: &ContactPair,
        step: (&HashMap<RigidBodyHandle, PreStep>, f32),
    ) {
        let pair = (contact.collider1, contact.collider2);
        let slide = |places: &[Vec3; 2]| {
            self.carried(pair.0, places[0], step) - self.carried(pair.1, places[1], step)
        };
        let lasting = impacts.lasting.entry(pair).or_default();
        for old in lasting.iter_mut() {
            old.load = 0.;
            old.slid += slide(&old.places);
        }
        for manifold in contact.solver_manifolds() {
            for point in bearing(manifold) {
                let places = places(manifold, point);
                // Each is the nearest one of the last step that no other has taken.
                let off = |old: &Lasting| {
                    let [first, second] =
                        [0, 1].map(|side| old.places[side].distance(places[side]));
                    first.min(second)
                };
                let free = (0..lasting.len()).filter(|i| lasting[*i].load <= 0.);
                let old = free
                    .map(|i| (off(&lasting[i]), i))
                    .filter(|(off, _)| *off < SAME)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let normal = manifold.data.normal;
                let solved = manifold.data.friction > 0.;
                let friction = || self.world_sides.friction(&self.colliders, pair, normal);
                let now = Lasting {
                    places,
                    normal: -normal,
                    friction: if solved { 0. } else { friction() },
                    load: point.data.impulse,
                    slid: old.map_or_else(|| slide(&places), |(_, i)| lasting[i].slid),
                };
                match old {
                    Some((_, i)) => lasting[i] = now,
                    None => lasting.push(now),
                }
            }
        }
        if lasting.iter().any(|contact| contact.load > 0.) {
            impacts.loaded.push(pair);
        }
    }

    /// How far a place on a collider got in this step (m).
    fn carried(
        &self,
        collider: ColliderHandle,
        place: Vec3,
        (before, dt): (&HashMap<RigidBodyHandle, PreStep>, f32),
    ) -> Vec3 {
        let collider = &self.colliders[collider];
        let Some((handle, body)) = collider
            .parent()
            .and_then(|handle| Some((handle, self.bodies.get(handle)?)))
        else {
            return Vec3::ZERO;
        };
        let at = *collider.position() * place;
        let Some(start) = before.get(&handle) else {
            return body.velocity_at_point(at) * dt;
        };
        let arm = at - body.center_of_mass();
        let was = start.rotation * (body.rotation().inverse() * arm);
        body.center_of_mass() - start.center + (arm - was)
    }

    /// Lets friction act, before the solver holds up what rests without any.
    pub(in crate::physics) fn rub(&mut self, dt: f32) {
        let mut impacts = std::mem::take(&mut self.world_sides.impacts);
        for pair in &impacts.loaded {
            if let Some(contacts) = impacts.lasting.get_mut(pair) {
                self.pull(*pair, contacts, dt);
            }
        }
        self.world_sides.impacts = impacts;
    }

    fn pull(&mut self, pair: Pair, contacts: &mut [Lasting], dt: f32) {
        let sides = [pair.0, pair.1].map(|c| self.colliders.get(c));
        let [Some(first), Some(second)] = sides else {
            return;
        };
        let handles = [first.parent(), second.parent()];
        let poses = [*first.position(), *second.position()];
        let at = |contact: &Lasting| {
            (poses[0] * contact.places[0]).midpoint(poses[1] * contact.places[1])
        };
        let reach = |contact: &Lasting| {
            let bodies = handles.iter().flatten().filter_map(|b| self.bodies.get(*b));
            let light = bodies.filter(|body| loose(body));
            let light = light.map(|body| lightness(body, at(contact) - body.center_of_mass()));
            contact.friction * contact.load * light.sum::<f32>() * dt
        };
        let farthest: f32 = contacts.iter().map(reach).sum();
        for contact in contacts.iter_mut() {
            let slid = contact.slid.reject_from_normalized(contact.normal);
            contact.slid = slid.clamp_length_max(farthest);
        }
        for contact in contacts.iter().filter(|contact| contact.load > 0.) {
            let at = at(contact);
            let push = self.friction_push(handles, contact, at, dt);
            for (handle, sign) in handles.into_iter().zip([1., -1.]) {
                let body = handle.and_then(|body| self.bodies.get_mut(body));
                if let Some(body) = body.filter(|body| loose(body)) {
                    body.apply_impulse_at_point(push * sign, at, false);
                }
            }
        }
    }

    /// The push (N s) on the first side at `at` that takes the sides back to where they met
    /// within the step, as far as friction can.
    fn friction_push(
        &self,
        handles: [Option<RigidBodyHandle>; 2],
        contact: &Lasting,
        at: Vec3,
        dt: f32,
    ) -> Vec3 {
        let across = contact.normal.any_orthonormal_pair();
        let across = [across.0, across.1];
        let (mut missing, mut gives) = (-contact.slid / dt, Vec3::ZERO);
        for (handle, sign) in handles.into_iter().zip([1., -1.]) {
            let Some(body) = handle.and_then(|body| self.bodies.get(body)) else {
                continue;
            };
            missing -= body.velocity_at_point(at) * sign;
            if loose(body) {
                // The solver's step adds its gravity after this.
                missing -= GRAVITY * body.gravity_scale() * dt * sign;
                gives += give(body, at - body.center_of_mass(), across);
            }
        }
        let det = gives.x * gives.z - gives.y * gives.y;
        if det <= f32::MIN_POSITIVE {
            return Vec3::ZERO;
        }
        let off = Vec2::from(across.map(|axis| missing.dot(axis)));
        let push = Vec2::new(
            gives.z * off.x - gives.y * off.y,
            gives.x * off.y - gives.y * off.x,
        ) / det;
        let push = push.clamp_length_max(contact.friction * contact.load);
        across[0] * push.x + across[1] * push.y
    }
}
