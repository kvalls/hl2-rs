//! Only values meaningful in both worlds cross the worker boundary. In particular, a
//! collider handle, enemy, parent or running schedule never denotes the same thing there.
use crate::{
    ai::{humanoid::Kind, runtime::AiRuntime, spawn},
    entities::Scene,
    globals::GlobalState,
    physics::{motion::Hold, BodyState, Physics},
    projectiles::quat_angles,
};
use glam::Vec3;
use modkit_core::{Entity, World};

#[derive(Clone)]
pub struct Transfer {
    name: String,
    source: Vec3,
    entries: Vec<Entry>,
}

#[derive(Clone)]
struct Entry {
    entity: Entity,
    saved: Saved,
}

#[derive(Clone)]
struct Saved {
    home: (String, usize),
    value: f32,
    max_health: Option<f32>,
    weapon: Option<(i32, u32)>,
    motion: Option<Motion>,
}

#[derive(Clone)]
struct Motion {
    body: BodyState,
    disabled: bool,
    asleep: bool,
}

#[derive(Default)]
pub struct Arrivals(Vec<(usize, Saved)>);

fn companion(e: &Entity) -> bool {
    matches!(Kind::for_class(e.class()), Some(Kind::Companion { .. }))
}

fn global(e: &Entity) -> Option<&str> {
    e.get("globalname").filter(|n| !n.is_empty())
}

fn set(e: &mut Entity, key: &str, value: String) {
    e.properties.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
    e.properties.push((key.to_owned(), value));
}

impl Transfer {
    /// The caller owns the BSP visibility index. Unknown visibility is only acceptable
    /// when the volume itself bounds the selection.
    pub fn capture(
        world: &World,
        scene: &Scene,
        ai: &AiRuntime,
        physics: &Physics,
        name: &str,
        mut visible: impl FnMut(Vec3, Vec3) -> Option<bool>,
    ) -> Option<Self> {
        let source = super::landmark(world, name)?;
        let volumes: Vec<_> = world
            .entities
            .iter()
            .enumerate()
            .filter_map(|(id, e)| {
                (e.class() == "trigger_transition"
                    && !scene.states[id].killed
                    && e.get("targetname")
                        .is_some_and(|v| v.eq_ignore_ascii_case(name)))
                .then_some(id)
            })
            .collect();
        let mut entries = Vec::new();
        for (id, e) in world.entities.iter().enumerate() {
            let npc = companion(e);
            if !npc
                && !matches!(
                    e.class(),
                    "prop_physics" | "prop_physics_override" | "prop_physics_multiplayer"
                )
            {
                continue;
            }
            let state = &scene.states[id];
            if state.dead()
                || !state.is_visible()
                || state.parent.is_some()
                || e.get(spawn::POOL_KEY).is_some()
                || global(e).is_some_and(|g| scene.globals.state(g) == GlobalState::Dead)
            {
                continue;
            }
            let motion = if npc {
                None
            } else {
                let Some(handle) = physics.entity_body(id) else {
                    continue;
                };
                let Some(body) = physics.body_state(handle) else {
                    continue;
                };
                Some(Motion {
                    body,
                    disabled: physics.is_motion_disabled(id),
                    asleep: physics
                        .ragdoll_body_center(handle)
                        .is_some_and(|(_, awake)| !awake),
                })
            };
            let (origin, rotation) = motion.as_ref().map_or((state.origin, state.rotation), |m| {
                (m.body.position, m.body.rotation)
            });
            let (low, high) = if npc {
                let Some((mins, maxs)) = crate::physics::npc_hull(e.class()) else {
                    continue;
                };
                (origin + mins, origin + maxs)
            } else {
                let Some(bounds) = physics.entity_world_bounds(id) else {
                    continue;
                };
                bounds
            };
            if !volumes.is_empty()
                && !volumes
                    .iter()
                    .any(|&v| scene.touches(world, v, (low + high) * 0.5, (high - low) * 0.5))
            {
                continue;
            }
            if !visible(low, high).unwrap_or(!volumes.is_empty()) {
                continue;
            }
            entries.push(Entry::capture(
                world, scene, ai, id, origin, rotation, motion,
            ));
        }
        Some(Self {
            name: name.into(),
            source,
            entries,
        })
    }

    /// Install descriptions before the regular model, AI and physics loaders run.
    pub fn prepare(self, world: &mut World) -> Arrivals {
        let mut arrivals = Arrivals::default();
        let Some(destination) = super::landmark(world, &self.name) else {
            return arrivals;
        };
        let authored = world.entities.len();
        for mut entry in self.entries {
            let slot = entry.destination(&world.name, &world.entities[..authored]);
            if slot.is_none() && global(&entry.entity).is_some() {
                continue;
            }
            let id = slot.unwrap_or(world.entities.len());
            if arrivals.0.iter().any(|(used, _)| *used == id) {
                continue;
            }
            if slot.is_some_and(|i| {
                let e = &world.entities[i];
                e.get("parentname").is_some_and(|name| !name.is_empty())
                    || (companion(e)
                        && crate::entities::number(e, "spawnflags", 0.) as u32
                            & crate::npc_makers::SF_NPC_TEMPLATE
                            != 0)
            }) {
                continue;
            }
            let e = &mut entry.entity;
            let p = e.origin() - self.source + destination;
            set(e, "origin", format!("{} {} {}", p.x, p.y, p.z));
            if let Some(target) = world.entities.get_mut(id) {
                // Keep the destination's I/O, Hammer id and script-facing names.
                for key in [
                    "origin",
                    "angles",
                    "model",
                    "skin",
                    "body",
                    "squadname",
                    "additionalequipment",
                ] {
                    if let Some(v) = e.get(key) {
                        set(target, key, v.into());
                    }
                }
            } else {
                e.properties.retain(|(key, _)| {
                    !key.eq_ignore_ascii_case("parentname")
                        && !key
                            .get(..2)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("on"))
                });
                world.entities.push(entry.entity);
            }
            arrivals.0.push((id, entry.saved));
        }
        arrivals
    }
}

impl Entry {
    fn capture(
        world: &World,
        scene: &Scene,
        ai: &AiRuntime,
        id: usize,
        origin: Vec3,
        rotation: glam::Quat,
        motion: Option<Motion>,
    ) -> Self {
        let mut entity = world.entities[id].clone();
        let state = &scene.states[id];
        spawn::set_pose(&mut entity, origin, quat_angles(rotation));
        if let Some(model) = scene.model_swaps.get(&id) {
            set(&mut entity, "model", model.clone());
        }
        if let Some(body) = scene.bodies.get(&id) {
            set(&mut entity, "body", body.to_string());
        }
        let weapon = ai.actors.get(&id).and_then(|actor| {
            set(
                &mut entity,
                "squadname",
                actor.transition_squad().unwrap_or_default().into(),
            );
            set(
                &mut entity,
                "additionalequipment",
                ai.weapon_class(id).unwrap_or_default(),
            );
            actor.weapon.as_ref().map(|w| (w.clip1, w.shots))
        });
        Self {
            entity,
            saved: Saved {
                home: scene
                    .arrivals
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| (world.name.clone(), id)),
                value: state.value,
                max_health: scene.npc_max_health.get(&id).copied(),
                weapon,
                motion,
            },
        }
    }

    fn destination(&self, map: &str, entities: &[Entity]) -> Option<usize> {
        let e = &self.entity;
        if let Some(name) = global(e) {
            return entities.iter().position(|other| {
                other.class() == e.class()
                    && global(other).is_some_and(|n| n.eq_ignore_ascii_case(name))
            });
        }
        // A slot is meaningful only on the original map. Shared targetnames are
        // common among groups of props and citizens and are not unique identities.
        if self.saved.home.0.eq_ignore_ascii_case(map)
            && entities.get(self.saved.home.1).is_some_and(|other| {
                other.class() == e.class() && other.get("hammerid") == e.get("hammerid")
            })
        {
            return Some(self.saved.home.1);
        }
        if !matches!(e.class(), "npc_alyx" | "npc_barney") {
            return None;
        }
        let name = e.get("targetname").filter(|n| !n.is_empty())?;
        let mut matching = entities.iter().enumerate().filter(|(_, other)| {
            other.class() == e.class()
                && global(other).is_none()
                && other
                    .get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
                && other.get(spawn::POOL_KEY).is_none()
        });
        let (id, _) = matching.next()?;
        matching.next().is_none().then_some(id)
    }
}

impl Arrivals {
    pub fn restore(
        self,
        world: &World,
        scene: &mut Scene,
        ai: &mut AiRuntime,
        physics: &mut Physics,
    ) {
        for (id, entry) in self.0 {
            if scene.states[id].killed {
                scene.release_arrival(world, id);
            }
            if scene.states[id].dead() {
                continue;
            }
            scene.states[id].value = entry.value;
            ai.init_squad(world, scene, id);
            scene.arrivals.insert(id, entry.home);
            if let Some(max) = entry.max_health {
                scene.npc_max_health.insert(id, max);
            }
            if let (Some((clip, shots)), Some(weapon)) = (
                entry.weapon,
                ai.actors
                    .get_mut(&id)
                    .and_then(|actor| actor.weapon.as_mut()),
            ) {
                weapon.clip1 = clip;
                weapon.shots = shots;
            }
            if let (Some(m), Some(handle)) = (entry.motion, physics.entity_body(id)) {
                if m.disabled {
                    let e = &world.entities[id];
                    let hold = Hold::of(e).unwrap_or_else(|| Hold::after_stop(e));
                    physics.disable_motion(id, hold);
                } else {
                    physics.enable_motion(id);
                    if m.asleep {
                        physics.ragdoll_sleep(&[handle]);
                    } else {
                        physics.set_body_velocity(
                            handle,
                            m.body.velocity,
                            m.body.local_angular_degrees,
                        );
                    }
                }
            }
        }
        // They go on moving: nobody enabled their motion here.
        physics.take_started();
    }
}
