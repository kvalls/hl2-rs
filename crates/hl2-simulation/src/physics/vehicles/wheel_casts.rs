//! What the car controller asks of the physics world: the ground under a wheel.
use super::VEHICLE_CLIP_GROUP;
use crate::physics::{
    and_groups, vector, Physics, DEBRIS_GROUP, HULL_GROUP, NPC_GROUP, PROJECTILE_GROUP,
    RAGDOLL_GROUP, SCALE, SHADOW_GROUP, WEAPON_GROUP,
};
use glam::Vec3;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{
    Ball, Collider, ColliderHandle, Group, InteractionGroups, Pose, QueryFilter, RigidBodyHandle,
};

/// The world, movable props and func_vehicleclip carry a wheel; NPCs meet the body only.
const WHEEL_GROUPS: InteractionGroups = and_groups(
    Group::ALL,
    Group::ALL
        .difference(PROJECTILE_GROUP)
        .difference(SHADOW_GROUP)
        .difference(HULL_GROUP)
        .difference(NPC_GROUP)
        .difference(DEBRIS_GROUP)
        .difference(RAGDOLL_GROUP)
        .difference(WEAPON_GROUP),
);

/// Where a wheel meets the ground.
#[derive(Clone, Copy, Debug)]
pub struct WheelHit {
    /// The share of its way that the wheel gets.
    pub fraction: f32,
    /// Out of the ground.
    pub normal: Vec3,
    /// The ground's own friction (its surfaceprop's).
    pub friction: f32,
    pub entity: Option<usize>,
    /// The movable body under the wheel.
    pub ground: Option<RigidBodyHandle>,
}

impl Physics {
    /// How far a wheel (a ball of `radius`, as VPhysics makes them) gets from `from` along
    /// `delta` before it touches something other than its own car (units).
    pub(crate) fn wheel_cast(
        &self,
        car: RigidBodyHandle,
        from: Vec3,
        delta: Vec3,
        radius: f32,
    ) -> Option<WheelHit> {
        let open = |handle: ColliderHandle, collider: &Collider| {
            let clip = self.world_sides.clip_brushes.contains(&handle);
            let for_cars = collider.collision_groups().memberships == VEHICLE_CLIP_GROUP;
            collider.is_enabled() && (!clip || for_cars)
        };
        let filter = QueryFilter::default()
            .groups(WHEEL_GROUPS)
            .exclude_sensors()
            .exclude_rigid_body(car)
            .predicate(&open);
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            target_distance: 0.,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };
        let (at, ball) = (
            Pose::from_translation(vector(from)),
            Ball::new(radius * SCALE),
        );
        let (handle, hit) = self
            .queries(filter)
            .cast_shape(&at, vector(delta), &ball, options)?;
        let normal = Vec3::new(hit.normal1.x, hit.normal1.y, hit.normal1.z);
        let collider = &self.colliders[handle];
        let side = self.world_sides.side(handle, normal);
        Some(WheelHit {
            fraction: hit.time_of_impact.clamp(0., 1.),
            normal,
            friction: side.map_or(collider.friction(), |side| side.friction),
            entity: (collider.user_data as usize).checked_sub(1),
            ground: collider
                .parent()
                .filter(|body| self.bodies.get(*body).is_some_and(|b| b.is_dynamic())),
        })
    }
}
