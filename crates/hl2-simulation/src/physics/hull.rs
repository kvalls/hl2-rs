//! What the player's hull meets: the map's brushes by their planes, everything else by its
//! collider, and the water he is in.

use super::{touch, vector, Physics, PLAYER_BRUSH_MASK, PLAYER_GROUPS};
use glam::Vec3;
use modkit_core::{movement::CollisionWorld, trace_brushes, Liquid, Trace};
use rapier3d::prelude::QueryFilter;

impl CollisionWorld for Physics {
    fn trace_hull(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        let half = (maxs - mins) * 0.5;
        let center = (maxs + mins) * 0.5;
        let mut result = self
            .player_world_brushes
            .trace(start, end, mins, maxs, PLAYER_BRUSH_MASK);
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
                && !self.is_trace_only(handle)
            {
                if let Some(brush) = cache.brush(handle, collider) {
                    let sweep = |(mins, maxs): (Vec3, Vec3)| {
                        trace_brushes(std::slice::from_ref(brush), start, end, mins, maxs, 1)
                    };
                    let mut hit = sweep((mins, maxs));
                    if hit.start_solid && self.is_loose(collider) {
                        hit = sweep(touch::core(mins, maxs));
                    }
                    result.start_solid |= hit.start_solid;
                    result.all_solid |= hit.all_solid;
                    if hit.fraction < result.fraction {
                        result.fraction = hit.fraction;
                        result.normal = hit.normal;
                    }
                }
            }
        }
        self.trace_entity_player_clips(cache, (start, end, mins, maxs), &mut result);
        self.trace_hull_non_convex(start, end, center, half, &mut result);
        result
    }

    fn liquid(&self, point: Vec3) -> Option<Liquid> {
        self.waters.at(point)
    }
}
