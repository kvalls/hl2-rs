//! What a pusher's next pose does to the bodies in its way (SDK physics_main.cpp
//! CPhysicsPushedEntities). CPushBlockerEnum::IntersectsPushers: a zero-length sweep of the
//! entity's collideable against the pushers alone, with the pushed entity's solid mask. A player
//! the moved pusher overlaps is pushed with it even off the ground: d1_trainstation_01's car
//! carries a jumping player instead of passing through him.
use super::super::{pose, Physics, PLAYER_BRUSH_MASK, SCALE};
use crate::entities::pushers::Shove;
use crate::npc_probe::{ActorHull, NpcCollisionWorld, Query, NPC_SOLID_MASK};
use crate::trains::Push;
use glam::{Quat, Vec3};
use modkit_core::{movement::CollisionWorld, trace_brushes, Brush, Trace};
use rapier3d::prelude::{ActiveHooks, ColliderHandle, Pose, QueryFilter};
use std::collections::HashSet;

/// How far a body may be from clear of a pusher and still be pushed out of it.
const REACH: f32 = 8.;
/// A prop this deep in a pusher's next pose is in its way; less is a touch.
const JAM_DEPTH: f32 = 0.25;
/// CTraceFilterDoor: lighter props do not keep a door from closing.
const LIGHT_PROP: f32 = 32.;

/// What the traces of a pushed body pass through.
#[derive(Default)]
pub(in super::super) struct Hidden {
    /// The pusher itself.
    parts: Vec<ColliderHandle>,
    /// The way the body goes: props that can give way to it (IsPushedPositionValid's filter).
    toward: Vec3,
    /// Of doors the player walks through (COLLISION_GROUP_PASSABLE_DOOR).
    pub passed: HashSet<ColliderHandle>,
}

/// The colliders of a pusher, and where they are looked at.
struct Pusher<'a> {
    parts: &'a [usize],
    /// The move they are taken along; `None` leaves them where they are.
    moved: Option<&'a Push>,
}

impl Physics {
    /// Whether the player hull `mins`..`maxs` about `origin` starts inside a collider of
    /// `entity` at its current pose: its solid brushes and its player clips (the train car's
    /// seat blocks), not its NPC-only clips.
    pub fn hull_overlaps_entity(
        &self,
        origin: Vec3,
        mins: Vec3,
        maxs: Vec3,
        entity: usize,
    ) -> bool {
        let body = ActorHull {
            entity: None,
            feet: origin,
            hull: crate::npc_probe::Hull { mins, maxs },
        };
        let pusher = Pusher {
            parts: &[entity],
            moved: None,
        };
        self.pusher_meets(&pusher, &body)
    }

    /// Calls `found` with the planes of each part of `pusher` that is solid to `body` and near
    /// it, until one returns true.
    fn any_part(
        &self,
        pusher: &Pusher<'_>,
        body: &ActorHull,
        found: &mut dyn FnMut(&Brush) -> bool,
    ) -> bool {
        let (low, high) = (
            body.feet + body.hull.mins - Vec3::ONE,
            body.feet + body.hull.maxs + Vec3::ONE,
        );
        let mut cache = self
            .player_convex_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let handles = pusher.parts.iter().filter_map(|part| {
            let handles = self.entity_colliders.get(part)?;
            Some(handles)
        });
        for &handle in handles.flatten() {
            let Some(collider) = self.colliders.get(handle) else {
                continue;
            };
            let solid = match body.entity {
                None if self.hidden.passed.contains(&handle) => false,
                None => (self.world_brush_contents.get(&handle))
                    .is_none_or(|contents| contents & PLAYER_BRUSH_MASK != 0),
                Some(_) => (self.npc_collider_contents.get(&handle))
                    .is_none_or(|contents| contents & NPC_SOLID_MASK != 0),
            };
            if !solid || !collider.is_enabled() || collider.is_sensor() {
                continue;
            }
            let at = moved_pose(pusher.moved, collider.position());
            let aabb = collider.shape().compute_aabb(&at);
            let (lo, hi) = (aabb.mins / SCALE, aabb.maxs / SCALE);
            if lo.x > high.x || lo.y > high.y || lo.z > high.z {
                continue;
            }
            if hi.x < low.x || hi.y < low.y || hi.z < low.z {
                continue;
            }
            let brush = if pusher.moved.is_some() {
                let mut there = collider.clone();
                there.set_position(at);
                cache.brush(handle, &there)
            } else {
                cache.brush(handle, collider)
            };
            if brush.is_some_and(&mut *found) {
                return true;
            }
        }
        false
    }

    fn pusher_meets(&self, pusher: &Pusher<'_>, body: &ActorHull) -> bool {
        self.any_part(pusher, body, &mut |brush| {
            sweep(brush, body.feet, body.feet, body).start_solid
        })
    }

    /// Whether `body` is inside the pusher once that has moved.
    pub fn meets_after(&self, parts: &[usize], push: &Push, body: &ActorHull) -> bool {
        let moved = Some(push);
        self.pusher_meets(&Pusher { parts, moved }, body)
    }

    /// How far along `toward` the body has to go to be clear of the pusher; `None` beyond
    /// `reach`.
    fn way_out(
        &self,
        pusher: &Pusher<'_>,
        body: &ActorHull,
        toward: Vec3,
        reach: f32,
    ) -> Option<f32> {
        let far = body.feet + toward * reach;
        let mut out = 0.;
        // One part may push the body into the next.
        for _ in 0..4 {
            let here = ActorHull {
                feet: body.feet + toward * out,
                ..*body
            };
            let mut need = out;
            let walled = self.any_part(pusher, &here, &mut |brush| {
                if !sweep(brush, here.feet, here.feet, body).start_solid {
                    return false;
                }
                let back = sweep(brush, far, here.feet, body);
                need = need.max(reach - back.fraction * (reach - out));
                back.start_solid
            });
            if walled {
                return None;
            }
            if need == out {
                return Some(out);
            }
            out = need;
        }
        None
    }

    /// Whether the traces of the body being pushed pass `handle`.
    pub(in super::super) fn hidden_from_pushed(&self, handle: ColliderHandle) -> bool {
        if self.hidden.parts.is_empty() {
            return false;
        }
        if self.hidden.parts.contains(&handle) {
            return true;
        }
        let body = self.colliders.get(handle).and_then(|c| c.parent());
        let loose = body.filter(|b| {
            let body = self.bodies.get(*b);
            body.is_some_and(|b| {
                b.is_dynamic() && b.is_enabled() && b.mass() <= super::super::PLAYER_PUSH_MASS_LIMIT
            })
        });
        loose.is_some_and(|b| !self.blocked_along(b, self.hidden.toward))
    }

    /// The room a pusher takes on its way, all its parts together.
    pub fn pusher_bounds(&self, parts: &[usize], push: &Push) -> Option<(Vec3, Vec3)> {
        let handles = parts
            .iter()
            .filter_map(|part| self.entity_colliders.get(part));
        (handles.flatten())
            .filter_map(|handle| self.colliders.get(*handle))
            .filter(|c| c.is_enabled() && !c.is_sensor())
            .flat_map(|c| [*c.position(), moved_pose(Some(push), c.position())].map(|at| (c, at)))
            .map(|(c, at)| {
                let aabb = c.shape().compute_aabb(&at);
                (aabb.mins / SCALE, aabb.maxs / SCALE)
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// SpeculativelyCheckLinearPush and SpeculativelyCheckRotPush: moves `body` out of the way
    /// of the pusher, or along when it stands on it. `others` are the characters around it.
    pub fn shove(
        &mut self,
        parts: &[usize],
        push: &Push,
        body: &ActorHull,
        others: &[ActorHull],
    ) -> Shove {
        let (before, after) = (
            Pusher { parts, moved: None },
            Pusher {
                parts,
                moved: Some(push),
            },
        );
        let lowered = ActorHull {
            feet: body.feet - Vec3::Z,
            ..*body
        };
        let rides = self.pusher_meets(&before, &lowered) && !self.pusher_meets(&before, body);
        if !rides && !self.pusher_meets(&after, body) {
            return Shove::Untouched;
        }
        let point = if rides {
            body.feet
        } else {
            leading_corner(push, body)
        };
        let (carried, yaw) = push.carry(point);
        // A turn leaves traces of the axes it does not touch: the floor would stop a body
        // pushed a hair downward.
        let way = carried - point;
        let real = way.abs().cmpgt(Vec3::splat(way.length() * 0.001));
        let way = Vec3::select(real, way, Vec3::ZERO);
        let Some(toward) = way.try_normalize() else {
            return Shove::Untouched;
        };
        self.hidden.toward = toward;
        self.hidden.parts = (parts.iter())
            .filter_map(|part| self.entity_colliders.get(part))
            .flatten()
            .copied()
            .collect();
        let feet = self.pushed_feet(&after, body, others, (rides, way, toward));
        self.hidden.parts.clear();
        feet.map_or(Shove::Blocked, |feet| Shove::Moved(feet, yaw))
    }

    /// Where the pushed body can stand clear of the pusher, `None` when it has no room.
    fn pushed_feet(
        &self,
        pusher: &Pusher<'_>,
        body: &ActorHull,
        others: &[ActorHull],
        (rides, way, toward): (bool, Vec3, Vec3),
    ) -> Option<Vec3> {
        // One that was already inside something is held back by the world alone, and by that
        // only from outside it.
        let stuck = self
            .body_trace(body, body.feet, body.feet, others)
            .start_solid;
        let trace = |start: Vec3, end: Vec3| {
            if !stuck {
                return self.body_trace(body, start, end, others);
            }
            let mask = body.entity.map_or(PLAYER_BRUSH_MASK, |_| NPC_SOLID_MASK);
            let (mins, maxs) = (body.hull.mins, body.hull.maxs);
            let world = &self.player_world_brushes;
            let hit = world.trace(start, end, mins, maxs, mask);
            if hit.start_solid {
                Trace {
                    fraction: 1.,
                    start_solid: false,
                    ..hit
                }
            } else {
                hit
            }
        };
        let mut at = *body;
        if rides {
            at.feet += way * trace(at.feet, at.feet + way).fraction;
        }
        if self.pusher_meets(pusher, &at) {
            let out = self.way_out(pusher, &at, toward, way.length() + REACH)?;
            let to = at.feet + toward * out;
            let trace = trace(at.feet, to);
            if trace.start_solid || trace.fraction < 1. {
                return None;
            }
            at.feet = to;
        }
        Some(at.feet)
    }

    fn body_trace(&self, body: &ActorHull, start: Vec3, end: Vec3, others: &[ActorHull]) -> Trace {
        let Some(npc) = body.entity else {
            return self.trace_hull(start, end, body.hull.mins, body.hull.maxs);
        };
        let query = Query {
            contents_mask: NPC_SOLID_MASK,
            excluded_entities: &[npc],
            transients: others,
            ..Default::default()
        };
        self.npc_trace_hull(start, end, body.hull, query).trace
    }

    /// The first physics prop that keeps a pusher from its next pose: one deep in it with
    /// nowhere to go (VPhysicsUpdatePusher's shadow that could not get there). The others are
    /// woken, so that the pusher moves them.
    pub fn jammed_prop(&mut self, parts: &[usize], push: &Push) -> Option<usize> {
        let mut met = Vec::new();
        let handles = (parts.iter())
            .filter_map(|id| Some((*id, self.entity_colliders.get(id)?)))
            .flat_map(|(id, handles)| handles.iter().map(move |h| (id, h)));
        for (id, part) in handles.filter_map(|(id, h)| Some((id, self.colliders.get(*h)?))) {
            let passes = |prop| parts.contains(&prop) || self.pair_passes(id, prop);
            if !part.is_enabled() || part.is_sensor() {
                continue;
            }
            let at = moved_pose(Some(push), part.position());
            let bounds = part.shape().compute_aabb(&at);
            for (handle, prop) in self
                .queries(QueryFilter::only_dynamic())
                .intersect_aabb_conservative(bounds)
            {
                let Some((entity, body)) = self.solid_prop(handle).filter(|p| !passes(p.0)) else {
                    continue;
                };
                let depth = rapier3d::parry::query::contact(
                    &at,
                    part.shape(),
                    prop.position(),
                    prop.shape(),
                    0.,
                );
                let deep = depth
                    .ok()
                    .flatten()
                    .is_some_and(|c| c.dist < -JAM_DEPTH * SCALE);
                if deep {
                    let center = prop.position().translation / SCALE;
                    let toward = (push.carry(center).0 - center).normalize_or_zero();
                    met.push((entity, body, toward));
                }
            }
        }
        for &(_, body, _) in &met {
            if let Some(body) = self.bodies.get_mut(body) {
                body.wake_up(true);
            }
        }
        met.into_iter()
            .find(|&(_, body, toward)| self.blocked_along(body, toward))
            .map(|(entity, ..)| entity)
    }

    /// The entity and body of a movable prop that doors collide with (not debris).
    fn solid_prop(
        &self,
        handle: ColliderHandle,
    ) -> Option<(usize, rapier3d::prelude::RigidBodyHandle)> {
        use super::super::{
            DEBRIS_GROUP, INTERACTIVE_DEBRIS_GROUP, PROJECTILE_GROUP, RAGDOLL_GROUP, SHADOW_GROUP,
            WEAPON_GROUP,
        };
        let collider = self.colliders.get(handle)?;
        let body = collider.parent()?;
        let state = self.bodies.get(body)?;
        let passes = matches!(
            collider.collision_groups().memberships,
            PROJECTILE_GROUP
                | SHADOW_GROUP
                | DEBRIS_GROUP
                | INTERACTIVE_DEBRIS_GROUP
                | RAGDOLL_GROUP
                | WEAPON_GROUP
        );
        let solid = state.is_dynamic() && state.is_enabled() && collider.is_enabled() && !passes;
        let entity = usize::try_from(collider.user_data).ok()?.checked_sub(1)?;
        solid.then_some((entity, body))
    }

    /// CalculateDoorVolume: the box around an entity at each of `poses`.
    pub fn volume_at(&self, entity: usize, poses: &[(Vec3, Quat)]) -> Option<(Vec3, Vec3)> {
        let handles = self.entity_colliders.get(&entity)?;
        (handles.iter())
            .filter_map(|h| self.colliders.get(*h))
            .flat_map(|c| poses.iter().map(move |p| (c, pose(p.0, p.1))))
            .map(|(c, at)| {
                let aabb = c.shape().compute_aabb(&at);
                (aabb.mins / SCALE, aabb.maxs / SCALE)
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Whether a prop too heavy to be swept aside stands in the box (CTraceFilterDoor).
    pub fn heavy_prop_in(&self, (low, high): (Vec3, Vec3)) -> bool {
        let bounds = rapier3d::parry::bounding_volume::Aabb::new(low * SCALE, high * SCALE);
        self.queries(QueryFilter::only_dynamic())
            .intersect_aabb_conservative(bounds)
            .any(|(handle, _)| {
                let body = self
                    .solid_prop(handle)
                    .and_then(|(_, b)| self.bodies.get(b));
                body.is_some_and(|b| b.mass() >= LIGHT_PROP)
            })
    }

    /// Whether two entities pass through each other.
    pub fn pair_passes(&self, a: usize, b: usize) -> bool {
        let pairs = &self.world_sides.disabled_pairs;
        pairs.contains(&(a.min(b), a.max(b)))
    }

    /// EntityPhysics_CreateSolver and its end: two entities pass through each other.
    pub fn set_pair_passes(&mut self, a: usize, b: usize, passes: bool) {
        let pair = (a.min(b), a.max(b));
        if !passes {
            self.world_sides.disabled_pairs.remove(&pair);
            return;
        }
        self.world_sides.disabled_pairs.insert(pair);
        for id in [a, b] {
            for c in self.entity_colliders.get(&id).cloned().unwrap_or_default() {
                if let Some(collider) = self.colliders.get_mut(c) {
                    let hooks = collider.active_hooks() | ActiveHooks::FILTER_CONTACT_PAIRS;
                    collider.set_active_hooks(hooks);
                }
            }
        }
    }

    /// The box of an NPC, which its class gives it.
    pub fn npc_hull_box(&self, id: usize) -> Option<crate::npc_probe::Hull> {
        let shadow = self.npc_hulls.get(&id)?;
        Some(crate::npc_probe::Hull {
            mins: shadow.mins,
            maxs: shadow.maxs,
        })
    }
}

fn sweep(brush: &Brush, start: Vec3, end: Vec3, body: &ActorHull) -> Trace {
    let (mins, maxs) = (body.hull.mins, body.hull.maxs);
    trace_brushes(std::slice::from_ref(brush), start, end, mins, maxs, 1)
}

/// A collider's pose after its pusher's move.
pub(super) fn moved_pose(push: Option<&Push>, at: &Pose) -> Pose {
    let Some(push) = push else {
        return *at;
    };
    let turn = push.to.1 * push.from.1.inverse();
    pose(push.carry(at.translation / SCALE).0, turn * at.rotation)
}

/// The corner of the body's box a turning pusher meets first: the one farthest back along its
/// way. A pusher that only slides moves every point the same.
fn leading_corner(push: &Push, body: &ActorHull) -> Vec3 {
    let (low, high) = (body.feet + body.hull.mins, body.feet + body.hull.maxs);
    let center = (low + high) / 2.;
    let way = push.carry(center).0 - center;
    Vec3::select(way.cmplt(Vec3::ZERO), high, low)
}
