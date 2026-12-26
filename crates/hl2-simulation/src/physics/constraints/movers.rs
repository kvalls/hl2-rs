//! What a constraint may hold on to besides the objects physics moves: brush entities and props the
//! map moves itself (a door, a train: Source gives them a VPhysics shadow) or never moves, and the
//! root solid of a ragdoll.

use super::super::{angles, pose, Physics, SCALE};
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, World};
use rapier3d::prelude::{RigidBodyBuilder, RigidBodyHandle};

/// A mover that is farther away than this after a tick (2000 units/s) was put there
/// (CBaseEntity::Teleport): what hangs on it goes along.
const JUMP: f32 = 2000. * 0.015;

impl Physics {
    /// The body of an entity that a constraint names; None for one without a physics object.
    pub(super) fn attachable(&mut self, world: &World, id: usize) -> Option<RigidBodyHandle> {
        let ragdoll = self.joints.ragdolls.get(&id).copied();
        if let Some(body) = ragdoll.or_else(|| self.object_body(id)) {
            return Some(body);
        }
        if let Some(body) = self.joints.movers.get(&id) {
            return Some(*body);
        }
        let e = &world.entities[id];
        let class = e.class();
        // A brush model or prop that stands still or that other code moves.
        let has_shadow = class.starts_with("func_") && !class.starts_with("func_physbox")
            || class.starts_with("prop_dynamic")
            || class == "prop_door_rotating";
        if !has_shadow {
            return None;
        }
        let turned = e.get("angles").and_then(parse_vec3).unwrap_or(Vec3::ZERO);
        let at = pose(e.origin(), angles(turned));
        let body = (self.bodies).insert(RigidBodyBuilder::kinematic_position_based().pose(at));
        self.joints.movers.insert(id, body);
        Some(body)
    }

    /// An entity that holds a constraint moved: its body follows, and what hangs on it with it.
    pub(in crate::physics) fn follow_mover(&mut self, id: usize, origin: Vec3, rotation: Quat) {
        let Some(&handle) = self.joints.movers.get(&id) else {
            return;
        };
        let to = pose(origin, rotation);
        let Some(body) = self.bodies.get_mut(handle) else {
            return;
        };
        let from = *body.position();
        if from == to {
            return;
        }
        let jumps = from.translation.distance(to.translation) > JUMP * SCALE;
        if jumps {
            body.set_position(to, true);
        } else {
            body.set_next_kinematic_position(to);
        }
        let attached: Vec<_> = (self.joints.made.values())
            .filter(|c| c.bodies.contains(&handle))
            .flat_map(|c| c.bodies)
            .filter(|body| *body != handle)
            .collect();
        for body in attached {
            let Some(body) = self.bodies.get_mut(body).filter(|b| b.is_dynamic()) else {
                continue;
            };
            // PhysTeleportConstrainedEntity.
            if jumps {
                let beside = from.inv_mul(body.position());
                body.set_position(to * beside, true);
            }
            body.wake_up(true);
        }
    }

    /// The movers that hold a constraint and are gone let it go.
    pub(crate) fn free_movers(&mut self, gone: impl Fn(usize) -> bool) {
        let gone: Vec<_> = (self.joints.movers.iter())
            .filter(|(id, body)| {
                gone(**id) && self.bodies.get(**body).is_some_and(|b| b.is_enabled())
            })
            .map(|(_, body)| *body)
            .collect();
        for body in gone {
            self.set_body_enabled(body, false);
        }
    }

    /// A ragdoll of the map exists now: the constraints that name it hold its root solid
    /// (CRagdollProp's VPhysicsGetObject) from here on.
    pub(crate) fn hold_ragdoll(&mut self, world: &World, id: usize, root: RigidBodyHandle) {
        self.joints.ragdolls.insert(id, root);
        let name = world.entities.get(id).and_then(|e| e.get("targetname"));
        let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else {
            return;
        };
        for (constraint, e) in world.entities.iter().enumerate() {
            let names = |key: &str| {
                let value = e.get(key).map(str::trim);
                value.is_some_and(|n| n.eq_ignore_ascii_case(name))
            };
            let made = self.joints.made.contains_key(&constraint);
            let waits = self.joints.waiting.contains(&constraint);
            if !waits && !made && (names("attach1") || names("attach2")) {
                self.add_constraint(world, constraint);
            }
        }
    }
}
