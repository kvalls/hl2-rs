//! Which brush entities get colliders.

use super::model_colliders::apply_surface;
use super::{angles, brush_shape, pose, surface_material, Physics, MASK_SOLID, PLAYER_BRUSH_MASK};
use crate::brush_solidity::solid;
use glam::Vec3;
use modkit_core::Trace;
use modkit_core::World;
use rapier3d::prelude::{ActiveHooks, ColliderBuilder};

pub(super) mod pushers;
mod strikes;

impl Physics {
    /// One collider per brush of each solid brush entity, at its spawn pose. A brush with no
    /// solid contents (clip only: the DETAIL|MONSTERCLIP func_brush around
    /// d1_trainstation_01's turnstile) is a clip brush like the world's: the player's
    /// movement applies MASK_PLAYERSOLID (no CONTENTS_MONSTERCLIP) and physics objects pass;
    /// NPC traces keep its contents. A func_physbox whose motion is enabled is one
    /// dynamic body instead (physbox.rs).
    pub(super) fn add_brush_entity_colliders(&mut self, world: &World) {
        self.add_vehicle_clips(world);
        for id in 0..world.entities.len() {
            self.add_brush_entity_with(world, id);
        }
    }

    /// A brush entity created after the map loaded (its `BrushModel` already in the world):
    /// the colliders a map entity of the same keys gets. Queries see them after the next
    /// `refresh_entity_queries`.
    pub fn add_brush_entity(&mut self, world: &World, id: usize) {
        self.add_brush_entity_with(world, id);
        let added = self.entity_colliders.get(&id).cloned().unwrap_or_default();
        self.changed_entity_colliders.extend(added);
    }

    /// Frees a brush entity's fixed colliders (its entity is killed by the caller). A
    /// func_physbox simulated as a dynamic body is left whole: the kill disables its body as
    /// for any killed prop (`set_entity`), so its body, motion and material tables stay
    /// consistent.
    pub fn remove_brush_entity(&mut self, id: usize) {
        if self.object_body(id).is_some() {
            return;
        }
        for c in self.entity_colliders.remove(&id).unwrap_or_default() {
            self.forget_fixed_collider(c);
        }
    }

    fn add_brush_entity_with(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        self.note_entity_sight(id, e);
        let model = e
            .get("model")
            .and_then(|m| m.strip_prefix('*'))
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|model| world.brush_models.iter().find(|m| m.id == model));
        let Some(model) = model.filter(|_| solid(e)) else {
            return;
        };
        let spawn = modkit_core::parse_vec3(e.get("angles").unwrap_or("0 0 0"));
        let position = pose(e.origin(), angles(spawn.unwrap_or(Vec3::ZERO)));
        if self.add_physbox(world, id, e, model, position) {
            return;
        }
        let passed = crate::entities::pushers::passes_player(e);
        // The map's compiler gave the whole model the surface of most of its faces.
        let compiled = world.brush_model_physics.get(&model.id);
        let surface = compiled.map_or("default", |solid| &solid.surfaceprop);
        let material = surface_material(world, surface);
        for b in &model.brushes {
            let Some(shape) = brush_shape(b) else {
                continue;
            };
            let clip = b.contents & MASK_SOLID == 0;
            let builder = apply_surface(ColliderBuilder::new(shape).friction(0.8), material)
                .position(position)
                .user_data(id as u128 + 1);
            let c = self.colliders.insert(if clip {
                builder.active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS)
            } else {
                builder
            });
            if clip {
                self.world_sides.clip_brushes.insert(c);
                self.world_brush_contents.insert(c, b.contents);
                if b.contents & PLAYER_BRUSH_MASK != 0 {
                    self.entity_player_clips.push(c);
                }
            }
            if passed {
                self.hidden.passed.insert(c);
            }
            self.entity_colliders.entry(id).or_default().push(c);
            self.npc_collider_contents.insert(c, b.contents);
        }
    }

    /// Sweep the player hull against brush entities' player clips (CONTENTS_PLAYERCLIP
    /// without solid contents, MASK_PLAYERSOLID): d1_trainstation_01's func_tracktrain
    /// carries DETAIL|PLAYERCLIP blocks over its seats (the seat props are solid 0).
    /// Static world clips are traced from the BSP's planes; these move with their
    /// entity, so their planes come from the collider's current pose.
    pub(super) fn trace_entity_player_clips(
        &self,
        mut cache: std::sync::MutexGuard<'_, super::player_convex::ConvexCache>,
        sweep: (Vec3, Vec3, Vec3, Vec3),
        result: &mut Trace,
    ) {
        let (start, end, mins, maxs) = sweep;
        let low = start.min(end) + mins - Vec3::ONE;
        let high = start.max(end) + maxs + Vec3::ONE;
        for &handle in &self.entity_player_clips {
            let Some(collider) = self.colliders.get(handle).filter(|c| c.is_enabled()) else {
                continue;
            };
            if self.is_trace_only(handle) {
                continue;
            }
            let aabb = collider.compute_aabb();
            let (lo, hi) = (aabb.mins / super::SCALE, aabb.maxs / super::SCALE);
            if lo.x > high.x || lo.y > high.y || lo.z > high.z {
                continue;
            }
            if hi.x < low.x || hi.y < low.y || hi.z < low.z {
                continue;
            }
            let Some(brush) = cache.brush(handle, collider) else {
                continue;
            };
            let hit =
                modkit_core::trace_brushes(std::slice::from_ref(brush), start, end, mins, maxs, 1);
            result.start_solid |= hit.start_solid;
            result.all_solid |= hit.all_solid;
            if hit.fraction < result.fraction {
                result.fraction = hit.fraction;
                result.normal = hit.normal;
            }
        }
    }
}
