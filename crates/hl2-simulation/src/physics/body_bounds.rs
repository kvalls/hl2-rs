//! A body's collision bounds in its own frame.
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rapier3d::prelude::{ColliderSet, Pose, RigidBody};

/// The bounds of all the body's colliders in its own frame (meters); None without any.
pub fn local_bounds(body: &RigidBody, colliders: &ColliderSet) -> Option<Aabb> {
    let mut bounds: Option<Aabb> = None;
    for c in body.colliders().iter().filter_map(|c| colliders.get(*c)) {
        let local = c
            .position_wrt_parent()
            .copied()
            .unwrap_or_else(Pose::identity);
        let aabb = c.shape().compute_aabb(&local);
        bounds = Some(bounds.map_or(aabb, |b| b.merged(&aabb)));
    }
    bounds
}
