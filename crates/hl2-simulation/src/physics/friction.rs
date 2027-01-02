//! Per-step physics collision and sliding friction event collection
//! (VPhysics collision & friction energy in `kg * in^2 / s^2`).

use super::impacts::bearing;
use super::{Physics, PreStep, SCALE};
use glam::Vec3;
use rapier3d::prelude::{Collider, ContactPair, RigidBodyHandle};
use std::collections::HashMap;

/// Minimum sliding speed (`in/s`) to evaluate friction audio, skipping resting stacks.
const MIN_SLIDE_SPEED: f32 = 8.;
/// Minimum Source friction energy (`kg * in^2 / s^2`, `PhysFrictionSound`).
pub const MIN_FRICTION_ENERGY: f32 = 75.;

/// One sliding contact pair's Source friction event for `PhysFrictionSound`.
#[derive(Clone, Debug)]
pub struct PhysicsFriction {
    /// Entity ids; None for world geometry and free bodies.
    pub entities: [Option<usize>; 2],
    /// Whether each side is a simulated dynamic body (`CBaseEntity::VPhysicsFriction` object).
    pub dynamic: [bool; 2],
    /// Surfaceprop of authored bodies; None when the collider carries none (world).
    pub surfaceprops: [Option<String>; 2],
    pub position: Vec3,
    /// Each side's object origin (`pObject->GetPosition`), contact for fixed geometry.
    pub origins: [Vec3; 2],
    /// Unit contact normal from side 0 into side 1 (Source coordinates).
    pub normal: Vec3,
    /// Dissipated friction work this step (`kg * in^2 / s^2`).
    pub energy: f32,
}

fn contact_velocity(
    before: &HashMap<RigidBodyHandle, PreStep>,
    c: &Collider,
    contact: rapier3d::prelude::Vector,
) -> rapier3d::prelude::Vector {
    c.parent()
        .and_then(|b| before.get(&b))
        .map_or(rapier3d::prelude::Vector::ZERO, |start| {
            start.velocity + start.spin.cross(contact - start.center)
        })
}

fn collider_origin(physics: &Physics, c: &Collider, fallback: Vec3) -> Vec3 {
    c.parent()
        .and_then(|b| physics.bodies.get(b))
        .map_or(fallback, |b| {
            let t = b.position().translation;
            Vec3::new(t.x, t.y, t.z) / SCALE
        })
}

fn is_dynamic(physics: &Physics, c: &Collider) -> bool {
    c.parent()
        .and_then(|b| physics.bodies.get(b))
        .is_some_and(|b| b.is_dynamic())
}

/// What friction took from a sliding pair in this step (N s): what Rapier's solver says, or all
/// that the load allows where friction is not its part (`impacts::rubbing`).
fn pair_friction_impulse(physics: &Physics, pair: &ContactPair) -> f32 {
    let (mut told, mut most) = (0f32, 0f32);
    for manifold in pair.solver_manifolds() {
        let (pair, normal) = ((pair.collider1, pair.collider2), manifold.data.normal);
        let friction = physics
            .world_sides
            .friction(&physics.colliders, pair, normal);
        for point in bearing(manifold) {
            told += point.data.tangent_impulse.norm();
            most += friction.max(0.) * point.data.impulse;
        }
    }
    if told > 0. {
        told
    } else {
        most
    }
}

struct ContactSample {
    position: Vec3,
    origins: [Vec3; 2],
    normal: rapier3d::prelude::Vector,
    relative: rapier3d::prelude::Vector,
}

fn evaluate_friction(
    physics: &Physics,
    pair: &ContactPair,
    (c1, c2): (&Collider, &Collider),
    sample: &ContactSample,
) -> Option<PhysicsFriction> {
    let tangent_vel = sample.relative - sample.normal * sample.relative.dot(sample.normal);
    let tangent_speed_si = tangent_vel.length();
    if tangent_speed_si / SCALE < MIN_SLIDE_SPEED {
        return None;
    }
    let impulse_si = pair_friction_impulse(physics, pair);
    let energy = (impulse_si * tangent_speed_si) / (SCALE * SCALE);
    if energy < MIN_FRICTION_ENERGY {
        return None;
    }
    Some(PhysicsFriction {
        entities: [
            (c1.user_data as usize).checked_sub(1),
            (c2.user_data as usize).checked_sub(1),
        ],
        dynamic: [is_dynamic(physics, c1), is_dynamic(physics, c2)],
        surfaceprops: [
            physics.collider_materials.get(&pair.collider1).cloned(),
            physics.collider_materials.get(&pair.collider2).cloned(),
        ],
        position: sample.position,
        origins: sample.origins,
        normal: Vec3::new(sample.normal.x, sample.normal.y, sample.normal.z),
        energy,
    })
}

impl Physics {
    /// Collect this step's continuous sliding friction events (`frictions`).
    pub(super) fn collect_frictions(&mut self, before: &HashMap<RigidBodyHandle, PreStep>) {
        self.frictions.clear();
        for pair in self.narrow.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let (Some(c1), Some(c2)) = (
                self.colliders.get(pair.collider1),
                self.colliders.get(pair.collider2),
            ) else {
                continue;
            };
            let stepped = |c: &Collider| c.parent().is_some_and(|b| before.contains_key(&b));
            if !stepped(c1) && !stepped(c2) {
                continue;
            }
            let max_dist = c1.contact_skin() + c2.contact_skin() + 0.01;
            let Some((manifold, point)) = pair.manifolds().iter().find_map(|m| {
                m.points
                    .iter()
                    .find(|p| p.dist <= max_dist)
                    .or(m.points.first())
                    .map(|p| (m, p))
            }) else {
                continue;
            };
            let contact = c1.position() * point.local_p1;
            let position = Vec3::new(contact.x, contact.y, contact.z) / SCALE;
            let sample = ContactSample {
                position,
                origins: [
                    collider_origin(self, c1, position),
                    collider_origin(self, c2, position),
                ],
                normal: manifold.data.normal,
                relative: contact_velocity(before, c1, contact)
                    - contact_velocity(before, c2, contact),
            };
            if let Some(friction) = evaluate_friction(self, pair, (c1, c2), &sample) {
                self.frictions.push(friction);
            }
        }
    }
}
