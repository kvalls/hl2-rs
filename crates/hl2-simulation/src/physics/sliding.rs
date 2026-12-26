//! Friction of thrown grenades, against the way each contact slides. The solver bounds friction by
//! the push that every direction would need: a long thin body that lands on one end is then braked
//! across its way more than along it, and the rolled grenade left its line (its native samples run
//! straight on). Their colliders have no friction of their own; it is applied after the step, from
//! what the step pressed each contact with.

use super::Physics;
use glam::Vec3;
use rapier3d::prelude::{Collider, ColliderHandle, ContactPair, RigidBody, RigidBodyHandle};

/// The push of a landing turns the body while it lasts, and with it the way it slides.
const PARTS: usize = 8;
const GRAVITY: f32 = 600. * super::SCALE;
/// Friction during a landing, as a share of what the same push gives at rest: fitted to retail's
/// throws (`frag_replay`), which all agree with 0.45 to 0.55.
const LANDING: f32 = 0.5;

/// One contact of a sliding body: where, with whom, the normal and the most friction can push.
struct Contact {
    point: Vec3,
    other: Option<RigidBodyHandle>,
    normal: Vec3,
    pressed: f32,
    most: f32,
}

/// What presses the body beyond its `weight` is a landing.
fn soften_landing(contacts: &mut [Contact], weight: f32) {
    let all: f32 = contacts.iter().map(|c| c.pressed).sum();
    if all > weight {
        let share = (weight + LANDING * (all - weight)) / all;
        contacts.iter_mut().for_each(|c| c.most *= share);
    }
}

impl Physics {
    /// The collider slides by its own `friction`, with the solver's switched off.
    pub(super) fn slide_by_direction(&mut self, collider: ColliderHandle) {
        if let Some(c) = self.colliders.get_mut(collider) {
            self.sliding.push((collider, c.friction()));
            c.set_friction(0.);
        }
    }

    /// After a step: every sliding body is braked at its contacts.
    pub(super) fn slide(&mut self, dt: f32) {
        let colliders = &self.colliders;
        self.sliding.retain(|&(c, _)| colliders.contains(c));
        for (collider, friction) in self.sliding.clone() {
            let Some(body) = self.colliders.get(collider).and_then(Collider::parent) else {
                continue;
            };
            let mut contacts = self.sliding_contacts(collider, body, friction);
            soften_landing(&mut contacts, self.bodies[body].mass() * GRAVITY * dt);
            for _ in 0..PARTS {
                for contact in &contacts {
                    self.brake(body, contact);
                }
            }
        }
    }

    fn sliding_contacts(
        &self,
        collider: ColliderHandle,
        body: RigidBodyHandle,
        friction: f32,
    ) -> Vec<Contact> {
        let Some(moving) = self.bodies.get(body).filter(|b| !b.is_sleeping()) else {
            return Vec::new();
        };
        let mut contacts = Vec::new();
        for pair in self.narrow.contact_pairs_with(collider) {
            let first = pair.collider1 == collider;
            let partner = if first {
                pair.collider2
            } else {
                pair.collider1
            };
            let Some(other) = self.colliders.get(partner) else {
                continue;
            };
            for (point, normal, impulse) in pressed(pair, first, moving) {
                let side = self.world_sides.side(partner, normal);
                let rough = side.map_or(other.friction(), |s| s.friction);
                contacts.push(Contact {
                    point,
                    other: other.parent(),
                    normal,
                    pressed: impulse,
                    most: friction * rough * impulse / PARTS as f32,
                });
            }
        }
        contacts
    }

    /// One part of a contact's friction: against the slide, and never past its end.
    fn brake(&mut self, body: RigidBodyHandle, contact: &Contact) {
        let Some(moving) = self.bodies.get(body) else {
            return;
        };
        let other = contact.other.and_then(|b| self.bodies.get(b));
        let ground = other.map_or(Vec3::ZERO, |b| b.velocity_at_point(contact.point));
        let slide = moving.velocity_at_point(contact.point) - ground;
        let slide = slide - contact.normal * slide.dot(contact.normal);
        let speed = slide.length();
        if speed < 1e-5 {
            return;
        }
        let way = slide / speed;
        let gives = |b: &RigidBody| {
            let mass = b.mass_properties();
            let arm = (contact.point - mass.world_com).cross(way);
            (mass.effective_inv_mass * way).dot(way)
                + (mass.effective_world_inv_inertia * arm).dot(arm)
        };
        let give = gives(moving) + other.filter(|b| b.is_dynamic()).map_or(0., gives);
        let push = way * (speed / give).min(contact.most);
        if let Some(b) = self.bodies.get_mut(body) {
            b.apply_impulse_at_point(-push, contact.point, false);
        }
        let other = contact.other.and_then(|b| self.bodies.get_mut(b));
        if let Some(b) = other.filter(|b| b.is_dynamic()) {
            b.apply_impulse_at_point(push, contact.point, false);
        }
    }
}

/// The places of a pair where the step pressed: the point, the normal toward the `moving` body and
/// how hard.
fn pressed(pair: &ContactPair, first: bool, moving: &RigidBody) -> Vec<(Vec3, Vec3, f32)> {
    let rapier3d::prelude::PairContacts::Rigid(rigid) = &pair.contacts else {
        return Vec::new();
    };
    let center = moving.mass_properties().world_com;
    let turn = *moving.rotation();
    let mut places = Vec::new();
    for manifold in rigid.solver_manifolds() {
        let data = &manifold.data;
        let normal = if first { -data.normal } else { data.normal };
        for solved in &data.solver_contacts {
            let index = (solved.contact_id[0] & !(1 << 31)) as usize;
            let impulse = manifold.points.get(index).map_or(0., |p| p.data.impulse);
            // An anchor rides with its body, seen from the center of mass.
            let anchor = if first {
                solved.anchor1
            } else {
                solved.anchor2
            };
            if impulse > 0. {
                places.push((center + turn * anchor, normal, impulse));
            }
        }
    }
    places
}
