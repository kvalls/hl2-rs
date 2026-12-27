//! An NPC's physics shadow: the class hull's box, which goes where the NPC goes and pushes
//! what physics moves at the NPC's own speed (Source SDK server/ai_basenpc.cpp
//! SetupVPhysicsHull, shared/baseentity_shared.cpp VPhysicsInitShadow and server/baseentity.cpp
//! UpdatePhysicsShadowToCurrentPosition).
//!
//! Source's shadow has the model's mass and gives way a little to what it hits; this one does
//! not. Three citizens spin d1_trainstation_01's turnstile at up to 1692, 505 and 519 degrees a
//! second natively and at 682, 1146 and 938 here (300, 1216 and 612 as a box that jumps from
//! place to place, which left it standing still after the first).

use super::{npc_trace, pose, Physics, CONTENTS_MONSTER, SCALE};
use glam::{Quat, Vec3};
use rapier3d::prelude::{ColliderBuilder, ColliderHandle, RigidBodyBuilder, RigidBodyHandle};

/// An NPC's hull box and the body that carries it.
pub(super) struct NpcShadow {
    pub collider: ColliderHandle,
    body: RigidBodyHandle,
    pub(super) mins: Vec3,
    pub(super) maxs: Vec3,
    /// What last ended a move of it (`npc_contacts`).
    pub(super) stop: super::npc_contacts::LastStop,
}

/// The hull box of an instance's entity: its class's, or the one a plain actor names.
pub(super) fn named_hull(
    world: &modkit_core::World,
    instance: &modkit_core::ModelInstance,
) -> Option<(Vec3, Vec3)> {
    let actor = instance.entity.and_then(|id| world.entities.get(id));
    match actor.filter(|e| e.is_plain_actor()) {
        Some(actor) => {
            crate::ai_hull::entity_hull(actor).map(|t| (t.bounds().mins, t.bounds().maxs))
        }
        None => super::npc_hull(&instance.kind),
    }
}
impl NpcShadow {
    /// SetTeleportDistance: half the hull's width; farther than that it is put there.
    fn teleport_distance(&self) -> f32 {
        let size = self.maxs - self.mins;
        (size.x + size.y) * 0.25
    }
}

impl Physics {
    /// The hull box of an NPC of `class` (SOLID_BBOX: never rotated); its model's shape is for
    /// traces only.
    pub(super) fn add_npc_shadow(
        &mut self,
        id: usize,
        class: &str,
        origin: Vec3,
        (mins, maxs): (Vec3, Vec3),
    ) -> ColliderHandle {
        let half = (maxs - mins) * 0.5;
        let body = self.bodies.insert(
            RigidBodyBuilder::kinematic_position_based()
                .pose(pose(origin + (mins + maxs) * 0.5, Quat::IDENTITY)),
        );
        let hull = ColliderBuilder::new(super::SharedShape::cuboid(
            half.x * SCALE,
            half.y * SCALE,
            half.z * SCALE,
        ))
        .friction(0.7)
        .user_data(id as u128 + 1)
        .collision_groups(npc_trace::hull_groups(class));
        let collider = self
            .colliders
            .insert_with_parent(hull, body, &mut self.bodies);
        self.npc_collider_contents
            .insert(collider, CONTENTS_MONSTER);
        self.npc_hulls.insert(
            id,
            NpcShadow {
                collider,
                body,
                mins,
                maxs,
                stop: Default::default(),
            },
        );
        collider
    }

    /// The NPCs whose boxes and bones the player's moves go through until this is called again
    /// (COLLISION_GROUP_NPC_ACTOR).
    pub fn player_passes(&mut self, npcs: impl Iterator<Item = usize>) {
        self.player_passes.clear();
        for id in npcs {
            self.player_passes
                .extend(self.npc_hulls.get(&id).map(|hull| hull.collider));
            let bones: Vec<_> = self.follower_colliders(id).collect();
            self.player_passes.extend(bones);
        }
    }

    /// Queries see the hull at `origin` at once; what physics moves meets it on its way there
    /// in the next step.
    pub(super) fn move_npc_shadow(&mut self, id: usize, origin: Vec3, enabled: bool) {
        let Some(shadow) = self.npc_hulls.get(&id) else {
            return;
        };
        let at = pose(origin + (shadow.mins + shadow.maxs) * 0.5, Quat::IDENTITY);
        let (Some(collider), Some(body)) = (
            self.colliders.get_mut(shadow.collider),
            self.bodies.get_mut(shadow.body),
        ) else {
            return;
        };
        if *collider.position() == at && collider.is_enabled() == enabled {
            return;
        }
        let far = (body.translation() - at.translation).length() / SCALE;
        if far > shadow.teleport_distance() || !collider.is_enabled() {
            body.set_position(at, true);
        }
        body.set_next_kinematic_position(at);
        collider.set_position(at);
        collider.set_enabled(enabled);
        self.changed_entity_colliders.push(shadow.collider);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A free box of 40 units at (100, 200, 20) and an NPC west of it.
    fn walker() -> (Physics, RigidBodyHandle) {
        let mut world = crate::physics::tests::native_prop_world();
        world.model_instances[0].kind = "prop_physics".into();
        world.model_instances[0].entity = Some(0);
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "prop_physics".into())],
        });
        let mut physics = Physics::new(&world);
        let hull = crate::physics::npc_hull("npc_citizen").unwrap();
        physics.add_npc_shadow(1, "npc_citizen", Vec3::new(60., 200., 0.), hull);
        let body = physics.dynamic[&0];
        (physics, body)
    }

    #[test]
    fn a_walking_npc_pushes_at_its_own_speed() {
        let (mut physics, body) = walker();
        for tick in 1..=20 {
            let at = Vec3::new(60. + 1.2 * tick as f32, 200., 0.);
            physics.set_entity(1, at, Quat::IDENTITY, true);
            physics.tick(0.015);
        }
        let speed = physics.bodies[body].linvel().x / SCALE;
        assert!((70. ..110.).contains(&speed), "{speed}");
    }

    #[test]
    fn the_player_goes_through_an_npc_that_passes() {
        use modkit_core::movement::CollisionWorld;
        let (mut physics, _) = walker();
        physics.refresh_queries();
        let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
        let walk = |physics: &Physics| {
            let from = Vec3::new(0., 200., 1.);
            physics.trace_hull(from, from + Vec3::X * 40., mins, maxs)
        };
        assert!(walk(&physics).fraction < 1.);
        physics.player_passes([1].into_iter());
        assert_eq!(walk(&physics).fraction, 1.);
        physics.player_passes(std::iter::empty());
        assert!(walk(&physics).fraction < 1.);
    }

    #[test]
    fn a_teleported_npc_sweeps_nothing_along() {
        let (mut physics, body) = walker();
        physics.tick(0.015);
        physics.set_entity(1, Vec3::new(400., 200., 0.), Quat::IDENTITY, true);
        physics.tick(0.015);
        physics.tick(0.015);
        let speed = physics.bodies[body].linvel().x / SCALE;
        assert!(speed.abs() < 1., "{speed}");
    }
}
