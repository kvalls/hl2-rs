//! Wall-mounted health and suit chargers (`item_healthcharger` / `CNewWallHealth` in Source SDK
//! `game/server/hl2/item_healthkit.cpp`, `item_suitcharger` / `CNewRecharge` in
//! `game/server/hl2/func_recharge.cpp`). By @OrbitalMan (PR #5, 8c1311d6). No map of the campaign has
//! the brushes `func_healthcharger` and `func_recharge`.

use crate::{
    entities::{Scene, State},
    gameplay::Inventory,
    skill::Skill,
    sounds::SoundRequest,
};
use glam::Vec3;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

const SF_CITADEL_RECHARGER: u32 = 0x2000;
const SF_KLEINER_RECHARGER: u32 = 0x4000;
const CHARGE_RATE: f64 = 0.25;
const CHARGE_INTERVAL: f64 = 0.1;
const DENY_SOUND_DELAY: f64 = 0.62;
const LOOP_SOUND_DELAY: f64 = 0.56;
const FL_STEP: f32 = 1.0 / 7.0;

/// Everything the chargers play, for the map's sound preload.
pub const SOUNDS: [&str; 6] = [
    "WallHealth.Deny",
    "WallHealth.Start",
    "WallHealth.LoopingContinueCharge",
    "SuitRecharge.Deny",
    "SuitRecharge.Start",
    "SuitRecharge.ChargingLoop",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargerKind {
    Health,
    Suit { citadel: bool, kleiner: bool },
}

#[derive(Clone, Debug)]
struct ChargerState {
    kind: ChargerKind,
    max_juice: f32,
    juice: i32,
    fl_juice: f32,
    citadel_max_armor: i32,
    on: u8,
    empty_state: bool,
    use_caps_impulse: bool,
    next_charge: f64,
    sound_time: f64,
    off_at: Option<f64>,
    pristine: bool,
}

impl ChargerState {
    fn from_entity(e: &Entity, skill: &Skill) -> Option<Self> {
        let flags = e
            .get("spawnflags")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(0);
        let kind = match e.class() {
            "item_healthcharger" => ChargerKind::Health,
            "item_suitcharger" => ChargerKind::Suit {
                citadel: flags & SF_CITADEL_RECHARGER != 0,
                kleiner: flags & SF_KLEINER_RECHARGER != 0,
            },
            _ => return None,
        };
        let mut s = Self {
            kind,
            max_juice: 0.,
            juice: 0,
            fl_juice: 0.,
            citadel_max_armor: 200,
            on: 0,
            empty_state: false,
            use_caps_impulse: false,
            next_charge: -1.,
            sound_time: -1.,
            off_at: None,
            pristine: true,
        };
        s.apply_skill(skill);
        Some(s)
    }

    fn apply_skill(&mut self, skill: &Skill) {
        self.max_juice = match self.kind {
            ChargerKind::Health => skill.get("sk_healthcharger", 50.),
            ChargerKind::Suit { kleiner: true, .. } => 25.,
            ChargerKind::Suit { citadel: true, .. } => skill.get("sk_suitcharger_citadel", 500.),
            ChargerKind::Suit { .. } => skill.get("sk_suitcharger", 75.),
        }
        .max(0.);
        self.citadel_max_armor = skill.get("sk_suitcharger_citadel_maxarmor", 200.).max(0.) as i32;
        self.juice = self.max_juice as i32;
        self.fl_juice = self.max_juice;
    }

    fn deny_sound(&self) -> &'static str {
        match self.kind {
            ChargerKind::Health => "WallHealth.Deny",
            ChargerKind::Suit { .. } => "SuitRecharge.Deny",
        }
    }

    fn start_sound(&self) -> &'static str {
        match self.kind {
            ChargerKind::Health => "WallHealth.Start",
            ChargerKind::Suit { .. } => "SuitRecharge.Start",
        }
    }

    fn advance_sound(
        &mut self,
        sounds: &mut Vec<SoundRequest>,
        id: usize,
        origin: Vec3,
        time: f64,
    ) -> bool {
        if self.on == 0 {
            self.on = 1;
            emit_sound(sounds, id, origin, self.start_sound());
            self.sound_time = time + LOOP_SOUND_DELAY;
            true
        } else {
            if self.on == 1 && self.sound_time <= time {
                self.on = 2;
                emit_sound(sounds, id, origin, self.loop_sound());
            }
            false
        }
    }

    fn loop_sound(&self) -> &'static str {
        match self.kind {
            ChargerKind::Health => "WallHealth.LoopingContinueCharge",
            ChargerKind::Suit { .. } => "SuitRecharge.ChargingLoop",
        }
    }
}

#[derive(Default)]
pub struct Chargers {
    items: BTreeMap<usize, ChargerState>,
    /// The host reads skill.cfg after the map's entities were made: the first tick takes it.
    sized: bool,
}

impl Chargers {
    pub(crate) fn spawn_one(
        &mut self,
        world: &World,
        id: usize,
        skill: &Skill,
        states: &mut [State],
    ) -> bool {
        let Some(e) = world.entities.get(id) else {
            return false;
        };
        let Some(state) = ChargerState::from_entity(e, skill) else {
            return false;
        };
        let is_suit_full = matches!(state.kind, ChargerKind::Suit { .. }) && state.juice > 0;
        self.items.insert(id, state);
        if let Some(s) = states.get_mut(id) {
            s.animation = "idle".into();
            s.animation_time_override = Some(0.);
        }
        is_suit_full
    }

    pub fn refresh_skill(&mut self, world: &World, skill: &Skill) {
        for (&id, item) in &mut self.items {
            if item.pristine && world.entities.get(id).is_some() {
                item.apply_skill(skill);
            }
        }
    }

    pub fn is_charger(&self, id: usize) -> bool {
        self.items.contains_key(&id)
    }

    pub fn any(&self) -> bool {
        !self.items.is_empty()
    }
}

fn clip_duration(world: &World, id: usize, sequence: &str) -> f32 {
    world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .and_then(|i| world.rigs.get(&i.asset_key()))
        .and_then(|rig| rig.clips.get(sequence))
        .map_or(1., |clip| clip.duration().max(0.015))
}

fn set_charger_cycle(world: &World, states: &mut [State], id: usize, cycle: f32) {
    let Some(state) = states.get_mut(id) else {
        return;
    };
    let duration = clip_duration(world, id, &state.animation);
    state.animation_time_override = Some(cycle.clamp(0., 1.) * duration);
}

fn emit_sound(sounds: &mut Vec<SoundRequest>, id: usize, origin: Vec3, name: &str) {
    sounds.push(SoundRequest {
        origin: Some(origin),
        emitter: Some(id as u64),
        ..name.into()
    });
}

fn stop_sound(sounds: &mut Vec<SoundRequest>, id: usize, name: &str) {
    sounds.push(SoundRequest {
        emitter: Some(id as u64),
        stop: true,
        ..name.into()
    });
}

impl Scene {
    pub(crate) fn spawn_chargers(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            if self
                .chargers
                .spawn_one(world, id, &self.skill, &mut self.states)
            {
                self.fire(id, "OnFull", id);
            }
        }
    }

    pub fn is_charger(&self, id: usize) -> bool {
        self.chargers.is_charger(id)
    }

    /// Dispatches a player `+USE` press (`pressed = true`) or hold (`pressed = false`) on a wall
    /// charger. Returns `false` if continuous use was downgraded to `FCAP_IMPULSE_USE` (at cap).
    pub fn use_charger(
        &mut self,
        world: &World,
        id: usize,
        inv: &mut Inventory,
        pressed: bool,
    ) -> bool {
        let Some(charger) = self.chargers.items.get_mut(&id) else {
            return false;
        };
        if self.states[id].killed || !self.states[id].enabled {
            return false;
        }
        if !pressed && charger.use_caps_impulse {
            return false;
        }
        charger.use_caps_impulse = false;
        charger.pristine = false;
        match charger.kind {
            ChargerKind::Health => self.use_health_charger(world, id, inv),
            ChargerKind::Suit { citadel, .. } => self.use_suit_charger(world, id, inv, citadel),
        }
        true
    }

    fn use_health_charger(&mut self, world: &World, id: usize, inv: &mut Inventory) {
        let time = self.time;
        let origin = self.states[id].origin;
        let mut turn_off = false;
        let mut step_empty = false;
        let mut set_impulse = false;
        {
            let c = self.chargers.items.get_mut(&id).expect("charger");
            if c.on > 0 && c.max_juice > 0. {
                c.fl_juice = (c.fl_juice - FL_STEP).max(0.);
                let cycle = 1. - c.fl_juice / c.max_juice;
                set_charger_cycle(world, &mut self.states, id, cycle);
            }
            if c.juice <= 0 {
                step_empty = true;
                c.empty_state = true;
                turn_off = true;
                if c.sound_time <= time {
                    c.sound_time = time + DENY_SOUND_DELAY;
                    emit_sound(&mut self.sounds, id, origin, c.deny_sound());
                }
            } else if inv.health >= 100. {
                c.use_caps_impulse = true;
                set_impulse = true;
                emit_sound(&mut self.sounds, id, origin, c.deny_sound());
            } else {
                c.off_at = Some(time + CHARGE_RATE);
            }
        }
        if step_empty {
            self.states[id].animation = "emptyclick".into();
            self.states[id].animation_time_override = None;
            self.states[id].animation_started = time;
        }
        if turn_off {
            self.charger_off(world, id);
        }
        if step_empty || set_impulse {
            return;
        }
        let Some(c) = self.chargers.items.get_mut(&id) else {
            return;
        };
        if c.next_charge >= time {
            return;
        }
        let fire_use = c.advance_sound(&mut self.sounds, id, origin, time);
        if inv.health < 100. {
            inv.health = (inv.health + 1.).min(100.);
            c.juice = (c.juice - 1).max(0);
        }
        let remaining = if c.max_juice > 0. {
            c.juice as f32 / c.max_juice
        } else {
            0.
        };
        c.next_charge = time + CHARGE_INTERVAL;
        if fire_use {
            self.fire(id, "OnPlayerUse", usize::MAX);
        }
        self.fire_value(id, "OutRemainingHealth", remaining, usize::MAX);
    }

    fn use_suit_charger(&mut self, world: &World, id: usize, inv: &mut Inventory, citadel: bool) {
        let time = self.time;
        let origin = self.states[id].origin;
        let mut step_empty = false;
        let mut denied = false;
        let max_armor;
        let inc;
        {
            let c = self.chargers.items.get_mut(&id).expect("charger");
            if c.on > 0 {
                let charges = if citadel { 10. } else { 1. };
                c.fl_juice = (c.fl_juice - charges * FL_STEP).max(0.);
                let cycle = 1. - c.fl_juice / (c.max_juice + 0.1);
                set_charger_cycle(world, &mut self.states, id, cycle);
            }
            if !inv.suit || c.juice <= 0 {
                step_empty = inv.suit && c.juice <= 0;
                if step_empty {
                    c.empty_state = true;
                }
                denied = true;
                if c.sound_time <= time {
                    c.sound_time = time + DENY_SOUND_DELAY;
                    emit_sound(&mut self.sounds, id, origin, c.deny_sound());
                }
            }
            max_armor = if citadel {
                c.citadel_max_armor as f32
            } else {
                100.
            };
            inc = if citadel { 10 } else { 1 };
            if !denied && citadel && inv.health < 100. && c.next_charge < time {
                inv.health = (inv.health + 5.).min(100.);
            }
            if !denied && inv.armor >= max_armor && (!citadel || inv.health >= 100.) {
                c.use_caps_impulse = true;
                denied = true;
                emit_sound(&mut self.sounds, id, origin, c.deny_sound());
            } else if !denied {
                c.off_at = Some(time + CHARGE_RATE);
            }
        }
        if step_empty {
            self.states[id].animation = "emptyclick".into();
            self.states[id].animation_time_override = None;
            self.states[id].animation_started = time;
            self.charger_off(world, id);
        }
        if denied {
            return;
        }
        let Some(c) = self.chargers.items.get_mut(&id) else {
            return;
        };
        if c.next_charge >= time {
            return;
        }
        let fire_use = c.advance_sound(&mut self.sounds, id, origin, time);
        let mut fire_half = false;
        let mut fire_empty = false;
        if inv.armor < max_armor {
            let new_juice = (c.juice - inc).max(0);
            let half = (c.max_juice * 0.5) as i32;
            if new_juice < c.juice {
                fire_half = new_juice <= half && c.juice > half;
                fire_empty = new_juice <= 0;
            }
            c.juice = new_juice;
            inv.armor = (inv.armor + inc as f32).min(max_armor);
        }
        let remaining = if c.max_juice > 0. {
            c.juice as f32 / c.max_juice
        } else {
            0.
        };
        c.next_charge = time + CHARGE_INTERVAL;
        if fire_use {
            self.fire(id, "OnPlayerUse", usize::MAX);
        }
        if fire_half {
            self.fire(id, "OnHalfEmpty", id);
        }
        if fire_empty {
            self.fire(id, "OnEmpty", id);
        }
        self.fire_value(id, "OutRemainingCharge", remaining, usize::MAX);
    }

    fn charger_off(&mut self, world: &World, id: usize) {
        let Some(c) = self.chargers.items.get_mut(&id) else {
            return;
        };
        c.off_at = None;
        if c.on > 1 {
            stop_sound(&mut self.sounds, id, c.loop_sound());
        }
        if c.empty_state {
            set_charger_cycle(world, &mut self.states, id, 1.0);
        }
        c.on = 0;
        c.fl_juice = c.juice as f32;
    }

    pub(crate) fn tick_chargers(&mut self, world: &World) {
        if self.chargers.items.is_empty() {
            return;
        }
        if !std::mem::replace(&mut self.chargers.sized, true) {
            self.chargers.refresh_skill(world, &self.skill);
        }
        let due: Vec<usize> = self
            .chargers
            .items
            .iter()
            .filter_map(|(&id, c)| c.off_at.is_some_and(|t| t <= self.time).then_some(id))
            .collect();
        for id in due {
            self.charger_off(world, id);
        }
    }

    pub(crate) fn charger_input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        value: f32,
    ) -> bool {
        let Some(c) = self.chargers.items.get_mut(&id) else {
            return false;
        };
        if !matches!(c.kind, ChargerKind::Suit { .. }) {
            return false;
        }
        let origin = self.states[id].origin;
        match input {
            "recharge" => {
                c.pristine = false;
                emit_sound(&mut self.sounds, id, origin, c.start_sound());
                let max_i = c.max_juice as i32;
                let became_full = c.juice != max_i;
                c.juice = max_i;
                c.fl_juice = c.max_juice;
                c.empty_state = false;
                c.on = 0;
                c.off_at = None;
                self.states[id].animation = "idle".into();
                set_charger_cycle(world, &mut self.states, id, 0.);
                if became_full {
                    self.fire(id, "OnFull", id);
                }
                true
            }
            "setcharge" => {
                c.pristine = false;
                let max_f = value.max(0.);
                c.max_juice = max_f;
                c.juice = max_f as i32;
                c.fl_juice = max_f;
                c.empty_state = false;
                self.states[id].animation = "idle".into();
                set_charger_cycle(world, &mut self.states, id, 0.);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn charger_world(class: &str, spawnflags: u32, extra: &[(&str, &str)]) -> World {
        let mut props = vec![
            ("classname".into(), class.into()),
            ("spawnflags".into(), spawnflags.to_string()),
        ];
        for (k, v) in extra {
            props.push(((*k).into(), (*v).into()));
        }
        World {
            entities: vec![
                Entity { properties: props },
                Entity {
                    properties: vec![
                        ("classname".into(), "logic_relay".into()),
                        ("targetname".into(), "out_target".into()),
                    ],
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn health_charger_heals_plays_loop_tracks_cycle_and_denies_when_full_or_empty() {
        let world = charger_world(
            "item_healthcharger",
            0,
            &[
                ("OnPlayerUse", "out_target,Trigger,,0,-1"),
                ("OutRemainingHealth", "out_target,SetValue,,0,-1"),
            ],
        );
        let mut scene = Scene::new(&world);
        scene.skill = Skill::parse("sk_healthcharger 50", 2);
        scene.chargers.refresh_skill(&world, &scene.skill);
        let mut inv = Inventory::default();
        inv.health = 97.;

        assert!(scene.use_charger(&world, 0, &mut inv, true));
        assert_eq!(inv.health, 98.);
        assert!(scene.sounds.iter().any(|s| s.name == "WallHealth.Start"));
        assert_eq!(scene.chargers.items[&0].juice, 49);

        // Next tick within CHARGE_INTERVAL (0.1 s) respects cooldown.
        scene.sounds.clear();
        scene.tick(&world, Vec3::ZERO, 0.05);
        assert!(scene.use_charger(&world, 0, &mut inv, false));
        assert_eq!(inv.health, 98.);

        // Step past 0.1s x2 to reach 100 health; then next charge attempt at full health
        // sets FCAP_IMPULSE_USE and denies.
        scene.tick(&world, Vec3::ZERO, 0.1);
        assert!(scene.use_charger(&world, 0, &mut inv, false));
        assert_eq!(inv.health, 99.);
        scene.tick(&world, Vec3::ZERO, 0.11);
        assert!(scene.use_charger(&world, 0, &mut inv, false));
        assert_eq!(inv.health, 100.);
        scene.tick(&world, Vec3::ZERO, 0.6);
        assert!(scene.use_charger(&world, 0, &mut inv, false));
        assert!(!scene.use_charger(&world, 0, &mut inv, false));
        assert!(scene.sounds.iter().any(|s| s.name == "WallHealth.Deny"));
        assert!(scene.animation_time(0) > 0.);

        // After CHARGE_RATE without use, Off() stops loop sound if playing and resets `on`.
        inv.health = 50.;
        scene.sounds.clear();
        assert!(scene.use_charger(&world, 0, &mut inv, true));
        for _ in 0..8 {
            scene.tick(&world, Vec3::ZERO, 0.1);
            scene.use_charger(&world, 0, &mut inv, false);
        }
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == "WallHealth.LoopingContinueCharge" && !s.stop));
        scene.sounds.clear();
        scene.tick(&world, Vec3::ZERO, 0.3);
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == "WallHealth.LoopingContinueCharge" && s.stop));
    }

    #[test]
    fn suit_charger_handles_suit_requirement_kleiner_citadel_outputs_and_inputs() {
        let world = charger_world(
            "item_suitcharger",
            SF_CITADEL_RECHARGER,
            &[
                ("OnFull", "out_target,Enable,,0,-1"),
                ("OnHalfEmpty", "out_target,Disable,,0,-1"),
                ("OnEmpty", "out_target,Kill,,0,-1"),
            ],
        );
        let mut scene = Scene::new(&world);
        scene.skill = Skill::parse(
            "sk_suitcharger 75\nsk_suitcharger_citadel 40\nsk_suitcharger_citadel_maxarmor 200",
            2,
        );
        scene.chargers.refresh_skill(&world, &scene.skill);
        let mut inv = Inventory::default();
        inv.suit = false;
        inv.health = 80.;
        inv.armor = 0.;

        // Without suit -> denied, no armor/health added.
        assert!(scene.use_charger(&world, 0, &mut inv, true));
        assert!(scene.sounds.iter().any(|s| s.name == "SuitRecharge.Deny"));
        assert_eq!(inv.armor, 0.);

        // With suit, citadel drains 10 armor + 5 health per interval, firing OnHalfEmpty and OnEmpty.
        inv.suit = true;
        for _ in 0..4 {
            scene.tick(&world, Vec3::ZERO, 0.15);
            scene.use_charger(&world, 0, &mut inv, false);
        }
        assert_eq!(inv.armor, 40.);
        assert_eq!(inv.health, 100.);
        assert_eq!(scene.chargers.items[&0].juice, 0);

        // Next use at empty switches to emptyclick + SuitRecharge.Deny.
        scene.sounds.clear();
        scene.tick(&world, Vec3::ZERO, 0.7);
        assert!(scene.use_charger(&world, 0, &mut inv, true));
        assert_eq!(scene.states[0].animation, "emptyclick");
        assert!(scene.sounds.iter().any(|s| s.name == "SuitRecharge.Deny"));

        // Recharge input restores full pool and resets idle gauge.
        assert!(scene.charger_input(&world, 0, "recharge", 0.));
        assert_eq!(scene.chargers.items[&0].juice, 40);
        assert_eq!(scene.states[0].animation, "idle");
        assert_eq!(scene.states[0].animation_time_override, Some(0.));

        // Kleiner flag caps max_juice at 25 regardless of skill.cfg.
        let kleiner = charger_world("item_suitcharger", SF_KLEINER_RECHARGER, &[]);
        let mut kleiner_scene = Scene::new(&kleiner);
        kleiner_scene.skill = Skill::parse("sk_suitcharger 75", 2);
        kleiner_scene
            .chargers
            .refresh_skill(&kleiner, &kleiner_scene.skill);
        assert_eq!(kleiner_scene.chargers.items[&0].max_juice, 25.);
    }
}
