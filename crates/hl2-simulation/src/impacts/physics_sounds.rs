//! Physics collision impact and continuous sliding scrape audio emitters.

use super::{npc, Impacts, FLESH};
use crate::{entities::Scene, physics::Physics, physics_scrapes::ScrapeEvent};
use glam::Vec3 as GVec3;
use modkit_core::World;

impl Impacts {
    /// Collects `scraperough` and `scrapesmooth` cues across active VPhysics surfaceprops
    /// so map audio planning decodes them alongside impact sounds.
    pub fn required_scrape_cues(&self) -> impl Iterator<Item = String> + '_ {
        self.vphysics_props
            .iter()
            .map(String::as_str)
            .chain([FLESH])
            .chain(npc::SURFACES)
            .flat_map(move |p| {
                ["scraperough", "scrapesmooth"]
                    .into_iter()
                    .filter_map(move |key| self.property(p, key))
            })
    }

    /// CBaseEntity::VPhysicsCollision -> PhysCollisionSound -> AddImpactSound ->
    /// PlayImpactSounds for this step's collision events. CWorld's VPhysicsCollision is
    /// empty, so only non-world sides sound; 'X' (nodraw/sky) materials are silent;
    /// at least 70 u/s and 0.05 s since the pair last touched; volume (speed/320)^2;
    /// one list slot per surfaceprop (all merged past four), loudest origin kept.
    pub fn physics_collision_sounds(&self, physics: &Physics, world: &World, scene: &mut Scene) {
        struct Slot {
            prop: String,
            hit: String,
            volume: f32,
            speed: f32,
            origin: GVec3,
        }
        let mut list: Vec<Slot> = Vec::new();
        for collision in &physics.collisions {
            if collision.delta_time < 0.05 || collision.speed < 70. {
                continue;
            }
            let sides = [0, 1].map(|side| {
                (collision.entities[side].is_some() || collision.surfaceprops[side].is_some())
                    .then(|| self.collision_surface(collision, side, world, physics, scene))
            });
            let surface = |side: usize| {
                sides[side].clone().unwrap_or_else(|| {
                    self.collision_surface(collision, side, world, physics, scene)
                })
            };
            for (side, prop) in sides.iter().enumerate() {
                let Some(prop) = prop else {
                    continue;
                };
                let hit = surface(1 - side);
                let silent = |name: &str| {
                    world
                        .surface_materials
                        .get(name)
                        .is_some_and(|m| m.game_material == Some('X'))
                };
                if silent(prop) || silent(&hit) {
                    continue;
                }
                let volume = (collision.speed / 320.).powi(2).min(1.);
                let speed = collision.speed + 1e-4;
                let origin = collision.origins[side];
                if let Some(slot) = list.iter_mut().rev().find(|s| s.prop == *prop) {
                    if volume > slot.volume {
                        slot.origin = origin;
                        slot.hit = hit;
                    }
                    slot.volume += volume;
                    slot.speed = slot.speed.max(speed);
                } else if list.len() > 4 {
                    let slot = list.last_mut().expect("non-empty");
                    if volume > slot.volume {
                        slot.origin = origin;
                        slot.hit = hit;
                    }
                    slot.volume += volume;
                    slot.speed = slot.speed.max(speed);
                } else {
                    list.push(Slot {
                        prop: prop.clone(),
                        hit,
                        volume,
                        speed,
                        origin,
                    });
                }
            }
        }
        for slot in list.into_iter().rev() {
            let Some(surface) = world.surface_materials.get(&slot.prop) else {
                continue;
            };
            let Some(name) = source_assets::surfaceprops::impact_sound(
                surface,
                world.surface_materials.get(&slot.hit),
                slot.speed,
            ) else {
                continue;
            };
            scene.sounds.push(crate::sounds::SoundRequest {
                origin: Some(slot.origin),
                volume: Some(slot.volume.min(1.)),
                ..name.into()
            });
        }
    }

    /// Evaluates active `physics.frictions` contacts through `surfaceprops::scrape_sound`
    /// and drives looping `PatchOp` updates and shutdowns on `Scene::scrapes`.
    pub fn physics_friction_sounds(&self, physics: &Physics, world: &World, scene: &mut Scene) {
        let mut events = Vec::new();
        for friction in &physics.frictions {
            let props = [0, 1].map(|side| {
                self.contact_surface(
                    friction.surfaceprops[side].as_deref(),
                    friction.entities[side],
                    if side == 0 {
                        friction.normal
                    } else {
                        -friction.normal
                    },
                    friction.position,
                    (world, physics, scene),
                )
            });
            for side in [0, 1] {
                if !friction.dynamic[side] {
                    continue;
                }
                let Some(entity) = friction.entities[side] else {
                    continue;
                };
                let Some(surface) = world.surface_materials.get(&props[side]) else {
                    continue;
                };
                let hit = world.surface_materials.get(&props[1 - side]);
                let Some(cue) = source_assets::surfaceprops::scrape_sound(surface, hit) else {
                    continue;
                };
                events.push(ScrapeEvent {
                    entity,
                    cue: cue.to_owned(),
                    origin: friction.origins[side],
                    energy: friction.energy,
                });
            }
        }
        let now = scene.time;
        let states = &scene.states;
        // What is no entity of the map (a fragment, a grenade) lives as long as its body.
        let alive = |id: usize| match states.get(id) {
            Some(state) => !state.killed,
            None => physics.dynamic.contains_key(&id),
        };
        let mut requests = Vec::new();
        scene.scrapes.update(&events, alive, now, &mut requests);
        scene.sounds.extend(requests);
    }
}
