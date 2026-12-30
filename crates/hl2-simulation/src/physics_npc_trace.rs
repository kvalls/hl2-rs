//! NPC hull traces against world brushes, actor bounds and rigid colliders. Walking NPCs run
//! several per tick, so a trace skips whatever its swept box proves it cannot hit.
use super::{
    and_groups, player_convex, pose, trace_brushes, vector, ActorHull, Brush, Collider,
    ColliderHandle, Cuboid, Group, Hull, HullTrace, InteractionGroups, NpcCollisionWorld, Physics,
    Quat, Query, QueryFilter, ShapeCastOptions, Trace, Vec3, CONTENTS_MONSTER, DEBRIS_GROUP,
    HULL_GROUP, PROJECTILE_GROUP, QUERY_GROUPS, RAGDOLL_GROUP, SCALE, SHADOW_GROUP, WEAPON_GROUP,
};

/// What an NPC's body box stops. A bird's stops nothing: HL2COLLISION_GROUP_CROW passes the player,
/// NPCs and other birds, and bullets hit its hitboxes.
pub(super) fn hull_groups(class: &str) -> InteractionGroups {
    let stops = if crate::ai::bird::Kind::for_class(class).is_some() {
        Group::NONE
    } else {
        Group::ALL
            .difference(PROJECTILE_GROUP)
            .difference(SHADOW_GROUP)
    };
    and_groups(HULL_GROUP, stops)
}

/// Beyond the 1/32 unit trace distance and the Parry fallback's 0.001 minimum half extent.
const SWEEP_MARGIN: f32 = 0.04;

/// How deep a loose body may press into a hull that only touches it. The solver leaves resting
/// contacts overlapping by up to 0.04 units and removes more over some steps, where retail's keep a
/// gap: taken as solid, a suitcase leaning on somebody would hold them for good.
const TOUCH: f32 = 0.25;

#[derive(Clone, Copy)]
struct Sweep {
    start: Vec3,
    end: Vec3,
    hull: Hull,
    min: Vec3,
    max: Vec3,
}
impl Sweep {
    fn new(start: Vec3, end: Vec3, hull: Hull) -> Self {
        let margin = Vec3::splat(SWEEP_MARGIN);
        Self {
            start,
            end,
            hull,
            min: start.min(end) + hull.mins - margin,
            max: start.max(end) + hull.maxs + margin,
        }
    }
    /// The same way for a hull smaller by a touch on every side, as far as it is that thick.
    fn touching(self) -> Self {
        let inset = ((self.hull.maxs - self.hull.mins) * 0.5).min(Vec3::splat(TOUCH));
        let hull = Hull {
            mins: self.hull.mins + inset,
            maxs: self.hull.maxs - inset,
        };
        Self { hull, ..self }
    }
    fn misses_box(&self, min: Vec3, max: Vec3) -> bool {
        self.max.cmplt(min).any() || self.min.cmpgt(max).any()
    }
    fn against(&self, brush: &Brush, contents_mask: u32) -> Trace {
        trace_brushes(
            std::slice::from_ref(brush),
            self.start,
            self.end,
            self.hull.mins,
            self.hull.maxs,
            contents_mask,
        )
    }
}

/// What a part of a trace met.
#[derive(Clone, Copy)]
enum Met {
    Actor(Option<usize>),
    Collider(ColliderHandle, Option<usize>),
}
impl Met {
    fn note(self, result: &mut HullTrace) {
        (result.entity, result.transient, result.collider) = match self {
            Self::Actor(entity) => (entity, true, None),
            Self::Collider(handle, entity) => (entity, false, Some(handle)),
        };
    }
}

fn merge(result: &mut HullTrace, hit: Trace, met: Met) {
    if hit.fraction < result.trace.fraction || (hit.start_solid && !result.trace.start_solid) {
        met.note(result);
        result.trace.normal = hit.normal;
    }
    result.trace.fraction = result.trace.fraction.min(hit.fraction);
    result.trace.start_solid |= hit.start_solid;
    result.trace.all_solid |= hit.all_solid;
}

pub(super) fn entity_of(collider: &Collider) -> Option<usize> {
    usize::try_from(collider.user_data)
        .ok()
        .and_then(|id| id.checked_sub(1))
}

fn merge_actors(result: &mut HullTrace, sweep: &Sweep, query: Query<'_>) {
    if query.contents_mask & CONTENTS_MONSTER == 0 {
        return;
    }
    for ActorHull {
        entity,
        feet,
        hull: actor_hull,
    } in query.transients
    {
        let id = entity.unwrap_or(crate::npc_probe::PLAYER);
        if query.excluded_entities.contains(&id) {
            continue;
        }
        let min = *feet + actor_hull.mins;
        let max = *feet + actor_hull.maxs;
        if sweep.misses_box(min, max) {
            continue;
        }
        let hit = modkit_core::trace_box(
            sweep.start,
            sweep.end,
            sweep.hull.mins,
            sweep.hull.maxs,
            (min, max),
        );
        merge(result, hit, Met::Actor(*entity));
    }
}

impl Physics {
    fn accepts_for_npc(
        &self,
        handle: ColliderHandle,
        collider: &Collider,
        query: Query<'_>,
    ) -> bool {
        let entity = entity_of(collider);
        let group = collider.collision_groups().memberships;
        collider.is_enabled()
            && !collider.is_sensor()
            && !self.hidden_from_pushed(handle)
            // Client ragdolls never block server traces (the convex path below does
            // not apply QUERY_GROUPS).
            && !matches!(
                group,
                PROJECTILE_GROUP | SHADOW_GROUP | HULL_GROUP | WEAPON_GROUP | RAGDOLL_GROUP
            )
            && (query.debris || group != DEBRIS_GROUP)
            && entity.is_none_or(|id| !query.excluded_entities.contains(&id))
            // Explicit actor bounds supersede an NPC's render-mesh collider.
            && !entity.is_some_and(|id| {
                self.npc_collider_contents.get(&handle) == Some(&CONTENTS_MONSTER)
                    && query.transients.iter().any(|a| a.entity == Some(id))
            })
            && self
                .npc_collider_contents
                .get(&handle)
                .copied()
                .unwrap_or(1)
                & query.contents_mask
                != 0
    }

    /// Whether a contact can push the collider's body away.
    fn is_loose(&self, collider: &Collider) -> bool {
        collider
            .parent()
            .is_some_and(|body| self.bodies[body].is_dynamic())
    }

    /// Convex colliders by their planes. Returns whether a collider only Parry can trace is
    /// near: the shape queries that follow are needed only then.
    fn merge_convex_colliders(
        &self,
        result: &mut HullTrace,
        sweep: &Sweep,
        query: Query<'_>,
    ) -> bool {
        let bounds =
            rapier3d::parry::bounding_volume::Aabb::new(vector(sweep.min), vector(sweep.max));
        let mut cache = self
            .player_convex_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut fallback_near = false;
        for (handle, collider) in self
            .queries(QueryFilter::default())
            .intersect_aabb_conservative(bounds)
        {
            if self.accepts_for_npc(handle, collider, query)
                && !self.world_brush_contents.contains_key(&handle)
            {
                fallback_near |= !player_convex::supported(collider);
                if let Some(brush) = cache.brush(handle, collider) {
                    let met = Met::Collider(handle, entity_of(collider));
                    let mut hit = sweep.against(brush, 1);
                    if hit.start_solid && self.is_loose(collider) {
                        hit = sweep.touching().against(brush, 1);
                    }
                    merge(result, hit, met);
                }
            }
        }
        fallback_near
    }

    /// Non-convex colliders through Parry.
    fn merge_fallback_colliders(&self, result: &mut HullTrace, sweep: &Sweep, query: Query<'_>) {
        let fallback = |handle: ColliderHandle, collider: &Collider| {
            self.accepts_for_npc(handle, collider, query)
                && !self.world_brush_contents.contains_key(&handle)
                && !player_convex::supported(collider)
        };
        let filter = QueryFilter::default()
            .groups(QUERY_GROUPS)
            .exclude_sensors()
            .predicate(&fallback);
        let Sweep {
            start, end, hull, ..
        } = *sweep;
        let center = (hull.maxs + hull.mins) * 0.5;
        let half = (hull.maxs - hull.mins) * 0.5;
        let position = pose(start + center, Quat::IDENTITY);
        let end_position = pose(end + center, Quat::IDENTITY);
        let stationary = (end - start).length_squared() < 0.000001;
        // Stand probes have zero-height contact hulls. Only the Parry fallback
        // needs a tiny thickness; brush/convex planes keep the exact bounds.
        let shape = Cuboid::new(vector(half.max(Vec3::splat(0.001))));
        let overlap_shape = Cuboid::new(vector(
            (half - Vec3::splat(0.015625)).max(Vec3::splat(0.001)),
        ));
        let core = sweep.touching().hull;
        let core = Cuboid::new(vector(
            ((core.maxs - core.mins) * 0.5).max(Vec3::splat(0.001)),
        ));
        for (handle, _) in self
            .queries(filter)
            .intersect_shape(position, &overlap_shape)
        {
            let collider = &self.colliders[handle];
            let overlaps = |shape: &Cuboid, at| {
                rapier3d::parry::query::intersection_test(
                    collider.position(),
                    collider.shape(),
                    at,
                    shape,
                )
                .is_ok_and(|hit| hit.intersecting)
            };
            if self.is_loose(collider) && !overlaps(&core, &position) {
                continue;
            }
            let all_solid = stationary
                || (collider.shape().is_convex() && overlaps(&overlap_shape, &end_position));
            let hit = Trace {
                fraction: if all_solid { 0. } else { 1. },
                normal: Vec3::ZERO,
                start_solid: true,
                all_solid,
            };
            merge(result, hit, Met::Collider(handle, entity_of(collider)));
        }
        if stationary || result.trace.all_solid {
            return;
        }
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            target_distance: 0.03125 * SCALE,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        if let Some((handle, hit)) =
            self.queries(filter)
                .cast_shape(&position, vector(end - start), &shape, options)
        {
            let fraction = hit.time_of_impact.clamp(0., 1.);
            if fraction < result.trace.fraction {
                result.trace.fraction = fraction;
                result.trace.normal = Vec3::new(hit.normal1.x, hit.normal1.y, hit.normal1.z);
                Met::Collider(handle, entity_of(&self.colliders[handle])).note(result);
            }
        }
    }
}

impl NpcCollisionWorld for Physics {
    fn npc_trace_hull(&self, start: Vec3, end: Vec3, hull: Hull, query: Query<'_>) -> HullTrace {
        if !start.is_finite()
            || !end.is_finite()
            || !hull.valid()
            || !(start + hull.mins).is_finite()
            || !(end + hull.maxs).is_finite()
            || query
                .transients
                .iter()
                .any(|actor| !actor.feet.is_finite() || !actor.hull.valid())
        {
            return HullTrace::invalid();
        }
        let sweep = Sweep::new(start, end, hull);
        let mut result = HullTrace {
            trace: self.player_world_brushes.trace(
                start,
                end,
                hull.mins,
                hull.maxs,
                query.contents_mask,
            ),
            ..HullTrace::clear()
        };
        merge_actors(&mut result, &sweep, query);
        if self.merge_convex_colliders(&mut result, &sweep, query) {
            self.merge_fallback_colliders(&mut result, &sweep, query);
        }
        if result.trace.all_solid {
            result.trace.fraction = 0.;
        }
        result
    }
    fn npc_stopped(&self, npc: usize, stop: &crate::npc_probe::Stop) {
        self.note_npc_stop(npc, stop);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{native_prop_world, npc_config, npc_floor_world};
    use super::*;

    #[test]
    fn ground_move_from_a_valid_start_matches_the_full_check() {
        use crate::npc_probe::{ground_move, ground_move_from_valid};
        let physics = Physics::new(&npc_floor_world());
        let config = npc_config();
        let end = Vec3::X * 40.;
        let full = ground_move(&physics, Vec3::ZERO, end, config, Query::default());
        let valid = ground_move_from_valid(&physics, Vec3::ZERO, end, config, Query::default());
        assert!(full.completed && valid.completed);
        assert_eq!(full.end, valid.end);
    }
    #[test]
    fn distant_actors_do_not_affect_a_hull_trace_and_near_ones_block_it() {
        let physics = Physics::new(&npc_floor_world());
        let hull = npc_config().hull;
        let actor = |x: f32| ActorHull {
            entity: Some(7),
            feet: Vec3::new(x, 0., 1.),
            hull,
        };
        let (start, end) = (Vec3::new(0., 0., 1.), Vec3::new(40., 0., 1.));
        let trace_with = |actors: &[ActorHull]| {
            physics.npc_trace_hull(
                start,
                end,
                hull,
                Query {
                    transients: actors,
                    ..Default::default()
                },
            )
        };
        assert!(trace_with(&[actor(500.)]).clear_path());
        let blocked = trace_with(&[actor(30.)]);
        assert!(blocked.trace.fraction < 1. && blocked.transient);
        assert_eq!(blocked.entity, Some(7));
    }
    #[test]
    fn an_npcs_moves_pass_debris_props_which_only_a_groupless_trace_meets() {
        let hull = npc_config().hull;
        for (spawnflags, debris, met) in
            [("0", false, true), ("4", false, false), ("4", true, true)]
        {
            let mut world = native_prop_world();
            world.model_instances[0].kind = "prop_physics".into();
            world.model_instances[0].entity = Some(0);
            let keys = [("classname", "prop_physics"), ("spawnflags", spawnflags)];
            world.entities.push(modkit_core::Entity {
                properties: keys.map(|(k, v)| (k.into(), v.into())).to_vec(),
            });
            let query = Query {
                debris,
                ..Default::default()
            };
            let (start, end) = (Vec3::new(0., 200., 20.), Vec3::new(200., 200., 20.));
            let hit = Physics::new(&world).npc_trace_hull(start, end, hull, query);
            let told = hit.entity == Some(0) && hit.trace.fraction < 1.;
            assert_eq!(
                told, met,
                "spawnflags {spawnflags}, debris {debris}: {hit:?}"
            );
        }
    }
}
