//! Non-convex player hull overlap/cast helpers for `Physics::trace_hull`.

use super::{player_convex, vector, Physics, PLAYER_GROUPS, SCALE};
use glam::Vec3;
use modkit_core::Trace;
use rapier3d::parry::query::ShapeCastOptions;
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

        let mut overlapping = Vec::new();
        for (handle, _) in self
            .queries(filter)
            .intersect_shape(position, &overlap_shape)
        {
            overlapping.push(handle);
        }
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
        self.cast_non_convex_shape(position, delta, &shape, &overlap_shape, filter, result);
    }

    fn cast_non_convex_shape(
        &self,
        position: Pose,
        delta: Vec3,
        shape: &Cuboid,
        overlap_shape: &Cuboid,
        filter: QueryFilter<'_>,
        result: &mut Trace,
    ) {
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            target_distance: 0.03125 * SCALE,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let Some((_, mut hit)) =
            self.queries(filter)
                .cast_shape(&position, vector(delta), shape, options)
        else {
            return;
        };
        if hit.time_of_impact == 0. && !result.start_solid {
            let n = Vec3::new(hit.normal1.x, hit.normal1.y, hit.normal1.z);
            let delta_len = delta.length();
            // When the hull grazes within target_distance while moving parallel to
            // or gently into a TriMesh surface (for example, sliding along a ceiling),
            // retry once with zero target_distance from a tiny clear backoff so a
            // tangent sweep does not stick at fraction = 0.
            if delta_len > 0. && delta.dot(n) >= -0.01 * delta_len {
                let nudged = Pose::from_translation(position.translation + vector(n * 0.01));
                let origin = if self
                    .queries(filter)
                    .intersect_shape(nudged, overlap_shape)
                    .next()
                    .is_none()
                {
                    nudged
                } else {
                    position
                };
                let retry_options = ShapeCastOptions {
                    target_distance: 0.,
                    ..options
                };
                match self
                    .queries(filter)
                    .cast_shape(&origin, vector(delta), shape, retry_options)
                {
                    Some((_, retry_hit)) => hit = retry_hit,
                    None => return,
                }
            }
        }
        let n = hit.normal1;
        let fraction = hit.time_of_impact.clamp(0., 1.);
        if fraction < result.fraction {
            result.fraction = fraction;
            result.normal = Vec3::new(n.x, n.y, n.z);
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
