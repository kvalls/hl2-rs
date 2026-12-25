//! Ammo crates (`item_ammo_crate`), breakable item crates (`item_item_crate`), and dynamic
//! resupply (`item_dynamic_resupply`), matching Source SDK `game/server/hl2/{item_ammo.cpp,
//! item_itemcrate.cpp,item_dynamic_resupply.cpp}`. By @OrbitalMan (PR #5, 457256cf).

use crate::{
    entities::{PhysGunPickup, Scene, State},
    gameplay::{Inventory, Weapon},
    skill::Skill,
    sounds::SoundRequest,
};
use glam::Vec3;
use modkit_core::{Entity, World};
use source_assets::models::set_body_value;
use std::collections::BTreeMap;

const AMMO_CRATE_CLOSE_DELAY: f64 = 1.5;
const POTENTIAL_ITEM_RADIUS: f32 = 1024.0;
/// DYNAMIC_ITEM_THINK: how often a resupply looks whether the player is in its PVS.
const RESUPPLY_THINK: f64 = 1.0;
/// CItem::ActivateWhenAtRest: an item out of a crate is not taken any sooner.
const SETTLE_TIME: f64 = 0.5;
const SF_DYNAMICRESUPPLY_USE_MASTER: u32 = 1;
const SF_DYNAMICRESUPPLY_IS_MASTER: u32 = 2;
const SF_DYNAMICRESUPPLY_ALWAYS_SPAWN: u32 = 4;
const SF_DYNAMICRESUPPLY_FALLBACK_TO_VIAL: u32 = 8;
const SF_DYNAMICRESUPPLY_ALTERNATE_MASTER: u32 = 16;

struct AmmoCrateSpec {
    ammo: &'static str,
    amount: i32,
    weapon: Option<&'static str>,
}

const AMMO_CRATES: [AmmoCrateSpec; 10] = [
    AmmoCrateSpec {
        ammo: "Pistol",
        amount: 300,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "SMG1",
        amount: 300,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "AR2",
        amount: 300,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "RPG_Round",
        amount: 3,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "Buckshot",
        amount: 120,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "Grenade",
        amount: 5,
        weapon: Some("weapon_frag"),
    },
    AmmoCrateSpec {
        ammo: "357",
        amount: 50,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "XBowBolt",
        amount: 50,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "AR2AltFire",
        amount: 3,
        weapon: None,
    },
    AmmoCrateSpec {
        ammo: "SMG1_Grenade",
        amount: 5,
        weapon: None,
    },
];

struct ResupplyAmmoSpec {
    class: &'static str,
    ammo: &'static str,
    desired_key: &'static str,
    count: i32,
    full_prob: f32,
    default_desired: f32,
}

const RESUPPLY_AMMO: [ResupplyAmmoSpec; 10] = [
    ResupplyAmmoSpec {
        class: "item_ammo_pistol",
        ammo: "Pistol",
        desired_key: "DesiredAmmoPistol",
        count: 20,
        full_prob: 0.5,
        default_desired: 0.5,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_smg1",
        ammo: "SMG1",
        desired_key: "DesiredAmmoSMG1",
        count: 45,
        full_prob: 0.4,
        default_desired: 0.5,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_smg1_grenade",
        ammo: "SMG1_Grenade",
        desired_key: "DesiredAmmoSMG1_Grenade",
        count: 1,
        full_prob: 0.0,
        default_desired: 0.1,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_ar2",
        ammo: "AR2",
        desired_key: "DesiredAmmoAR2",
        count: 20,
        full_prob: 0.0,
        default_desired: 0.4,
    },
    ResupplyAmmoSpec {
        class: "item_box_buckshot",
        ammo: "Buckshot",
        desired_key: "DesiredAmmoBuckshot",
        count: 20,
        full_prob: 0.0,
        default_desired: 0.5,
    },
    ResupplyAmmoSpec {
        class: "item_rpg_round",
        ammo: "RPG_Round",
        desired_key: "DesiredAmmoRPG_Round",
        count: 1,
        full_prob: 0.0,
        default_desired: 0.0,
    },
    ResupplyAmmoSpec {
        class: "weapon_frag",
        ammo: "Grenade",
        desired_key: "DesiredAmmoGrenade",
        count: 1,
        full_prob: 0.1,
        default_desired: 0.1,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_357",
        ammo: "357",
        desired_key: "DesiredAmmo357",
        count: 6,
        full_prob: 0.0,
        default_desired: 0.0,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_crossbow",
        ammo: "XBowBolt",
        desired_key: "DesiredAmmoCrossbow",
        count: 6,
        full_prob: 0.0,
        default_desired: 0.0,
    },
    ResupplyAmmoSpec {
        class: "item_ammo_ar2_altfire",
        ammo: "AR2AltFire",
        desired_key: "DesiredAmmoAR2_AltFire",
        count: 1,
        full_prob: 0.0,
        default_desired: 0.0,
    },
];

const DS_GRENADE_INDEX: usize = 6;
const RESUPPLY_HEALTH_CLASSES: [&str; 2] = ["item_healthkit", "item_battery"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum AmmoCratePhase {
    Idle,
    Opening {
        give_at: f64,
        gave: bool,
        close_at: f64,
    },
    Closing {
        finish_at: f64,
    },
}

#[derive(Clone, Debug)]
struct AmmoCrateState {
    ammo_type: usize,
    phase: AmmoCratePhase,
    full_body: i32,
    empty_body: i32,
}

#[derive(Clone, Debug)]
struct ResupplyState {
    spawnflags: u32,
    desired_health: [f32; 2],
    desired_ammo: [f32; 10],
    next_think: f64,
    force_calculate: bool,
}

#[derive(Clone, Debug)]
struct PendingResupply {
    origin: Vec3,
    angles: Vec3,
    alternate_master: Option<String>,
    always_spawn: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrateSpawn {
    pub class: String,
    pub origin: Vec3,
    pub angles: Vec3,
    /// An item straight out of a crate, which the player cannot take at once.
    pub settles: bool,
}

pub struct Crates {
    ammo_crates: BTreeMap<usize, AmmoCrateState>,
    resupplies: BTreeMap<usize, ResupplyState>,
    master_resupply: Option<usize>,
    pending_resupplies: Vec<PendingResupply>,
    pub spawns: Vec<CrateSpawn>,
    /// Items that fell out of crates, and when they can be taken.
    settling: Vec<(usize, f64)>,
    rng: u64,
}

impl Default for Crates {
    fn default() -> Self {
        Self {
            ammo_crates: BTreeMap::new(),
            resupplies: BTreeMap::new(),
            master_resupply: None,
            pending_resupplies: Vec::new(),
            spawns: Vec::new(),
            settling: Vec::new(),
            rng: 1,
        }
    }
}

/// The label of the hidden template of what crates and resupplies drop.
pub fn pool_label(class: &str) -> String {
    format!("crate {}", class.to_lowercase())
}

/// UTIL_PrecacheOther of the crates and CItem_DynamicResupply::Precache: one hidden template
/// for each class that this map's crates and resupplies can make, before models load.
pub fn append_pool(world: &mut World) {
    let mut classes = std::collections::BTreeSet::new();
    let mut resupplies = false;
    for entity in &world.entities {
        let held = match entity.class() {
            "item_item_crate" => entity.get("ItemClass").unwrap_or("").trim(),
            class => class,
        };
        if held.eq_ignore_ascii_case("item_dynamic_resupply") {
            resupplies = true;
        } else if entity.class() == "item_item_crate" && !held.is_empty() {
            classes.insert(held.to_lowercase());
        }
    }
    if resupplies {
        classes.extend(RESUPPLY_AMMO.iter().map(|spec| spec.class.to_owned()));
        classes.extend(RESUPPLY_HEALTH_CLASSES.map(str::to_owned));
        classes.insert("item_healthvial".into());
    }
    let hidden = crate::ai::spawn::POOL_ORIGIN;
    for class in classes {
        let label = pool_label(&class);
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), class),
                (
                    "origin".into(),
                    format!("{} {} {}", hidden.x, hidden.y, hidden.z),
                ),
                (crate::ai::spawn::POOL_KEY.into(), label),
            ],
        });
    }
}

impl Crates {
    fn next_unit(&mut self) -> f32 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next_unit()
    }

    pub fn is_ammo_crate(&self, id: usize) -> bool {
        self.ammo_crates.contains_key(&id)
    }

    pub(crate) fn spawn_one(&mut self, world: &World, id: usize, states: &mut [State], time: f64) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        if e.class() == "item_ammo_crate" {
            let kind = parse_int(e, "AmmoType", 0).clamp(0, AMMO_CRATES.len() as i32 - 1) as usize;
            let (full_body, empty_body) = crate_bodies(world, id);
            self.ammo_crates.insert(
                id,
                AmmoCrateState {
                    ammo_type: kind,
                    phase: AmmoCratePhase::Idle,
                    full_body,
                    empty_body,
                },
            );
            if let Some(s) = states.get_mut(id) {
                s.animation = "idle".into();
                s.animation_time_override = Some(0.);
            }
        } else if e.class() == "item_dynamic_resupply" {
            let state = ResupplyState::from_entity(e, time, &mut self.rng);
            if state.spawnflags & SF_DYNAMICRESUPPLY_IS_MASTER != 0
                && self.master_resupply.is_none()
            {
                self.master_resupply = Some(id);
            }
            self.resupplies.insert(id, state);
        }
    }
}

impl ResupplyState {
    fn from_entity(e: &Entity, time: f64, rng: &mut u64) -> Self {
        let spawnflags = e
            .get("spawnflags")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(SF_DYNAMICRESUPPLY_USE_MASTER);
        let desired_health = [
            parse_f32(e, "DesiredHealth", 1.0),
            parse_f32(e, "DesiredArmor", 0.3),
        ];
        let mut desired_ammo = [0.0f32; 10];
        for (i, spec) in RESUPPLY_AMMO.iter().enumerate() {
            desired_ammo[i] = parse_f32(e, spec.desired_key, spec.default_desired);
        }
        *rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let stagger = 0.2 + 0.2 * ((*rng >> 40) as f64 / (1u64 << 24) as f64);
        Self {
            spawnflags,
            desired_health,
            desired_ammo,
            next_think: time + stagger,
            force_calculate: false,
        }
    }

    fn default_ratiod(spawnflags: u32) -> Self {
        let mut desired_ammo = [0.0f32; 10];
        for (i, spec) in RESUPPLY_AMMO.iter().enumerate() {
            desired_ammo[i] = spec.default_desired;
        }
        Self {
            spawnflags,
            desired_health: [1.0, 0.3],
            desired_ammo,
            next_think: 0.,
            force_calculate: false,
        }
    }
}

fn parse_int(e: &Entity, key: &str, default: i32) -> i32 {
    e.get(key)
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

fn parse_f32(e: &Entity, key: &str, default: f32) -> f32 {
    e.get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn crate_bodies(world: &World, id: usize) -> (i32, i32) {
    let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
        return (0, 0);
    };
    let Some(parts) = world.model_body_parts.get(&instance.asset_key()) else {
        return (instance.body, instance.body);
    };
    let Some(&group) = parts.get(1) else {
        return (instance.body, instance.body);
    };
    (
        set_body_value(group, instance.body, 1),
        set_body_value(group, instance.body, 0),
    )
}

fn sequence_duration(world: &World, id: usize, sequence: &str) -> (f64, Option<f64>) {
    let clip = world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .and_then(|i| world.rigs.get(&i.asset_key()))
        .and_then(|rig| rig.clips.get(sequence));
    let Some(clip) = clip else {
        return (1.0, None);
    };
    let duration = f64::from(clip.duration().max(0.015));
    let give_at = clip
        .events
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("AE_AMMOCRATE_PICKUP_AMMO"))
        .map(|e| f64::from(e.cycle) * duration);
    (duration, give_at)
}

impl Scene {
    pub(crate) fn spawn_crates(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            self.crates
                .spawn_one(world, id, &mut self.states, self.time);
        }
    }

    pub fn is_ammo_crate(&self, id: usize) -> bool {
        self.crates.is_ammo_crate(id)
    }

    /// `CItem_AmmoCrate::Use`: opens the crate, plays `AmmoCrate.Open`, fires `OnUsed`, and resets
    /// the close timer (1.5 s).
    pub fn use_ammo_crate(&mut self, world: &World, id: usize) -> bool {
        let Some(state) = self.states.get(id) else {
            return false;
        };
        if state.killed || !state.enabled || !self.crates.ammo_crates.contains_key(&id) {
            return false;
        }
        let origin = state.origin;
        self.fire(id, "OnUsed", usize::MAX);
        let (duration, give_at) = sequence_duration(world, id, "open");
        let crate_state = self.crates.ammo_crates.get_mut(&id).expect("ammo crate");
        let is_opening = matches!(crate_state.phase, AmmoCratePhase::Opening { .. });
        if !is_opening {
            crate_state.phase = AmmoCratePhase::Opening {
                give_at: self.time + give_at.unwrap_or(duration * 0.9),
                gave: false,
                close_at: self.time + AMMO_CRATE_CLOSE_DELAY,
            };
            self.states[id].animation = "open".into();
            self.states[id].animation_started = self.time;
            self.states[id].animation_time_override = None;
            self.sounds.push(SoundRequest {
                origin: Some(origin),
                emitter: Some(id as u64),
                .."AmmoCrate.Open".into()
            });
        } else if let AmmoCratePhase::Opening { close_at, .. } = &mut crate_state.phase {
            *close_at = self.time + AMMO_CRATE_CLOSE_DELAY;
        }
        true
    }

    /// Queues spawned items / resupplies when `item_item_crate` breaks (`CItem_ItemCrate::OnBreak`).
    pub(crate) fn on_item_crate_break(&mut self, world: &World, id: usize, breaker: usize) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        if e.class() != "item_item_crate" {
            return;
        }
        self.fire(id, "OnCacheInteraction", breaker);
        let Some(class) = e.get("ItemClass").map(str::trim).filter(|s| !s.is_empty()) else {
            return;
        };
        let count = parse_int(e, "ItemCount", 1).clamp(0, 16) as usize;
        let alternate_master = e
            .get("SpecificResupply")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let (origin, rotation) = (self.states[id].origin, self.states[id].rotation);
        let (center, half) = crate::entities::own_box(world, id, e).unwrap_or_default();
        for i in 0..count {
            // RandomPointInBounds(0.25 .. 0.75) of the crate, turned at random.
            let crates = &mut self.crates;
            let share = Vec3::from_array([(); 3].map(|()| crates.between(-0.5, 0.5)));
            let origin = origin + rotation * (center + half * share);
            let angles = [(-20., 20.), (0., 360.), (-20., 20.)];
            let angles = Vec3::from_array(angles.map(|(low, high)| crates.between(low, high)));
            if class.eq_ignore_ascii_case("item_dynamic_resupply") {
                crates.pending_resupplies.push(PendingResupply {
                    origin,
                    angles,
                    alternate_master: alternate_master.clone(),
                    always_spawn: i == 0,
                });
            } else {
                crates.spawns.push(CrateSpawn {
                    class: class.to_owned(),
                    origin,
                    angles,
                    settles: class.starts_with("item_"),
                });
            }
        }
    }

    /// CItem::ActivateWhenAtRest of an item the host has just made.
    pub fn settle_item(&mut self, id: usize) {
        self.states[id].enabled = false;
        self.crates.settling.push((id, self.time + SETTLE_TIME));
    }

    /// CItem::ComeToRest.
    fn settled_items(&mut self) {
        let (time, states) = (self.time, &mut self.states);
        self.crates.settling.retain(|&(id, at)| {
            states[id].enabled |= at <= time;
            at > time
        });
    }

    /// CItem_ItemCrate::OnPhysGunPickup: found, and broken by a punt unless it is a beacon's.
    pub(crate) fn crate_physgun_pickup(&mut self, world: &World, id: usize, why: PhysGunPickup) {
        self.fire(id, "OnCacheInteraction", usize::MAX);
        let beacon = parse_int(&world.entities[id], "CrateAppearance", 0) == 1;
        if why != PhysGunPickup::Punt || beacon {
            return;
        }
        let Some(health) = crate::gameplay::breakable_health(world, self, id) else {
            return;
        };
        self.entity_damage.push(crate::projectiles::Damage {
            target: crate::projectiles::DamageTarget::Entity(id),
            amount: health,
            kind: 0,
            dissolve: false,
            direction: Vec3::ZERO,
            origin: self.states[id].origin,
            attacker: crate::projectiles::Attacker::Player,
        });
    }

    pub(crate) fn resupply_input(&mut self, id: usize, input: &str) -> bool {
        if !self.crates.resupplies.contains_key(&id) {
            return false;
        }
        match input {
            "becomemaster" => {
                if let Some(old) = self.crates.master_resupply {
                    if let Some(prev) = self.crates.resupplies.get_mut(&old) {
                        prev.spawnflags &= !SF_DYNAMICRESUPPLY_IS_MASTER;
                    }
                }
                self.crates
                    .resupplies
                    .get_mut(&id)
                    .expect("resupply")
                    .spawnflags |= SF_DYNAMICRESUPPLY_IS_MASTER;
                self.crates.master_resupply = Some(id);
                true
            }
            "calculatetype" => {
                self.crates
                    .resupplies
                    .get_mut(&id)
                    .expect("resupply")
                    .force_calculate = true;
                true
            }
            _ => false,
        }
    }

    /// Advances `item_ammo_crate` open/close cycles and resolves `item_dynamic_resupply` spawns.
    pub fn tick_crates(
        &mut self,
        world: &World,
        inv: &mut Inventory,
        weapons: &BTreeMap<String, Weapon>,
    ) {
        self.settled_items();
        self.tick_ammo_crates(world, inv, weapons);
        self.tick_dynamic_resupplies(world, inv, weapons);
    }

    fn tick_ammo_crates(
        &mut self,
        world: &World,
        inv: &mut Inventory,
        weapons: &BTreeMap<String, Weapon>,
    ) {
        if self.crates.ammo_crates.is_empty() {
            return;
        }
        let ids: Vec<usize> = self.crates.ammo_crates.keys().copied().collect();
        for id in ids {
            let (close_dur, _) = sequence_duration(world, id, "close");
            let crate_state = self.crates.ammo_crates.get_mut(&id).expect("ammo crate");
            let spec = &AMMO_CRATES[crate_state.ammo_type];
            let origin = self.states[id].origin;
            match crate_state.phase {
                AmmoCratePhase::Idle => {}
                AmmoCratePhase::Opening {
                    give_at,
                    gave,
                    close_at,
                } => {
                    let mut now_gave = gave;
                    if !gave && self.time >= give_at {
                        now_gave = true;
                        let mut took = false;
                        if let Some(weapon) = spec.weapon {
                            if !inv.owned.contains_key(weapon) {
                                inv.owned.insert(weapon.into(), -1);
                                took = true;
                            }
                        }
                        if inv.give_ammo(spec.ammo, spec.amount, weapons) > 0 {
                            took = true;
                        }
                        if took {
                            self.bodies.insert(id, crate_state.empty_body);
                            self.sounds.push(SoundRequest {
                                origin: Some(origin),
                                .."BaseCombatCharacter.AmmoPickup".into()
                            });
                        }
                    }
                    if self.time >= close_at {
                        crate_state.phase = AmmoCratePhase::Closing {
                            finish_at: self.time + close_dur,
                        };
                        self.states[id].animation = "close".into();
                        self.states[id].animation_started = self.time;
                        self.states[id].animation_time_override = None;
                    } else if now_gave != gave {
                        crate_state.phase = AmmoCratePhase::Opening {
                            give_at,
                            gave: now_gave,
                            close_at,
                        };
                    }
                }
                AmmoCratePhase::Closing { finish_at } => {
                    if self.time >= finish_at {
                        crate_state.phase = AmmoCratePhase::Idle;
                        self.sounds.push(SoundRequest {
                            origin: Some(origin),
                            emitter: Some(id as u64),
                            .."AmmoCrate.Close".into()
                        });
                        self.states[id].animation = "idle".into();
                        self.states[id].animation_started = self.time;
                        self.states[id].animation_time_override = Some(0.);
                        self.bodies.insert(id, crate_state.full_body);
                    }
                }
            }
        }
    }

    fn tick_dynamic_resupplies(
        &mut self,
        world: &World,
        inv: &Inventory,
        weapons: &BTreeMap<String, Weapon>,
    ) {
        self.resolve_pending_resupplies(world, inv, weapons);
        if self.crates.resupplies.is_empty() {
            return;
        }
        let ids: Vec<usize> = self.crates.resupplies.keys().copied().collect();
        for id in ids {
            if self.states[id].killed {
                continue;
            }
            let own = self.crates.resupplies[&id].clone();
            if self.crates.master_resupply == Some(id)
                || own.spawnflags
                    & (SF_DYNAMICRESUPPLY_IS_MASTER | SF_DYNAMICRESUPPLY_ALTERNATE_MASTER)
                    != 0
            {
                continue;
            }
            if !own.force_calculate && (self.logic_autos_pending() || own.next_think > self.time) {
                continue;
            }
            let origin = self.states[id].origin;
            // CheckPVSThink; the host lists what the player's PVS holds.
            if !own.force_calculate && !self.look_targets.in_pvs(id) {
                if let Some(r) = self.crates.resupplies.get_mut(&id) {
                    r.next_think = self.time + RESUPPLY_THINK;
                }
                continue;
            }
            let angles = world.entities[id].get("angles");
            let angles = angles.and_then(modkit_core::parse_vec3).unwrap_or_default();
            self.spawn_resupply_choice(
                world,
                inv,
                weapons,
                &own,
                own.spawnflags & SF_DYNAMICRESUPPLY_USE_MASTER != 0,
                (origin, angles),
            );
            self.states[id].killed = true;
            self.states[id].visible = false;
        }
    }

    fn resolve_pending_resupplies(
        &mut self,
        world: &World,
        inv: &Inventory,
        weapons: &BTreeMap<String, Weapon>,
    ) {
        let pending = std::mem::take(&mut self.crates.pending_resupplies);
        for item in pending {
            let mut flags = SF_DYNAMICRESUPPLY_USE_MASTER;
            if item.always_spawn {
                flags |= SF_DYNAMICRESUPPLY_ALWAYS_SPAWN;
            }
            let alt = item
                .alternate_master
                .as_deref()
                .and_then(|name| {
                    world.entities.iter().position(|e| {
                        e.class() == "item_dynamic_resupply"
                            && e.get("targetname")
                                .is_some_and(|t| t.eq_ignore_ascii_case(name))
                    })
                })
                .and_then(|id| self.crates.resupplies.get(&id).cloned());
            // DynamicResupply_InitFromAlternateMaster takes only the wishes of the named one, and
            // then no master counts; a name that fits none changes nothing.
            let use_master = alt.is_none();
            let mut own = ResupplyState::default_ratiod(flags);
            if let Some(alt) = alt {
                own.desired_health = alt.desired_health;
                own.desired_ammo = alt.desired_ammo;
            }
            self.spawn_resupply_choice(
                world,
                inv,
                weapons,
                &own,
                use_master,
                (item.origin, item.angles),
            );
        }
    }

    fn spawn_resupply_choice(
        &mut self,
        world: &World,
        inv: &Inventory,
        weapons: &BTreeMap<String, Weapon>,
        own: &ResupplyState,
        use_master: bool,
        (origin, angles): (Vec3, Vec3),
    ) {
        let master = if use_master {
            self.crates
                .master_resupply
                .and_then(|mid| self.crates.resupplies.get(&mid))
                .unwrap_or(own)
        } else {
            own
        }
        .clone();
        let roll = self.crates.next_unit();
        let chosen = choose_resupply(
            (world, &self.states, &self.skill),
            (inv, weapons),
            (own, &master),
            (origin, roll),
        );
        queue_resupply_spawns(world, &mut self.crates, chosen, (origin, angles));
    }
}

/// SpawnItemFromRatio: an item stands on the spot, the next one 6 units over its top and up to 6
/// aside.
fn queue_resupply_spawns(
    world: &World,
    crates: &mut Crates,
    chosen: (Option<&'static str>, Option<&'static str>),
    (mut origin, angles): (Vec3, Vec3),
) {
    let rotation = crate::physics::angles(angles);
    for class in [chosen.0, chosen.1].into_iter().flatten() {
        let (low, high) = heights(world, class, rotation);
        origin.z += (-low).max(0.);
        crates.spawns.push(CrateSpawn {
            class: class.to_owned(),
            origin,
            angles,
            settles: false,
        });
        origin.z += high + 6.;
        origin.x += crates.between(-6., 6.);
        origin.y += crates.between(-6., 6.);
    }
}

/// How far an item of `class`, turned so, reaches below and above its origin.
fn heights(world: &World, class: &str, rotation: glam::Quat) -> (f32, f32) {
    let label = pool_label(class);
    let template = crate::ai::spawn::templates(world, &label).first().copied();
    let own = template.and_then(|id| crate::entities::own_box(world, id, &world.entities[id]));
    let (center, half) = own.unwrap_or_default();
    let reach = glam::Mat3::from_quat(rotation).row(2).abs().dot(half);
    let middle = (rotation * center).z;
    (middle - reach, middle + reach)
}

fn count_nearby_items(world: &World, states: &[State], origin: Vec3, class: &str) -> i32 {
    let r2 = POTENTIAL_ITEM_RADIUS * POTENTIAL_ITEM_RADIUS;
    world
        .entities
        .iter()
        .enumerate()
        .filter(|(id, e)| {
            !states[*id].killed
                && e.class().eq_ignore_ascii_case(class)
                && states[*id].origin.distance_squared(origin) <= r2
        })
        .count() as i32
}

fn weapon_for_ammo(
    inv: &Inventory,
    weapons: &BTreeMap<String, Weapon>,
    ammo: &str,
) -> Option<(bool, i32)> {
    let mut found_max = 0;
    let mut owned = false;
    for w in weapons.values() {
        let max = if w.ammo_type.eq_ignore_ascii_case(ammo) {
            w.ammo_max
        } else if w.secondary_ammo_type.eq_ignore_ascii_case(ammo) {
            w.secondary_ammo_max
        } else {
            0
        };
        if max > 0 {
            found_max = found_max.max(max);
            if inv.owned.contains_key(&w.class) {
                owned = true;
            }
        }
    }
    (found_max > 0).then_some((owned, found_max))
}

fn choose_resupply(
    (world, states, skill): (&World, &[State], &Skill),
    (inv, weapons): (&Inventory, &BTreeMap<String, Weapon>),
    (own, master): (&ResupplyState, &ResupplyState),
    (origin, roll): (Vec3, f32),
) -> (Option<&'static str>, Option<&'static str>) {
    let modifier = skill.get("sk_dynamic_resupply_modifier", 1.0);
    let kit = skill.get("sk_healthkit", 25.0);
    let bat = skill.get("sk_battery", 15.0);

    let mut best_health = (0.0f32, None);
    for (i, class) in RESUPPLY_HEALTH_CLASSES.iter().enumerate() {
        let potential = count_nearby_items(world, states, origin, class) as f32;
        let current = if i == 0 {
            (inv.health + potential * kit) / 100.
        } else if !inv.suit {
            1.0
        } else {
            (inv.armor + potential * bat) / 100.
        };
        let desired = master.desired_health[i] * modifier;
        let delta = (desired - current).clamp(0., 1.);
        if delta > best_health.0 {
            best_health = (delta, Some(*class));
        }
    }

    let mut best_ammo = (0.0f32, None);
    for (i, spec) in RESUPPLY_AMMO.iter().enumerate() {
        let potential = count_nearby_items(world, states, origin, spec.class) as f32;
        let current = match weapon_for_ammo(inv, weapons, spec.ammo) {
            Some((owned, max)) if owned || i == DS_GRENADE_INDEX => {
                (inv.ammo(spec.ammo) as f32 + potential * spec.count as f32) / max as f32
            }
            _ => 1.0,
        };
        let desired = master.desired_ammo[i] * modifier;
        let delta = (desired - current).clamp(0., 1.);
        if delta > best_ammo.0 {
            best_ammo = (delta, Some(spec.class));
        }
    }

    if best_health.1.is_some() || best_ammo.1.is_some() {
        return (best_health.1, best_ammo.1);
    }
    if own.spawnflags & SF_DYNAMICRESUPPLY_ALWAYS_SPAWN == 0 {
        return (None, None);
    }

    let mut total_prob = 0.0f32;
    let mut cumulative = [-1.0f32; 10];
    for (i, spec) in RESUPPLY_AMMO.iter().enumerate() {
        let owned = weapon_for_ammo(inv, weapons, spec.ammo).is_some_and(|(o, _)| o);
        if owned && spec.full_prob > 0. && master.desired_ammo[i] != 0. {
            total_prob += spec.full_prob;
            cumulative[i] = total_prob;
        }
    }
    if total_prob == 0. {
        if master.spawnflags & SF_DYNAMICRESUPPLY_FALLBACK_TO_VIAL != 0 {
            return (Some("item_healthvial"), None);
        }
        return (None, Some(RESUPPLY_AMMO[0].class));
    }
    let choice = roll * total_prob;
    for (i, &limit) in cumulative.iter().enumerate() {
        if limit >= 0. && choice <= limit {
            return (None, Some(RESUPPLY_AMMO[i].class));
        }
    }
    (None, Some(RESUPPLY_AMMO[0].class))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapons_fixture() -> BTreeMap<String, Weapon> {
        let mut weapons = BTreeMap::new();
        weapons.insert(
            "weapon_pistol".into(),
            Weapon {
                class: "weapon_pistol".into(),
                ammo_type: "Pistol".into(),
                ammo_max: 150,
                magazine: 18,
                ..Weapon::default()
            },
        );
        weapons.insert(
            "weapon_smg1".into(),
            Weapon {
                class: "weapon_smg1".into(),
                ammo_type: "SMG1".into(),
                ammo_max: 225,
                secondary_ammo_type: "SMG1_Grenade".into(),
                secondary_ammo_max: 3,
                magazine: 45,
                ..Weapon::default()
            },
        );
        weapons.insert(
            "weapon_frag".into(),
            Weapon {
                class: "weapon_frag".into(),
                ammo_type: "Grenade".into(),
                ammo_max: 5,
                magazine: -1,
                ..Weapon::default()
            },
        );
        weapons
    }

    #[test]
    fn ammo_crate_opens_gives_ammo_toggles_bodygroup_and_closes() {
        use modkit_core::{
            animation::{Clip, ClipEvent, Rig},
            ModelInstance,
        };
        let weapons = weapons_fixture();
        let mut world = World {
            entities: vec![
                Entity {
                    properties: vec![
                        ("classname".into(), "item_ammo_crate".into()),
                        ("AmmoType".into(), "5".into()),
                        ("OnUsed".into(), "relay,Trigger,,0,-1".into()),
                    ],
                },
                Entity {
                    properties: vec![
                        ("classname".into(), "logic_relay".into()),
                        ("targetname".into(), "relay".into()),
                    ],
                },
            ],
            model_instances: vec![ModelInstance {
                background: false,
                entity: Some(0),
                model: "models/items/ammocrate_grenade.mdl".into(),
                skin: 0,
                body: 2,
                origin: Vec3::ZERO,
                angles: Vec3::ZERO,
                scale: 1.,
                kind: "item_ammo_crate".into(),
                solid: true,
                solid_mode: None,
            }],
            ..Default::default()
        };
        let key = world.model_instances[0].asset_key();
        world
            .model_body_parts
            .insert(key.clone(), vec![(1, 1), (2, 2)]);
        let mut rig = Rig::default();
        rig.clips.insert(
            "open".into(),
            Clip {
                events: vec![ClipEvent {
                    cycle: 0.5,
                    id: 1,
                    flags: 0,
                    name: "AE_AMMOCRATE_PICKUP_AMMO".into(),
                    options: String::new(),
                }],
                fps: 30.,
                looping: false,
                frames: vec![Default::default(); 30],
                layer: Default::default(),
            },
        );
        rig.clips.insert(
            "close".into(),
            Clip {
                events: Vec::new(),
                fps: 30.,
                looping: false,
                frames: vec![Default::default(); 15],
                layer: Default::default(),
            },
        );
        world.rigs.insert(key, rig);

        let mut scene = Scene::new(&world);
        let mut inv = Inventory::default();
        assert!(scene.use_ammo_crate(&world, 0));
        assert_eq!(scene.states[0].animation, "open");
        assert!(scene.sounds.iter().any(|s| s.name == "AmmoCrate.Open"));

        // Before AE_AMMOCRATE_PICKUP_AMMO (~0.48s), ammo has not been granted yet.
        scene.tick_crates(&world, &mut inv, &weapons);
        assert!(!inv.owned.contains_key("weapon_frag"));

        // Pass give_at: grants weapon_frag + 5 Grenade, hides bodygroup 1 (value 0).
        scene.sounds.clear();
        scene.tick(&world, Vec3::ZERO, 0.6);
        scene.tick_crates(&world, &mut inv, &weapons);
        assert!(inv.owned.contains_key("weapon_frag"));
        assert_eq!(inv.ammo("Grenade"), 5);
        assert_eq!(scene.bodies.get(&0), Some(&0));
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == "BaseCombatCharacter.AmmoPickup"));

        // After close delay (1.5s from open), switches to `close` then finishes to `idle`.
        scene.tick(&world, Vec3::ZERO, 1.0);
        scene.tick_crates(&world, &mut inv, &weapons);
        assert_eq!(scene.states[0].animation, "close");

        scene.sounds.clear();
        scene.tick(&world, Vec3::ZERO, 0.6);
        scene.tick_crates(&world, &mut inv, &weapons);
        assert_eq!(scene.states[0].animation, "idle");
        assert_eq!(scene.bodies.get(&0), Some(&2));
        assert!(scene.sounds.iter().any(|s| s.name == "AmmoCrate.Close"));
    }

    #[test]
    fn item_crate_and_dynamic_resupply_spawn_by_need_master_and_fallbacks() {
        let weapons = weapons_fixture();
        let world = World {
            entities: vec![
                Entity {
                    properties: vec![
                        ("classname".into(), "item_item_crate".into()),
                        ("ItemClass".into(), "item_dynamic_resupply".into()),
                        ("ItemCount".into(), "2".into()),
                        ("SpecificResupply".into(), "alt_master".into()),
                    ],
                },
                Entity {
                    properties: vec![
                        ("classname".into(), "item_dynamic_resupply".into()),
                        ("targetname".into(), "alt_master".into()),
                        (
                            "spawnflags".into(),
                            SF_DYNAMICRESUPPLY_ALTERNATE_MASTER.to_string(),
                        ),
                        ("DesiredHealth".into(), "1.0".into()),
                        ("DesiredAmmoSMG1".into(), "0.8".into()),
                    ],
                },
                Entity {
                    properties: vec![
                        ("classname".into(), "item_dynamic_resupply".into()),
                        (
                            "spawnflags".into(),
                            (SF_DYNAMICRESUPPLY_ALWAYS_SPAWN | SF_DYNAMICRESUPPLY_FALLBACK_TO_VIAL)
                                .to_string(),
                        ),
                        ("DesiredAmmoGrenade".into(), "0".into()),
                    ],
                },
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let mut inv = Inventory::default();
        inv.health = 25.;
        inv.owned.insert("weapon_smg1".into(), 45);

        // Breaking the item crate queues pending dynamic resupplies (index 0 has ALWAYS_SPAWN).
        scene.on_item_crate_break(&world, 0, usize::MAX);
        scene.tick_crates(&world, &mut inv, &weapons);
        assert!(scene
            .crates
            .spawns
            .iter()
            .any(|s| s.class == "item_healthkit"));
        assert!(scene
            .crates
            .spawns
            .iter()
            .any(|s| s.class == "item_ammo_smg1"));

        // The first of a crate always gives something, also to a player who needs nothing.
        scene.crates.spawns.clear();
        inv.health = 100.;
        inv.set_ammo("SMG1", 225);
        inv.set_ammo("SMG1_Grenade", 3);
        inv.set_ammo("Grenade", 5);
        scene.on_item_crate_break(&world, 0, usize::MAX);
        scene.tick_crates(&world, &mut inv, &weapons);
        assert_eq!(scene.crates.spawns.len(), 1);

        // CalculateType on a full player with no owned weapons + FALLBACK_TO_VIAL -> healthvial.
        scene.crates.spawns.clear();
        inv.health = 100.;
        inv.owned.clear();
        assert!(scene.resupply_input(2, "calculatetype"));
        scene.tick_crates(&world, &mut inv, &weapons);
        assert_eq!(scene.crates.spawns.len(), 1);
        assert_eq!(scene.crates.spawns[0].class, "item_healthvial");
    }

    #[test]
    fn a_placed_resupply_waits_until_the_player_can_see_its_place() {
        let entity = |keys: &[(&str, &str)]| Entity {
            properties: (keys.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let mut world = World {
            entities: vec![entity(&[
                ("classname", "item_dynamic_resupply"),
                ("spawnflags", "4"),
            ])],
            ..Default::default()
        };
        append_pool(&mut world);
        // The two kinds of health, the ten of ammunition and the vial.
        assert_eq!(world.entities.len(), 1 + 13);
        let mut scene = Scene::new(&world);
        let mut inv = Inventory::default();
        inv.health = 30.;
        let weapons = weapons_fixture();
        scene.look_targets.set_pvs(Default::default(), 1.);
        for _ in 0..200 {
            scene.tick(&world, Vec3::ZERO, 0.015);
            scene.tick_crates(&world, &mut inv, &weapons);
        }
        assert!(scene.crates.spawns.is_empty() && !scene.states[0].killed);
        scene.look_targets.set_pvs([0].into(), 1.);
        // It looks once a second.
        for _ in 0..67 {
            scene.tick(&world, Vec3::ZERO, 0.015);
            scene.tick_crates(&world, &mut inv, &weapons);
        }
        assert_eq!(scene.crates.spawns[0].class, "item_healthkit");
        assert!(scene.states[0].killed);
    }

    #[test]
    fn an_item_out_of_a_crate_is_taken_half_a_second_later() {
        let mut world = World::default();
        let mut scene = Scene::new(&world);
        let item = Entity {
            properties: vec![("classname".into(), "item_healthvial".into())],
        };
        let id = scene.spawn_entity(&mut world, item);
        scene.settle_item(id);
        let mut inv = Inventory::default();
        for (tick, taken) in [(20, false), (20, true)] {
            for _ in 0..tick {
                scene.tick(&world, Vec3::ZERO, 0.015);
                scene.tick_crates(&world, &mut inv, &Default::default());
            }
            assert_eq!(scene.states[id].enabled, taken);
        }
    }
}
