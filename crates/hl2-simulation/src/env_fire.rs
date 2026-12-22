//! env_fire (Source SDK `game/server/fire.cpp` CFire): an invisible entity with a heat model.
//! Heat grows to `firesize / 4` over `fireattack` seconds once lit; every 0.1 s a burning fire
//! shares its output heat (heat² / 64) with up to 16 fires inside its box and, on a 1 s clock,
//! deals `int(1 + output · 0.1 · damagescale)` DMG_BURN to the player in its box and to what
//! touches half of it, with a clear line from its centre. Heat from other fires is absorbed
//! (`ignitionpoint · 0.05`) before it lights a fire; going out leaves a −20 heat debt.
//! `health` is the fuel in seconds (0: none), spawnflag 1 burns forever.
//!
//! The client (`game/client/c_fire_smoke.cpp`) draws one `particles/fire_01.pcf` system picked
//! at ignition by `floor(firesize / 36)` at the dropped origin ([`EnvFires::effects`]); it does
//! not follow heat, plays no sound and casts no light.
//!
//! The floor drop and the damage traces need the whole world, so [`EnvFires::think`] runs in
//! the host's tick stage through a [`FireWorld`]; inputs only flag a start for that stage.
//! [`sensors`] holds env_firesource and env_firesensor.
pub mod sensors;
#[cfg(test)]
mod tests;

use crate::entities::number;
use crate::player_damage::DMG_BURN;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

const INFINITE: u32 = 0x1;
const SMOKELESS: u32 = 0x2;
const START_ON: u32 = 0x4;
const START_FULL: u32 = 0x8;
const DONT_DROP: u32 = 0x10;
const DIE_PERMANENT: u32 = 0x80;
/// FIRE_MAX_HEAT_LEVEL: heat at strength 1.
const MAX_HEAT_LEVEL: f32 = 64.;
/// FIRE_THINK_INTERVAL and fire_dmginterval.
const THINK: f64 = 0.1;
const DAMAGE_INTERVAL: f64 = 1.;
/// fire_absorbrate, fire_incomingheatscale, fire_dmgbase, fire_dmgscale.
const ABSORB_RATE: f32 = 3.;
const INCOMING_HEAT_SCALE: f32 = 0.1;
const DAMAGE_BASE: f32 = 1.;
const DAMAGE_SCALE: f32 = 0.1;
/// The neighbours a fire heats per think (pFires[16]).
const MAX_NEIGHBOURS: usize = 16;
/// StartFire's floor trace length.
pub const DROP: f32 = 1024.;
/// MASK_FIRE_SOLID: MASK_SOLID without CONTENTS_MONSTER and CONTENTS_GRATE.
pub const MASK_FIRE_SOLID: u32 = 0x4003;
/// The systems by `floor(firesize / 36)`, smoky (`_smoke`) and smokeless.
const SYSTEMS: [[&str; 2]; 4] = [
    ["env_fire_tiny_smoke", "env_fire_tiny"],
    ["env_fire_small_smoke", "env_fire_small"],
    ["env_fire_medium_smoke", "env_fire_medium"],
    ["env_fire_large_smoke", "env_fire_large"],
];

/// The particle system C_FireSmoke::Start picks for a fire of `size` units.
pub fn system(size: f32, smokeless: bool) -> &'static str {
    let bucket = ((size / 36.).floor().max(0.) as usize).min(3);
    SYSTEMS[bucket][usize::from(smokeless)]
}

#[derive(Clone, Debug)]
struct Fire {
    size: f32,
    attack: f32,
    /// The `health` keyvalue: fuel seconds given to each StartFire.
    fuel_key: f32,
    damage_scale: f32,
    flags: u32,
    enabled: bool,
    heat: f32,
    max_heat: f32,
    absorb: f32,
    fuel: f32,
    /// The world position: the entity's origin plus the floor drop.
    position: Vec3,
    drop: Vec3,
    /// Whether the effect exists (m_hEffect), and its ignition count.
    burning: bool,
    ignitions: u32,
    start: bool,
    next_think: Option<f64>,
    go_out_at: Option<f64>,
    damage_time: f64,
}

impl Fire {
    /// The collision box relative to the position: CFire::Start's while burning, else SetToOutSize.
    fn bounds(&self) -> (Vec3, Vec3) {
        if self.burning {
            let w = self.size / 4.;
            (Vec3::new(-w, -w, 0.), Vec3::new(w, w, self.size))
        } else {
            (Vec3::new(-8., -8., 0.), Vec3::splat(8.))
        }
    }
    /// GetFireDimensions: the heat and neighbour box, a point at the origin while cold (its
    /// Update still burns what holds that point and spreads, as retail).
    fn dimensions(&self) -> (Vec3, Vec3) {
        if self.heat <= 0. || self.max_heat <= 0. {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let scale = self.heat / self.max_heat;
        let r = (scale * self.size / 2.).max(16.);
        (Vec3::new(-r, -r, 0.), Vec3::new(r, r, self.size * scale))
    }
}

/// What env_fire logic sends back to the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// An output fired with the entity as activator and caller.
    Output(usize, &'static str),
    /// UTIL_Remove (SF_FIRE_DIE_PERMANENT).
    Remove(usize),
}

/// A damageable thing near fires, as the host sees it this tick.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub target: DamageTarget,
    pub min: Vec3,
    pub max: Vec3,
    pub center: Vec3,
}

/// The world queries a fire think needs, resolved by the host with physics.
pub trait FireWorld {
    /// The entity's origin, or none once it was removed.
    fn origin(&self, id: usize) -> Option<Vec3>;
    /// Where StartFire's trace from `from` 1024 units down ends (MASK_FIRE_SOLID).
    fn floor(&self, from: Vec3) -> Vec3;
    /// Whether nothing solid lies between `from` and the target's centre.
    fn clear(&self, from: Vec3, to: &Candidate) -> bool;
    /// What fire damage could reach this tick (only asked when a damage clock is due).
    fn candidates(&self) -> &[Candidate];
}

/// One ignition for the host to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FireEffect {
    pub id: usize,
    pub ignition: u32,
    pub system: &'static str,
    pub position: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct EnvFires {
    fires: BTreeMap<usize, Fire>,
    pub sensors: sensors::Sensors,
    /// Heat from burning entities this tick: (origin, radius, heat), FireSystem_AddHeatInRadius.
    pub radius_heat: Vec<(Vec3, f32, f32)>,
    pub events: Vec<Event>,
    /// Inputs that arrived after a StartFire this tick, applied once the fire has started
    /// (CFire's StartFire runs at once, so a later Extinguish or Disable still wins).
    after_start: Vec<(usize, &'static str, f32)>,
    /// What fire damage may reach, by class.
    pub targets: DamageTargets,
}

/// The entities fire damage may reach (NPCs, physics props, breakables), cached until the
/// entity list grows.
#[derive(Clone, Debug, Default)]
pub struct DamageTargets {
    seen: usize,
    pub ids: Vec<usize>,
}

impl DamageTargets {
    pub fn refresh(&mut self, world: &World) {
        if self.seen == world.entities.len() {
            return;
        }
        self.seen = world.entities.len();
        self.ids = (world.entities.iter().enumerate())
            .filter(|(_, e)| {
                let class = e.class();
                crate::npc_makers::is_npc_class(class)
                    || crate::brush_solidity::is_breakable_prop(class)
                    || class.starts_with("func_breakable")
                    || class.starts_with("func_physbox")
            })
            .map(|(id, _)| id)
            .collect();
    }
}

impl EnvFires {
    /// CFire::Spawn and Init for every env_fire; Activate's start-on waits for the first think.
    pub fn spawn(&mut self, world: &World) {
        self.fires.clear();
        self.radius_heat.clear();
        self.events.clear();
        self.after_start.clear();
        self.targets = DamageTargets::default();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_fire" {
                continue;
            }
            let flags = number(e, "spawnflags", 0.) as u32;
            let size = number(e, "firesize", 0.).max(0.);
            let max_heat = MAX_HEAT_LEVEL * size / 256.;
            let enabled = number(e, "StartDisabled", 0.) == 0.;
            let mut fire = Fire {
                size,
                attack: number(e, "fireattack", 0.),
                fuel_key: number(e, "health", 0.).trunc(),
                damage_scale: number(e, "damagescale", 0.),
                flags,
                enabled,
                heat: if flags & START_FULL != 0 {
                    max_heat
                } else {
                    0.
                },
                max_heat,
                absorb: number(e, "ignitionpoint", 0.) * 0.05,
                fuel: 0.,
                position: modkit_core::parse_vec3(e.get("origin").unwrap_or("0 0 0"))
                    .unwrap_or_default(),
                drop: Vec3::ZERO,
                burning: false,
                ignitions: 0,
                start: false,
                next_think: None,
                go_out_at: None,
                damage_time: 0.,
            };
            if flags & START_ON != 0 {
                fire.heat = max_heat;
                fire.start = true;
            } else if !enabled && fire.heat > 0. {
                // Spawn's Disable() on a START_FULL fire puts it out (none in the maps).
                go_out(&mut fire, id, &mut self.events);
            }
            self.fires.insert(id, fire);
        }
        self.sensors.spawn(world);
    }

    /// StartFire, Extinguish, ExtinguishTemporary, Enable, Disable; false for other inputs.
    pub fn input(&mut self, id: usize, input: &str, value: f32, time: f64) -> bool {
        let Some(fire) = self.fires.get_mut(&id) else {
            return self.sensors.input(id, input, time, &mut self.events);
        };
        let queued = match input {
            "extinguish" => Some("extinguish"),
            "extinguishtemporary" => Some("extinguishtemporary"),
            "disable" => Some("disable"),
            _ => None,
        };
        if let Some(queued) = queued.filter(|_| fire.start) {
            self.after_start.push((id, queued, value));
            return true;
        }
        match input {
            "startfire" => fire.start |= fire.enabled && !fire.burning,
            "extinguish" => {
                fire.flags &= !INFINITE;
                go_out_in(fire, value, time);
            }
            "extinguishtemporary" => go_out_in(fire, value, time),
            "enable" => fire.enabled = true,
            "disable" => {
                fire.enabled = false;
                if fire.heat > 0. {
                    go_out(fire, id, &mut self.events);
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether any fire, source, sensor or burning entity needs this tick's think.
    pub fn active(&self) -> bool {
        !self.radius_heat.is_empty()
            || self.sensors.active()
            || self
                .fires
                .values()
                .any(|f| f.burning || f.start || f.go_out_at.is_some() || f.next_think.is_some())
    }

    /// The effects to draw: one per burning fire, keyed by its ignition.
    pub fn effects(&self) -> impl Iterator<Item = FireEffect> + '_ {
        self.fires
            .iter()
            .filter(|(_, f)| f.burning)
            .map(|(&id, f)| FireEffect {
                id,
                ignition: f.ignitions,
                system: system(f.size, f.flags & SMOKELESS != 0),
                position: f.position,
            })
    }

    /// The number of burning fires.
    pub fn burning(&self) -> usize {
        self.fires.values().filter(|f| f.burning).count()
    }

    /// One tick: removed fires, starts, heat helpers, due go-outs and burn thinks.
    pub fn think(&mut self, now: f64, world: &impl FireWorld) -> Vec<Damage> {
        let mut damage = Vec::new();
        self.follow(world);
        let starts: Vec<usize> = self.ids(|f| f.start);
        for id in starts {
            self.start_fire(id, now, world);
        }
        for (at, radius, heat) in std::mem::take(&mut self.radius_heat) {
            for id in self.in_sphere(at, radius, false, 32) {
                self.add_heat(id, heat, false, now, world);
            }
        }
        let heat_from_sources = self.sensors.think_sources(now);
        for (at, radius, heat) in heat_from_sources {
            for id in self.in_sphere(at, radius, false, 128) {
                self.add_heat(id, heat, false, now, world);
            }
        }
        let outs = self.ids(|f| f.go_out_at.is_some_and(|at| at <= now));
        for id in outs {
            if let Some(fire) = self.fires.get_mut(&id) {
                go_out(fire, id, &mut self.events);
            }
        }
        let due = self.ids(|f| f.next_think.is_some_and(|at| at <= now));
        for id in due {
            self.update(id, now, world, &mut damage);
        }
        for (id, input, value) in std::mem::take(&mut self.after_start) {
            self.input(id, input, value, now);
        }
        let levels = self.sensor_levels();
        self.sensors.think_sensors(now, levels, &mut self.events);
        self.remove_dead();
        damage
    }

    fn ids(&self, keep: impl Fn(&Fire) -> bool) -> Vec<usize> {
        self.fires
            .iter()
            .filter(|(_, f)| keep(f))
            .map(|(&id, _)| id)
            .collect()
    }

    /// Positions follow the entities (parented fires); removed entities drop their fire
    /// without outputs, as UpdateOnRemove's DestroyEffect does.
    fn follow(&mut self, world: &impl FireWorld) {
        self.fires.retain(|&id, fire| match world.origin(id) {
            Some(origin) => {
                fire.position = origin + fire.drop;
                true
            }
            None => false,
        });
        self.sensors.follow(world);
    }

    /// Fire ids whose position is strictly within `radius` of `at` (FireSystem_GetFiresInSphere).
    fn in_sphere(&self, at: Vec3, radius: f32, burning: bool, max: usize) -> Vec<usize> {
        self.fires
            .iter()
            .filter(|(_, f)| !burning || f.heat > 0.)
            .filter(|(_, f)| f.position.distance_squared(at) < radius * radius)
            .map(|(&id, _)| id)
            .take(max)
            .collect()
    }

    /// Per sensor, the summed heat of burning fires within its radius.
    fn sensor_levels(&self) -> Vec<(usize, f32)> {
        self.sensors
            .due_spheres()
            .map(|(id, at, radius)| {
                let fires = self.in_sphere(at, radius, true, 128);
                (id, fires.iter().map(|f| self.fires[f].heat).sum())
            })
            .collect()
    }

    /// CFire::StartFire: drop to the floor, Init with the fuel, Start (OnIgnited, burn think).
    fn start_fire(&mut self, id: usize, now: f64, world: &impl FireWorld) {
        let Some(fire) = self.fires.get_mut(&id) else {
            return;
        };
        fire.start = false;
        if fire.burning {
            return;
        }
        if fire.flags & DONT_DROP == 0 {
            let floor = world.floor(fire.position);
            fire.drop += floor - fire.position;
            fire.position = floor;
        }
        fire.fuel = if fire.flags & INFINITE != 0 {
            0.
        } else {
            fire.fuel_key
        };
        if fire.flags & START_FULL != 0 {
            fire.heat = fire.max_heat;
        }
        fire.burning = true;
        fire.ignitions += 1;
        fire.go_out_at = None;
        fire.next_think = Some(now);
        fire.damage_time = 0.;
        self.events.push(Event::Output(id, "OnIgnited"));
    }

    /// CFire::AddHeat: absorb first, light a cold fire that warms past zero, clamp.
    fn add_heat(&mut self, id: usize, heat: f32, own: bool, now: f64, world: &impl FireWorld) {
        let Some(fire) = self.fires.get_mut(&id) else {
            return;
        };
        if !fire.enabled {
            return;
        }
        let mut heat = heat;
        if !own && fire.heat > 0. {
            heat *= INCOMING_HEAT_SCALE;
        }
        let cold = fire.heat <= 0.;
        if fire.absorb > 0. {
            let absorbed = heat * ABSORB_RATE;
            if absorbed > fire.absorb {
                heat -= fire.absorb / ABSORB_RATE;
                fire.absorb = 0.;
            } else {
                fire.absorb -= absorbed;
                heat = 0.;
            }
        }
        fire.heat += heat;
        let light = cold && fire.heat > 0. && !fire.burning;
        fire.heat = fire.heat.min(fire.max_heat);
        if light {
            self.start_fire(id, now, world);
        }
    }

    /// CFire::Update(0.1): fuel, growth, damage on its clock, heat to the fires in its box.
    fn update(&mut self, id: usize, now: f64, world: &impl FireWorld, damage: &mut Vec<Damage>) {
        let Some(fire) = self.fires.get_mut(&id) else {
            return;
        };
        fire.next_think = Some(now + THINK);
        if fire.fuel != 0. {
            fire.fuel -= THINK as f32;
            if fire.fuel <= 0. {
                go_out_in(fire, 1., now);
                return;
            }
        }
        let strength = fire.heat / MAX_HEAT_LEVEL;
        let growth = if fire.attack > 0. {
            fire.max_heat / fire.attack
        } else {
            fire.max_heat
        };
        self.add_heat(id, growth * THINK as f32, true, now, world);
        let fire = &self.fires[&id];
        let output = strength * fire.heat;
        let (min, max) = fire.dimensions();
        let (big, small) = (
            (fire.position + min, fire.position + max),
            (min / 2., max / 2.),
        );
        let small = (fire.position + small.0, fire.position + small.1);
        let center = fire.position + Vec3::Z * fire.bounds().1.z / 2.;
        let amount = if fire.damage_time <= now {
            let amount = ((DAMAGE_BASE + output * DAMAGE_SCALE * fire.damage_scale)
                * DAMAGE_INTERVAL as f32)
                .trunc();
            self.fires.get_mut(&id).expect("fire").damage_time = now + DAMAGE_INTERVAL;
            amount
        } else {
            0.
        };
        if amount != 0. {
            burn(world, (big, small), center, amount, damage);
        }
        let neighbours = self.neighbours(id, big);
        if !neighbours.is_empty() {
            let share = output * THINK as f32 / neighbours.len() as f32;
            for other in neighbours {
                self.add_heat(other, share, false, now, world);
            }
        }
    }

    /// The other fires whose collision box touches `area` (at most 16).
    fn neighbours(&self, id: usize, area: (Vec3, Vec3)) -> Vec<usize> {
        self.fires
            .iter()
            .filter(|&(&other, _)| other != id)
            .filter(|(_, f)| {
                let (min, max) = f.bounds();
                touches((f.position + min, f.position + max), area)
            })
            .map(|(&other, _)| other)
            .take(MAX_NEIGHBOURS)
            .collect()
    }

    fn remove_dead(&mut self) {
        for event in &self.events {
            if let Event::Remove(id) = event {
                self.fires.remove(id);
            }
        }
    }
}

/// DMG_BURN to the player in the big box and to things touching the small one, with a clear
/// line from the fire's centre (inflictor and attacker are the fire).
fn burn(
    world: &impl FireWorld,
    (big, small): ((Vec3, Vec3), (Vec3, Vec3)),
    center: Vec3,
    amount: f32,
    damage: &mut Vec<Damage>,
) {
    for c in world.candidates() {
        let area = if c.target == DamageTarget::Player {
            big
        } else {
            small
        };
        if !touches((c.min, c.max), area) || !world.clear(center, c) {
            continue;
        }
        damage.push(Damage {
            target: c.target,
            amount,
            kind: DMG_BURN,
            dissolve: false,
            direction: Vec3::ZERO,
            origin: center,
            attacker: Attacker::None,
        });
    }
}

/// IsBoxIntersectingBox.
fn touches((a0, a1): (Vec3, Vec3), (b0, b1): (Vec3, Vec3)) -> bool {
    a0.cmple(b1).all() && b0.cmple(a1).all()
}

/// GoOutInSeconds: the burn think stops; GoOut runs after `seconds`.
fn go_out_in(fire: &mut Fire, seconds: f32, now: f64) {
    fire.next_think = None;
    fire.go_out_at = Some(now + f64::from(seconds.max(0.)));
}

/// CFire::GoOut: OnExtinguished, the effect stops, a −20 heat debt; removed with spawnflag 128.
fn go_out(fire: &mut Fire, id: usize, events: &mut Vec<Event>) {
    events.push(Event::Output(id, "OnExtinguished"));
    fire.burning = false;
    fire.heat = (fire.heat - 20.).min(0.);
    fire.next_think = None;
    fire.go_out_at = None;
    if fire.flags & DIE_PERMANENT != 0 {
        events.push(Event::Remove(id));
    }
}

impl crate::entities::Scene {
    /// The scene side of env_fire events: outputs and removals.
    pub fn apply_fire_events(&mut self) {
        for event in std::mem::take(&mut self.env_fires.events) {
            match event {
                Event::Output(id, name) => self.fire(id, name, id),
                Event::Remove(id) => self.remove_entity(id),
            }
        }
    }
}
