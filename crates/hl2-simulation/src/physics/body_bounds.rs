//! A body's collision bounds in its own frame.
use super::{Physics, SCALE};
use glam::Vec3;
use rapier3d::parry::bounding_volume::{Aabb, BoundingVolume};
use rapier3d::parry::query::intersection_test;
use rapier3d::prelude::{ColliderSet, Cuboid, Pose, RigidBody};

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

impl Physics {
    /// Whether an entity's solid colliders overlap a box in the world (mins and maxs, units).
    pub(crate) fn entity_overlaps(&self, id: usize, (mins, maxs): (Vec3, Vec3)) -> bool {
        let half = (maxs - mins) * 0.5 * SCALE;
        let shape = Cuboid::new(half);
        let at = Pose::from_translation((mins + maxs) * 0.5 * SCALE);
        let bounds = shape.aabb(&at);
        let colliders = self.entity_colliders.get(&id).into_iter().flatten();
        colliders.filter_map(|c| self.colliders.get(*c)).any(|c| {
            c.is_enabled()
                && c.compute_aabb().intersects(&bounds)
                && intersection_test(c.position(), c.shape(), &at, &shape)
                    .is_ok_and(|hit| hit.intersecting)
        })
    }
}
