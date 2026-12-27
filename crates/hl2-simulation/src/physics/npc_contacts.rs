//! What an NPC runs into: the solid that last ended its move, what physics presses against its box
//! and what it stands on. The first is noted when it happens, the others are asked for.

use super::{npc_trace::entity_of, Physics};
use crate::npc_probe::{Hull, HullTrace, NpcCollisionWorld, Query, Stop};
use glam::Vec3;
use rapier3d::prelude::ColliderHandle;
use std::sync::Mutex;

/// How far under its feet an NPC still stands on something.
const FOOTING: f32 = 2.;

/// Something an NPC can run into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Solid {
    /// A brush of the map, by index in `World::brushes`.
    Brush(usize),
    /// A static prop, by index in `World::model_instances`.
    StaticProp(usize),
    /// A prop, a brush entity or an NPC.
    Entity(usize),
    Player,
    /// Terrain, and whatever else has no number.
    Unnamed,
}

/// The end of an NPC's move at something solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcStop {
    pub solid: Solid,
    pub normal: Vec3,
    /// `Physics::time` then.
    pub time: f64,
}
/// The sweep and its time; what it met is only named when somebody asks.
pub(super) type LastStop = Mutex<Option<(Stop, f64)>>;

impl Physics {
    pub(super) fn note_npc_stop(&self, npc: usize, stop: &Stop) {
        let Some(shadow) = self.npc_hulls.get(&npc) else {
            return;
        };
        *shadow.stop.lock().unwrap_or_else(|e| e.into_inner()) = Some((*stop, self.time));
    }

    /// What last ended a move of an NPC with a hull box, unless that was before `since`.
    pub fn npc_stop(&self, npc: usize, since: f64) -> Option<NpcStop> {
        let last = &self.npc_hulls.get(&npc)?.stop;
        let (stop, time) = (*last.lock().unwrap_or_else(|e| e.into_inner()))?;
        (time >= since).then(|| NpcStop {
            solid: self.solid_of(&stop),
            normal: stop.hit.trace.normal,
            time,
        })
    }

    /// The simulated objects in contact with an NPC's box since the last step.
    pub fn npc_touching(&self, npc: usize) -> impl Iterator<Item = Solid> + '_ {
        let own = self.npc_hulls.get(&npc).map(|shadow| shadow.collider);
        own.into_iter().flat_map(move |own| {
            let pairs = self.narrow.contact_pairs_with(own);
            let pressed = pairs.filter(|pair| pair.has_any_active_contact());
            pressed.map(move |pair| {
                let first = pair.collider1 == own;
                let partner = if first {
                    pair.collider2
                } else {
                    pair.collider1
                };
                self.collider_solid(partner)
            })
        })
    }

    /// What an NPC at `feet` stands on, by the trace its moves find their floor with.
    pub fn npc_footing(&self, npc: usize, feet: Vec3, hull: Hull) -> Option<Solid> {
        let query = Query {
            excluded_entities: &[npc],
            ..Default::default()
        };
        let base = Hull {
            maxs: hull.maxs.with_z(hull.mins.z),
            ..hull
        };
        let (start, end) = (feet + Vec3::Z * 0.1, feet - Vec3::Z * FOOTING);
        let hit = self.npc_trace_hull(start, end, base, query);
        let floor = hit.trace.fraction < 1. && hit.trace.normal.z > 0.;
        let stop = Stop {
            start,
            end,
            hull: base,
            contents_mask: query.contents_mask,
            hit,
        };
        floor.then(|| self.solid_of(&stop))
    }

    /// IPhysicsObject::GetContactPoint != 0: the entity's body touches something.
    pub fn entity_in_contact(&self, id: usize) -> bool {
        let Some(body) = self.dynamic.get(&id).and_then(|h| self.bodies.get(*h)) else {
            return false;
        };
        body.colliders().iter().any(|c| {
            self.narrow
                .contact_pairs_with(*c)
                .any(|pair| pair.has_any_active_contact())
        })
    }

    fn solid_of(&self, stop: &Stop) -> Solid {
        match stop.hit {
            HullTrace {
                entity: Some(id), ..
            } => Solid::Entity(id),
            HullTrace {
                transient: true, ..
            } => Solid::Player,
            HullTrace {
                collider: Some(handle),
                ..
            } => self.collider_solid(handle),
            _ => {
                let Hull { mins, maxs } = stop.hull;
                let brushes = &self.player_world_brushes;
                let met = brushes.met(stop.start, stop.end, mins, maxs, stop.contents_mask);
                met.map_or(Solid::Unnamed, Solid::Brush)
            }
        }
    }

    fn collider_solid(&self, handle: ColliderHandle) -> Solid {
        let prop = self.static_prop_colliders.get(&handle);
        let entity = self.colliders.get(handle).and_then(entity_of);
        match (entity, prop) {
            (Some(id), _) => Solid::Entity(id),
            (None, Some(&index)) => Solid::StaticProp(index),
            (None, None) => Solid::Unnamed,
        }
    }
}

#[cfg(test)]
mod tests;
