//! Contact hooks: which pairs make contacts (player shadow, hitboxes, ragdoll self
//! collisions, clip brushes, logic_collision_pair, untouched sleepers) and the per-side
//! world materials and shared margin applied to solver contacts. Points that close fast go to
//! `impacts` instead of the solver.

use super::WorldSideMaterials;
use rapier3d::prelude::{
    ColliderHandle, ColliderSet, ContactModificationContext, ModifiableContacts, PairFilterContext,
    PhysicsHooks, RigidBodyHandle, SolverFlags,
};

/// How near the line that it turns about an object on two ball sockets passes through the world
/// (metres; four units).
const SOCKET: f32 = 4. * super::SCALE;

impl PhysicsHooks for WorldSideMaterials {
    /// The player controller's contact filter: the shadow touches only movable
    /// (dynamic) bodies, never world geometry, doors or the object the player holds.
    fn filter_contact_pair(&self, context: &PairFilterContext) -> Option<SolverFlags> {
        if self.hitboxes.contains(&context.collider1) || self.hitboxes.contains(&context.collider2)
        {
            return None;
        }
        if self.untouched.undisturbed(context) {
            return None;
        }
        if let (Some(a), Some(b)) = (context.rigid_body1, context.rigid_body2) {
            if let (Some(&(sa, da)), Some(&(sb, db))) =
                (self.ragdoll_bodies.get(&a), self.ragdoll_bodies.get(&b))
            {
                if (sa == sb && !self.ragdoll_pairs.contains(&(a, b))) || (sa != sb && da && db) {
                    return None;
                }
            }
        }
        let clip = |c| self.clip_brushes.contains(&c);
        if (clip(context.collider1) || clip(context.collider2))
            && !super::vehicles::meets_clip(context)
        {
            return None;
        }
        if !self.world_disabled_bodies.is_empty() {
            let world = |c| {
                context
                    .colliders
                    .get(c)
                    .is_some_and(|c| c.parent().is_none() && c.user_data == 0)
            };
            let disabled = |b: Option<RigidBodyHandle>| {
                b.is_some_and(|b| self.world_disabled_bodies.contains(&b))
            };
            if (disabled(context.rigid_body1) && world(context.collider2))
                || (disabled(context.rigid_body2) && world(context.collider1))
            {
                return None;
            }
        }
        if !self.disabled_pairs.is_empty() {
            let entity = |c| {
                context
                    .colliders
                    .get(c)
                    .and_then(|c| (c.user_data as usize).checked_sub(1))
            };
            if let (Some(a), Some(b)) = (entity(context.collider1), entity(context.collider2)) {
                if self.disabled_pairs.contains(&(a.min(b), a.max(b))) {
                    return None;
                }
            }
        }
        let other = if self.shadow.contains(&context.collider1) {
            context.rigid_body2
        } else if self.shadow.contains(&context.collider2) {
            context.rigid_body1
        } else {
            return Some(SolverFlags::COMPUTE_RIGID_IMPULSES);
        };
        let (handle, body) = other.and_then(|h| context.bodies.get(h).map(|b| (h, b)))?;
        (body.is_dynamic() && !self.shadow.excluded.contains(&handle))
            .then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }
    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        // VPhysics keeps one collision margin per contact pair, but Rapier adds both
        // colliders' skins: two props would rest a full margin further apart than a
        // prop on the floor (owner report: stacked crates sat higher than native).
        let colliders = context.colliders;
        let skin = |c| colliders.get(c).map_or(0., |c| c.contact_skin());
        let bodies = context.bodies;
        let fixed =
            |b: Option<RigidBodyHandle>| b.and_then(|b| bodies.get(b)).is_none_or(|b| b.is_fixed());
        let shared = skin(context.collider1).min(skin(context.collider2));
        // An object that a motor turns in place passes what is within its margin: Rapier's
        // joint and contact would jam it (d1_canals_03's stirrer).
        let margin_of = |c: ColliderHandle, b: Option<RigidBodyHandle>, other| {
            let held = b.is_some_and(|b| self.turned_in_place.contains(&b)) && fixed(other);
            if held {
                skin(c)
            } else {
                0.
            }
        };
        let margin = margin_of(context.collider1, context.rigid_body1, context.rigid_body2)
            + margin_of(context.collider2, context.rigid_body2, context.rigid_body1);
        let (collider1, collider2) = (context.collider1, context.collider2);
        let ModifiableContacts::Rigid(manifold) = &mut context.contacts else {
            return;
        };
        // The gate over the pit of ep1_citadel_00 turns with its rail inside world brackets that
        // its corners do not clear. The native game lets it fall; Rapier would jam it.
        for (body, other) in [
            (context.rigid_body1, context.rigid_body2),
            (context.rigid_body2, context.rigid_body1),
        ] {
            let line = body.and_then(|b| self.hung.get(&b));
            if let Some((point, along)) = line.filter(|_| fixed(other)) {
                let off = |at: glam::Vec3| (at - *point).reject_from_normalized(*along).length();
                (manifold.solver_contacts).retain(|c| off(c.anchor1) > SOCKET);
            }
        }
        if shared + margin > 0. {
            for contact in manifold.solver_contacts.iter_mut() {
                contact.dist += shared + margin;
            }
        }
        let pair = (collider1, collider2);
        if let Some((friction, restitution)) = self.side_surface(colliders, pair, *manifold.normal)
        {
            // Rapier 0.36 keeps friction and restitution per manifold (0.26: per contact,
            // where every contact got these same values).
            *manifold.friction = friction;
            *manifold.restitution = restitution;
        }
        let handles = [context.rigid_body1, context.rigid_body2];
        (self.shadow).carry([collider1, collider2], handles, manifold.solver_contacts);
        self.take_impacts((bodies, colliders), (handles, pair), manifold);
    }
}

impl WorldSideMaterials {
    /// Friction and elasticity of a pair with the world, whose sides have materials of their
    /// own; `normal` is from the first collider to the second.
    pub(super) fn side_surface(
        &self,
        colliders: &ColliderSet,
        pair: (ColliderHandle, ColliderHandle),
        normal: glam::Vec3,
    ) -> Option<(f32, f32)> {
        let skin = |c| colliders.get(c).map_or(0., |c| c.contact_skin());
        if skin(pair.0).min(skin(pair.1)) > 0. {
            return None;
        }
        let first = self.side(pair.0, normal).map(|side| (side, pair.1));
        let (side, other) =
            first.or_else(|| self.side(pair.1, -normal).map(|side| (side, pair.0)))?;
        // Multiply combine, as for every other surfaceprop pair.
        let other = colliders.get(other);
        let (friction, restitution) = other.map_or((1., 0.), |c| (c.friction(), c.restitution()));
        Some((side.friction * friction, side.restitution * restitution))
    }
}
