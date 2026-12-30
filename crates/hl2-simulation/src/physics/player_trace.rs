//! Non-convex player hull overlap/cast helpers for `Physics::trace_hull`.

use super::{player_convex, touch, vector, Physics, PLAYER_GROUPS};
use glam::Vec3;
use modkit_core::Trace;
use rapier3d::prelude::{Collider, ColliderHandle, Cuboid, Pose, QueryFilter};

impl Physics {
    /// Checks Parry overlap and sweeps `shape` against non-convex colliders that
    /// are not already covered by `player_world_brushes` or `player_convex`.
    pub(super) fn trace_hull_non_convex(
        &self,
        start: Vec3,
        end: Vec3,
        center: Vec3,
        half: Vec3,
        result: &mut Trace,
    ) {
        let delta = end - start;
        let stationary = delta.length_squared() < 0.000001;
        let player_contents_filter = |handle: ColliderHandle, collider: &Collider| {
            collider.is_enabled()
                && !self.world_brush_contents.contains_key(&handle)
                && !self.is_trace_only(handle)
                && !player_convex::supported(collider)
        };
        let filter = QueryFilter::default()
            .groups(PLAYER_GROUPS)
            .exclude_sensors()
            .predicate(&player_contents_filter);
        // A standing hull merely touching the floor must not prevent uncrouching.
        // Shrink a stationary overlap probe by half the Source collision epsilon.
        let shape = Cuboid::new(vector(half));
        let overlap_shape = Cuboid::new(vector(
            (half - Vec3::splat(0.015625)).max(Vec3::splat(0.001)),
        ));
        let position = Pose::from_translation(vector(start + center));
        let end_position = Pose::from_translation(vector(end + center));

        let (inner, outer) = touch::core(-half, half);
        let core = Cuboid::new(vector(((outer - inner) * 0.5).max(Vec3::splat(0.001))));
        let holds = |handle: ColliderHandle| {
            let collider = &self.colliders[handle];
            !self.is_loose(collider) || {
                let (at, shape) = (collider.position(), collider.shape());
                rapier3d::parry::query::intersection_test(at, shape, &position, &core)
                    .is_ok_and(|hit| hit.intersecting)
            }
        };
        let overlapping: Vec<ColliderHandle> = self
            .queries(filter)
            .intersect_shape(position, &overlap_shape)
            .map(|(handle, _)| handle)
            .filter(|&handle| holds(handle))
            .collect();
        result.start_solid |= !overlapping.is_empty();
        // The overlap region of a convex collider and a translating hull is
        // convex: overlapping both endpoints proves this entire segment is solid.
        // The same inference is invalid for concave meshes, whose sweep remains
        // handled by Parry rather than inventing an all-solid result.
        result.all_solid |= overlapping.iter().any(|handle| {
            let collider = &self.colliders[*handle];
            stationary
                || (collider.shape().is_convex()
                    && rapier3d::parry::query::intersection_test(
                        collider.position(),
                        collider.shape(),
                        &end_position,
                        &overlap_shape,
                    )
                    .is_ok_and(|hit| hit.intersecting))
        });
        if result.all_solid {
            result.fraction = 0.;
        }
        if stationary || result.all_solid {
            return;
        }
        if let Some((fraction, normal)) =
            self.sweep_round(&position, &shape, delta, &player_contents_filter)
        {
            if fraction < result.fraction {
                result.fraction = fraction;
                result.normal = normal;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::movement::CollisionWorld;
    use rapier3d::prelude::{ColliderBuilder, TriMeshFlags};

    fn trimesh_slab(vertices: Vec<Vec3>, indices: Vec<[u32; 3]>) -> Physics {
        let mut physics = Physics::default();
        let shape = SharedShape::trimesh_with_flags(
            vertices.into_iter().map(vector).collect(),
            indices,
            TriMeshFlags::MERGE_DUPLICATE_VERTICES | TriMeshFlags::FIX_INTERNAL_EDGES,
        )
        .unwrap();
        physics
            .colliders
            .insert(ColliderBuilder::new(shape).collision_groups(PLAYER_GROUPS));
        physics.refresh_queries();
        physics
    }

    use rapier3d::prelude::SharedShape;

    #[test]
    fn tangent_sweep_within_target_distance_of_sloped_trimesh_does_not_stall() {
        // Sloped overhead ceiling just above standing head (z = 72.01 at x = 0, sloping slightly down -Y).
        let physics = trimesh_slab(
            vec![
                Vec3::new(-128., -128., 66.),
                Vec3::new(128., -128., 66.),
                Vec3::new(128., 128., 78.),
                Vec3::new(-128., 128., 78.),
            ],
            vec![[0, 2, 1], [0, 3, 2]],
        );
        let mins = Vec3::new(-16., -16., 0.);
        let maxs = Vec3::new(16., 16., 72.);
        // At y = 16, ceiling top is 72 + (16/128)*6 = 72.75; find exact contact height first.
        let probe = physics.trace_hull(Vec3::ZERO, Vec3::Z * 10., mins, maxs);
        let top = Vec3::Z * (10. * probe.fraction);
        // Back off by half of target_distance (within 0.03125 u) and sweep parallel along +X.
        let almost_touching = top + probe.normal * 0.015;
        let parallel =
            physics.trace_hull(almost_touching, almost_touching + Vec3::X * 2., mins, maxs);
        assert!(
            parallel.fraction > 0.9,
            "tangent sweep along grazed trimesh stalled: {parallel:?}"
        );
        // Sweeping directly into the ceiling still stops cleanly.
        let into = physics.trace_hull(almost_touching, almost_touching + Vec3::Z * 2., mins, maxs);
        assert!(into.fraction < 0.05 && into.normal.z < -0.9, "{into:?}");
    }
}
