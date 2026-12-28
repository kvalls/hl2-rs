//! Only values meaningful in both worlds cross the worker boundary. In particular, a
//! collider handle, enemy, parent or running schedule never denotes the same thing there.
use crate::{
    ai::{runtime::AiRuntime, spawn},
    entities::{arrivals::Playing, Scene},
    globals::GlobalState,
    physics::{motion::Hold, BodyState, Physics},
    projectiles::quat_angles,
};
use glam::{Quat, Vec3};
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
    /// Its middle, from its origin (WorldSpaceCenter).
    center: Vec3,
    value: f32,
    max_health: Option<f32>,
    weapon: Option<(i32, u32)>,
    motion: Option<Motion>,
    playing: Playing,
    /// Its place on what it hangs from.
    hung: Option<(Vec3, Quat)>,
}

#[derive(Clone)]
struct Motion {
    body: BodyState,
    disabled: bool,
    asleep: bool,
}

#[derive(Default)]
pub struct Arrivals(Vec<(usize, Saved)>);

/// CBaseEntity::ObjectCaps lets every entity but a brush cross (FCAP_ACROSS_TRANSITION); points,
/// logic, makers, sprites and beams take that back. The maps count on it: the door that a citizen
/// holds shut in d1_trainstation_04 comes with him from d1_trainstation_03.
fn crosses(e: &Entity) -> bool {
    const LOOSE: [&str; 6] = [
        "prop_physics",
        "prop_dynamic",
        "prop_door_rotating",
        "item_",
        "weapon_",
        "env_lightglow",
    ];
    let class = e.class();
    let brush = e.get("model").is_some_and(|m| m.starts_with('*'));
    !brush
        && !class.ends_with("maker")
        && (e.is_actor() || LOOSE.iter().any(|p| class.starts_with(p)))
}

/// What it hangs from, up to the one that stands by itself; none if one of them stays behind.
fn root_of(world: &World, scene: &Scene, mut id: usize) -> Option<usize> {
    for _ in 0..16 {
        if !crosses(&world.entities[id]) || scene.states[id].dead() {
            return None;
        }
        match &scene.states[id].parent {
            Some(parent) => id = parent.entity,
            None => return Some(id),
        }
    }
    None
}

/// The box that must touch an exit's volume.
fn bounds(world: &World, scene: &Scene, physics: &Physics, id: usize) -> (Vec3, Vec3) {
    let e = &world.entities[id];
    let origin = scene.states[id].origin;
    let hull = if e.class().starts_with("npc_") {
        crate::physics::npc_hull(e.class())
    } else {
        None
    };
    hull.map(|(low, high)| (origin + low, origin + high))
        .or_else(|| physics.entity_world_bounds(id))
        .unwrap_or((origin - Vec3::ONE, origin + Vec3::ONE))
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
            let state = &scene.states[id];
            if !state.visible
                || e.get(spawn::POOL_KEY).is_some()
                || scene.template_pending(id)
                || scene.makers.held(id)
                || global(e).is_some_and(|g| scene.globals.state(g) == GlobalState::Dead)
            {
                continue;
            }
            let Some(root) = root_of(world, scene, id) else {
                continue;
            };
            let motion = Motion::of(e, physics, id);
            if motion.is_none() && e.class().starts_with("prop_physics") {
                continue;
            }
            let (low, high) = bounds(world, scene, physics, root);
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
            let own = bounds(world, scene, physics, id);
            entries.push(Entry::capture(world, (scene, ai), id, (motion, own)));
        }
        Some(Self {
            name: name.into(),
            source,
            entries,
        })
    }

    /// Install descriptions before the regular model, AI and physics loaders run. What would
    /// stand in something solid stays away (UTIL_EntityInSolid): `buried` answers for a point.
    pub fn prepare(self, world: &mut World, buried: impl Fn(&World, Vec3) -> bool) -> Arrivals {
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
                    || (e.is_actor()
                        && crate::entities::number(e, "spawnflags", 0.) as u32
                            & crate::npc_makers::SF_NPC_TEMPLATE
                            != 0)
            }) {
                continue;
            }
            let e = &mut entry.entity;
            let p = e.origin() - self.source + destination;
            if entry.saved.hung.is_none() && buried(world, p + entry.saved.center) {
                continue;
            }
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
                world.entities.push(entry.entity);
            }
            arrivals.0.push((id, entry.saved));
        }
        arrivals
    }
}

impl Motion {
    fn of(e: &Entity, physics: &Physics, id: usize) -> Option<Self> {
        if e.is_actor()
            || !["prop_physics", "item_", "weapon_"]
                .iter()
                .any(|p| e.class().starts_with(p))
        {
            return None;
        }
        let handle = physics.entity_body(id)?;
        Some(Self {
            body: physics.body_state(handle)?,
            disabled: physics.is_motion_disabled(id),
            asleep: physics
                .ragdoll_body_center(handle)
                .is_some_and(|(_, awake)| !awake),
        })
    }
}

impl Entry {
    fn capture(
        world: &World,
        (scene, ai): (&Scene, &AiRuntime),
        id: usize,
        (motion, (low, high)): (Option<Motion>, (Vec3, Vec3)),
    ) -> Self {
        let mut entity = world.entities[id].clone();
        let state = &scene.states[id];
        let (origin, rotation) = motion.as_ref().map_or_else(
            || scene.keyed_pose(world, id),
            |m| (m.body.position, m.body.rotation),
        );
        spawn::set_pose(&mut entity, origin, quat_angles(rotation));
        for (key, value) in scene.keys_now(world, id) {
            set(&mut entity, key, value);
        }
        let hung = scene.hangs(world, id).map(|(name, place)| {
            set(&mut entity, "parentname", name);
            place
        });
        if hung.is_none() {
            entity
                .properties
                .retain(|(k, _)| !k.eq_ignore_ascii_case("parentname"));
        }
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
                center: (low + high) * 0.5 - origin,
                value: state.value,
                max_health: scene.npc_max_health.get(&id).copied(),
                weapon,
                motion,
                playing: scene.playing(id),
                hung,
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
        // A slot is meaningful only on the original map. One of the same name there is
        // somebody else: Kleiner's lab keeps an Alyx for a game that starts in it.
        let (home, slot) = &self.saved.home;
        let same = |other: &Entity| {
            other.class() == e.class() && other.get("hammerid") == e.get("hammerid")
        };
        (home.eq_ignore_ascii_case(map) && entities.get(*slot).is_some_and(same)).then_some(*slot)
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
            scene.go_on_playing(id, entry.playing);
            if let Some(place) = entry.hung {
                scene.hang_at(id, place);
            }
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
