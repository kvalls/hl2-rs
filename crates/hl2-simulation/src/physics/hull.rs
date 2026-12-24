//! What the player's hull meets: the map's brushes by their planes, everything else by its
//! collider, and the water he is in.

use super::{player_convex, vector, Physics, PLAYER_BRUSH_MASK, PLAYER_GROUPS, SCALE};
use glam::Vec3;
use modkit_core::{movement::CollisionWorld, trace_brushes, Liquid, Trace};
use rapier3d::prelude::{Collider, ColliderHandle, Cuboid, Pose, QueryFilter};

impl CollisionWorld for Physics {
    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let half = (maxs - mins) * 0.5;
        let center = (maxs + mins) * 0.5;
        let delta = end - start;
        let stationary = delta.length_squared() < 0.000001;
        // World brushes use their real planes below. Retain Rapier colliders for
        // weapons/rigid bodies, but do not approximate these player normals with GJK.
        let player_contents_filter = |handle: ColliderHandle, collider: &Collider| {
            collider.is_enabled()
                && !self.world_brush_contents.contains_key(&handle)
                && !self.npc_hitboxes.contains(&handle)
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
        let position = Pose::from_translation(Vec3::new(
            (start.x + center.x) * SCALE,
            (start.y + center.y) * SCALE,
            (start.z + center.z) * SCALE,
        ));
        let mut result = trace_brushes(
            &self.player_world_brushes,
            start,
            end,
            mins,
            maxs,
            PLAYER_BRUSH_MASK,
        );
        self.trace_convex((start, end, mins, maxs), &mut result);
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
        let end_position = Pose::from_translation(Vec3::new(
            (end.x + center.x) * SCALE,
            (end.y + center.y) * SCALE,
            (end.z + center.z) * SCALE,
        ));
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
            return result;
        }
        if let Some((fraction, normal)) =
            self.sweep_round(&position, &shape, delta, &player_contents_filter)
        {
            if fraction < result.fraction {
                result.fraction = fraction;
                result.normal = normal;
            }
        }
        result
    }

    fn liquid(&self, point: Vec3) -> Option<Liquid> {
        self.liquids.at(point)
    }
}

impl Physics {
    /// Boxes and convex pieces by their planes, and the player clips of brush entities.
    fn trace_convex(&self, sweep: (Vec3, Vec3, Vec3, Vec3), result: &mut Trace) {
        let (start, end, mins, maxs) = sweep;
        // Continuous SAT for cuboids/convex polyhedra includes their face planes,
        // player box face axes, and every convex-edge/box-edge bevel axis. Cache
        // planes by current shape/pose and only query broadphase candidates.
        let margin = Vec3::splat(0.03125);
        let bounds = rapier3d::parry::bounding_volume::Aabb::new(
            vector(start.min(end) + mins - margin),
            vector(start.max(end) + maxs + margin),
        );
        let mut cache = self
            .player_convex_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (handle, collider) in self
            .queries(QueryFilter::default())
            .intersect_aabb_conservative(bounds)
        {
            if collider.is_enabled()
                && !collider.is_sensor()
                && PLAYER_GROUPS.test(collider.collision_groups())
                && !self.player_passes.contains(&handle)
                && !self.world_brush_contents.contains_key(&handle)
                && !self.npc_hitboxes.contains(&handle)
            {
                if let Some(brush) = cache.brush(handle, collider) {
                    let hit = trace_brushes(std::slice::from_ref(brush), start, end, mins, maxs, 1);
                    result.start_solid |= hit.start_solid;
                    result.all_solid |= hit.all_solid;
                    if hit.fraction < result.fraction {
                        result.fraction = hit.fraction;
                        result.normal = hit.normal;
                    }
                }
            }
        }
        self.trace_entity_player_clips(cache, sweep, result);
    }
}
