//! What a fast mover does to the physics props it hits. The original gives a pusher a physics
//! shadow with the pusher's own velocity, so a prop it hits leaves at that speed. Colliders of
//! movers here are placed anew each tick and have no velocity: a contact only presses a prop out
//! the shortest way. That passes for doors and lifts, but the debris of `ep1_citadel_00` falls
//! 43 units a tick, and the wreck below it was squeezed out sideways onto Alyx's ledge.
use super::super::{Physics, HULL_GROUP, RAGDOLL_GROUP, SCALE, SHADOW_GROUP};
use super::pushers::moved_pose;
use crate::trains::Push;
use glam::Vec3;
use rapier3d::parry::query::{cast_shapes, ShapeCastOptions};
use rapier3d::prelude::{Collider, ColliderHandle, QueryFilter, RigidBodyHandle};

/// Movers that go less far in a tick only press on props (units; 533 units a second).
const FAST_STEP: f32 = 8.;

/// A prop in the way: how much of the step comes before the hit, and the way it is hit.
type Hit = (f32, Vec3);

impl Physics {
    /// Gives the props that a fast mover hits in this step its speed along the hit, and takes
    /// them along for the rest of the step.
    pub fn strike_props(&mut self, parts: &[usize], push: &Push, dt: f32) {
        let step = push.to.0 - push.from.0;
        if step.length() < FAST_STEP {
            return;
        }
        let handles: Vec<ColliderHandle> = (parts.iter())
            .filter_map(|part| self.entity_colliders.get(part))
            .flatten()
            .copied()
            .collect();
        for (body, (share, normal)) in self.struck(&handles, push, step) {
            let along = step.dot(normal);
            let rest = normal * along * (1. - share);
            if along <= 0. || !self.has_room(body, rest, &handles) {
                continue;
            }
            let Some(body) = self.bodies.get_mut(body) else {
                continue;
            };
            let mut at = *body.position();
            at.translation += rest * SCALE;
            body.set_position(at, true);
            let gain = along / dt * SCALE - body.linvel().dot(normal);
            if gain > 0. {
                body.set_linvel(body.linvel() + normal * gain, true);
            }
        }
    }

    /// The movable props in the way of a mover's step, each with its first hit.
    fn struck(
        &self,
        handles: &[ColliderHandle],
        push: &Push,
        step: Vec3,
    ) -> Vec<(RigidBodyHandle, Hit)> {
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            target_distance: 0.,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };
        let mut struck: Vec<(RigidBodyHandle, Hit)> = Vec::new();
        for part in handles.iter().filter_map(|h| self.colliders.get(*h)) {
            if !part.is_enabled() || part.is_sensor() {
                continue;
            }
            let (from, to) = (part.position(), moved_pose(Some(push), part.position()));
            let mut bounds = part.shape().compute_aabb(from);
            let end = part.shape().compute_aabb(&to);
            bounds.mins = bounds.mins.min(end.mins);
            bounds.maxs = bounds.maxs.max(end.maxs);
            for (_, prop) in self
                .queries(QueryFilter::only_dynamic())
                .intersect_aabb_conservative(bounds)
            {
                let Some(body) = prop.parent().filter(|_| self.takes_strikes(part, prop)) else {
                    continue;
                };
                let (moving, still) = (step * SCALE, Vec3::ZERO);
                let (at, shape) = (prop.position(), prop.shape());
                let hit = cast_shapes(from, moving, part.shape(), at, still, shape, options);
                let Some(hit) = hit.ok().flatten() else {
                    continue;
                };
                let hit = (
                    hit.time_of_impact.clamp(0., 1.),
                    from.rotation * hit.normal1,
                );
                match struck.iter_mut().find(|(other, _)| *other == body) {
                    Some((_, first)) if first.0 <= hit.0 => {}
                    Some((_, first)) => *first = hit,
                    None => struck.push((body, hit)),
                }
            }
        }
        struck
    }

    /// Whether a mover's part and a movable body collide: not the characters' stand-ins, not
    /// what the player only sees, not a pair set to pass.
    fn takes_strikes(&self, part: &Collider, prop: &Collider) -> bool {
        let groups = prop.collision_groups();
        let id = |c: &Collider| usize::try_from(c.user_data).ok()?.checked_sub(1);
        let passes = matches!((id(part), id(prop)), (Some(a), Some(b)) if self.pair_passes(a, b));
        prop.is_enabled()
            && !prop.is_sensor()
            && !matches!(
                groups.memberships,
                SHADOW_GROUP | HULL_GROUP | RAGDOLL_GROUP
            )
            && groups.test(part.collision_groups())
            && !passes
    }

    /// Whether nothing that stands still keeps a body from going `way`.
    fn has_room(&self, body: RigidBodyHandle, way: Vec3, mover: &[ColliderHandle]) -> bool {
        let Some(body) = self.bodies.get(body) else {
            return false;
        };
        let options = ShapeCastOptions {
            max_time_of_impact: 1.,
            stop_at_penetration: false,
            ..Default::default()
        };
        let others = |handle, _: &Collider| !mover.contains(&handle);
        body.colliders().iter().all(|handle| {
            let Some(prop) = self.colliders.get(*handle) else {
                return true;
            };
            let groups = prop.collision_groups();
            let filter = QueryFilter::exclude_dynamic()
                .exclude_sensors()
                .groups(groups)
                .predicate(&others);
            self.queries(filter)
                .cast_shape(prop.position(), way * SCALE, prop.shape(), options)
                .is_none()
        })
    }
}
