//! Per-entity trigger touches (SDK triggers.cpp CBaseTrigger::StartTouch/EndTouch).
//!
//! A trigger keeps the entities touching it. OnStartTouch fires for every entity that starts
//! touching and passes the trigger's filters, OnStartTouchAll when the list goes from empty
//! to one; OnEndTouch fires for every entity that leaves or is removed, OnEndTouchAll when
//! the list empties. A disabled trigger ends the touches it holds (EndTouch fires even
//! while disabled: the SDK's commented-out check), while a removed trigger frees its touch
//! links without its own outputs (physics_main_shared.cpp PhysicsRemoveTouchedList).
//! NPCs and VPhysics objects refresh their touches only when they move (PhysicsTouchTriggers
//! after a step), the player every tick; a trigger that becomes active (the map's start,
//! Enable) touches everything inside it at once (PostClientActive, Enable).

mod solids;
pub(crate) use solids::own_box;

use super::{number, Scene, PLAYER};
use crate::npc_makers::is_npc_class;
use glam::Vec3;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// The NPCs and VPhysics objects that may touch triggers, gathered once per tick on the
/// first trigger that accepts them (the lists keep their capacity between ticks).
#[derive(Clone, Debug, Default)]
pub(super) struct Candidates {
    fresh: bool,
    npcs: Vec<usize>,
    objects: Vec<usize>,
    /// Each object's own box (center and half size in its frame), made once.
    boxes: BTreeMap<usize, Option<(Vec3, Vec3)>>,
    /// Other solids that moved, gathered when a trigger that takes everything asks.
    solids: Vec<usize>,
    solids_fresh: bool,
}

/// Entity classes that move with VPhysics (MOVETYPE_VPHYSICS) for trigger touches.
fn is_vphysics_class(class: &str) -> bool {
    class.starts_with("prop_physics")
        || class.starts_with("weapon_")
        || class.starts_with("item_")
        || matches!(
            class,
            "physics_prop"
                | "func_physbox"
                | "func_physbox_multiplayer"
                | "prop_ragdoll"
                | crate::vehicles::AIRBOAT
                | crate::vehicles::JEEP
                | crate::apc::CLASS
        )
}

/// PassesTriggerFilters' spawnflags (clients 1, NPCs 2, physics objects 8, everything 0x40)
/// and filtername, for trigger_once and trigger_multiple; other classes touch the player.
struct Rules<'a> {
    clients: bool,
    npcs: bool,
    objects: bool,
    solids: bool,
    /// Combine balls, for the triggers that tell of a touch and those that dissolve.
    balls: bool,
    filter: Option<&'a str>,
}

pub(super) struct TouchDelta {
    pub(super) activator: Option<usize>,
    pub(super) entered: Vec<usize>,
    pub(super) left: Vec<usize>,
}

fn rules(e: &Entity) -> Rules<'_> {
    let gated = matches!(
        e.class(),
        "trigger_once"
            | "trigger_multiple"
            | "trigger_push"
            | "trigger_teleport"
            | "trigger_gravity"
            | "trigger_remove"
            | "trigger_weapon_strip"
            | "trigger_waterydeath"
            | "trigger_look"
            | "trigger_vphysics_motion"
            | "trigger_physics_trap"
    );
    let flags = number(e, "spawnflags", 1.) as u32;
    Rules {
        clients: !gated || flags & (1 | 0x40) != 0,
        npcs: gated && flags & (2 | 0x40) != 0,
        objects: gated && flags & (8 | 0x40) != 0,
        solids: gated && flags & 0x40 != 0,
        balls: flags & (8 | 0x40) != 0
            && matches!(
                e.class(),
                "trigger_once" | "trigger_multiple" | "trigger_physics_trap"
            ),
        filter: gated
            .then(|| e.get("filtername").map(str::trim).filter(|f| !f.is_empty()))
            .flatten(),
    }
}

impl Scene {
    /// One trigger's tick: its touches, then OnTrigger (trigger_once and trigger_multiple,
    /// once per `wait`), trigger_hurt's touchers and the touch-driven level change.
    pub(super) fn tick_trigger(&mut self, world: &World, id: usize) {
        let e = self.ent(world, id);
        let was_touched = !self.states[id].touchers.is_empty();
        let enabled = self.states[id].enabled;
        let delta = self.update_touches(world, id);
        let gated = matches!(
            e.class(),
            "trigger_once" | "trigger_multiple" | "trigger_weapon_strip"
        );
        let due = self.time - self.states[id].last_trigger >= number(e, "wait", 0.2) as f64;
        if let Some(activator) = delta.activator.filter(|_| gated && due) {
            self.fire(id, "OnTrigger", activator);
            self.states[id].last_trigger = self.time;
            if e.class() == "trigger_once" {
                // SUB_Remove: a removed trigger frees its touches without its own outputs, and
                // no Enable brings it back.
                self.states[id].enabled = false;
                self.states[id].killed = true;
                self.states[id].touchers.clear();
            }
        }
        if enabled && e.class() == "trigger_hurt" {
            self.trigger_radiation_range(world, id);
            // Every touching player/NPC, before the trigger filters (Touch).
            self.refresh_candidates(world);
            let mut touching: Vec<usize> = self
                .touch_candidates
                .npcs
                .iter()
                .copied()
                .filter(|&n| {
                    !self.states[n].killed && self.player_inside(world, id, self.states[n].origin)
                })
                .collect();
            if self.player_inside(world, id, self.player_feet) {
                touching.insert(0, PLAYER);
            }
            self.trigger_hurt(world, id, touching);
        }
        match e.class() {
            "trigger_weapon_strip" => {
                self.trigger_weapon_strip(world, id, &delta.entered, &delta.left)
            }
            "trigger_look" => self.trigger_look(world, id),
            "trigger_playermovement" => self.trigger_playermovement(world, id),
            "trigger_waterydeath" => {
                // Also when it was just turned off: the leeches fall silent.
                self.trigger_waterydeath(world, id)
            }
            _ if enabled && !self.states[id].touchers.is_empty() => match e.class() {
                "trigger_push" => self.trigger_push(world, id),
                "trigger_teleport" => self.trigger_teleport(world, id),
                "trigger_gravity" => self.trigger_gravity(world, id),
                "trigger_remove" => self.trigger_remove(id),
                "trigger_vphysics_motion" => self.trigger_motion(world, id, &delta.entered),
                "trigger_physics_trap" => self.trigger_physics_trap(world, &delta.entered),
                _ => {}
            },
            _ => {}
        }
        // SF_CHANGELEVEL_NOTOUCH (0x2) leaves the ChangeLevel input available, but must not
        // change maps when the player overlaps the brush.
        if delta.activator.is_some()
            && !was_touched
            && e.class() == "trigger_changelevel"
            && number(e, "spawnflags", 0.) as u32 & 2 == 0
        {
            self.send(id, "ChangeLevel", "");
        }
    }

    /// CBaseTrigger::IsTouching the player.
    pub(crate) fn player_touches(&self, trigger: usize) -> bool {
        let state = self.states.get(trigger).filter(|s| !s.killed);
        state.is_some_and(|s| s.touchers.contains(&PLAYER))
    }

    fn refresh_candidates(&mut self, world: &World) {
        if self.touch_candidates.fresh {
            return;
        }
        let mut candidates = std::mem::take(&mut self.touch_candidates);
        candidates.npcs.clear();
        candidates.objects.clear();
        for n in 0..self.states.len() {
            let class = self.ent(world, n).class();
            if is_npc_class(class) {
                if crate::bullseyes::sets_off_no_trigger(self.ent(world, n)) {
                    continue;
                }
                candidates.npcs.push(n);
            } else if is_vphysics_class(class) {
                candidates.objects.push(n);
                let own = || solids::own_box(world, n, self.ent(world, n));
                candidates.boxes.entry(n).or_insert_with(own);
            }
        }
        candidates.fresh = true;
        self.touch_candidates = candidates;
    }

    /// After the trigger pass: every entity's origin, to tell next tick who moved.
    pub(super) fn remember_touch_origins(&mut self) {
        self.touch_candidates.fresh = false;
        self.touch_candidates.solids_fresh = false;
        self.touch_origins.clear();
        self.touch_origins
            .extend(self.states.iter().map(|state| state.origin));
    }

    /// An NPC or object that has not moved since the last trigger pass: its touches are not
    /// re-tested (the player's are, every tick).
    pub(super) fn resting(&self, other: usize) -> bool {
        other != PLAYER
            && self
                .states
                .get(other)
                .is_some_and(|s| self.touch_origins.get(other) == Some(&s.origin))
    }

    /// Whether an entity is in the map to be touched: also one that only its render mode or
    /// alpha hides, like the falling debris of ep1_citadel_00 that breaks the ledge.
    pub(super) fn stands(&self, world: &World, n: usize) -> bool {
        let state = &self.states[n];
        state.visible
            || state.enabled && super::inputs::hidden_by_render(self, n, self.ent(world, n))
    }

    /// Whether `other` still overlaps trigger `id`: the player's hull at the feet, an NPC's
    /// hull at its origin, the box around a VPhysics object or another solid.
    fn still_touching(&self, world: &World, id: usize, other: usize) -> bool {
        if other == PLAYER {
            return self.player_inside(world, id, self.player_feet);
        }
        let Some(state) = self.states.get(other) else {
            return self.ball_touches(world, id, other);
        };
        if state.killed || !self.stands(world, other) {
            return false;
        }
        let class = self.ent(world, other).class();
        if is_vphysics_class(class) {
            self.object_touches(world, id, other)
        } else if is_npc_class(class) {
            self.player_inside(world, id, state.origin)
        } else {
            self.solid_touches(world, id, other)
        }
    }

    /// One trigger's touches this tick. Returns the OnTrigger activator: the player (its
    /// touches are tested every tick) first, else the longest-touching NPC or object that
    /// moved or entered this tick (CTriggerMultiple::MultiTouch runs from Touch, which an
    /// NPC's or object's PhysicsTouchTriggers calls only when it moves: d1_trainstation_05's
    /// NPC-only gate trigger opens its gate once natively, not every `wait`).
    pub(super) fn update_touches(&mut self, world: &World, id: usize) -> TouchDelta {
        let enabled = self.states[id].enabled;
        let armed = self.states[id].touch_armed;
        let held = std::mem::take(&mut self.states[id].touchers);
        let mut left = Vec::new();
        for &other in &held {
            let alive = other == PLAYER || self.states.get(other).is_some_and(|s| !s.killed);
            let kept = alive && armed && self.resting(other);
            if !(enabled && (kept || self.still_touching(world, id, other))) {
                left.push(other);
            }
        }
        let mut touchers = held;
        touchers.retain(|other| !left.contains(other));
        self.states[id].touchers = touchers;
        for &other in &left {
            self.fire(id, "OnEndTouch", other);
        }
        if let Some(&last) = left.last().filter(|_| self.states[id].touchers.is_empty()) {
            self.fire(id, "OnEndTouchAll", last);
        }
        if !enabled {
            self.states[id].touch_armed = false;
            return TouchDelta {
                activator: None,
                entered: Vec::new(),
                left,
            };
        }
        let e = self.ent(world, id);
        let rules = rules(e);
        if rules.npcs || rules.objects {
            self.refresh_candidates(world);
        }
        if rules.solids && armed && !self.touch_candidates.solids_fresh {
            let mut solids = std::mem::take(&mut self.touch_candidates.solids);
            self.list_solids(world, true, &mut solids);
            self.touch_candidates.solids = solids;
            self.touch_candidates.solids_fresh = true;
        }
        let entered = self.entering(world, id, armed, &rules);
        for &other in &entered {
            self.states[id].touchers.push(other);
            self.fire(id, "OnStartTouch", other);
            if self.states[id].touchers.len() == 1 {
                self.diagnostics.trigger_entries += 1;
                self.fire(id, "OnStartTouchAll", other);
            }
        }
        self.states[id].touch_armed = true;
        let touchers = &self.states[id].touchers;
        let activator = touchers.contains(&PLAYER).then_some(PLAYER).or_else(|| {
            touchers
                .iter()
                .copied()
                .find(|&other| entered.contains(&other) || !self.resting(other))
        });
        TouchDelta {
            activator,
            entered,
            left,
        }
    }

    /// Entities that start touching trigger `id` this tick and pass its filters; once
    /// `armed`, only NPCs and objects that moved.
    fn entering(&self, world: &World, id: usize, armed: bool, rules: &Rules) -> Vec<usize> {
        let held = &self.states[id].touchers;
        // Already touching first, then overlap, then filter entity.
        let starts = |other: usize, overlaps: &dyn Fn() -> bool| {
            !held.contains(&other)
                && overlaps()
                && rules
                    .filter
                    .is_none_or(|f| self.passes_filter(world, f, other))
        };
        let mut entering = Vec::new();
        if rules.clients && starts(PLAYER, &|| self.player_inside(world, id, self.player_feet)) {
            entering.push(PLAYER);
        }
        let alive = |n: usize| {
            !self.states[n].killed && self.stands(world, n) && !(armed && self.resting(n))
        };
        let origin = |n: usize| self.states[n].origin;
        let candidates = &self.touch_candidates;
        if rules.npcs {
            for &n in &candidates.npcs {
                if alive(n) && starts(n, &|| self.player_inside(world, id, origin(n))) {
                    entering.push(n);
                }
            }
        }
        if rules.objects {
            for &n in &candidates.objects {
                if alive(n) && starts(n, &|| self.object_touches(world, id, n)) {
                    entering.push(n);
                }
            }
        }
        if rules.balls {
            for ball in &self.combine_balls.seen {
                if starts(ball.entity, &|| self.ball_touches(world, id, ball.entity)) {
                    entering.push(ball.entity);
                }
            }
        }
        if rules.solids {
            let mut standing = Vec::new();
            if !armed {
                self.list_solids(world, false, &mut standing);
            }
            let solids = if armed { &candidates.solids } else { &standing };
            for &n in solids {
                if alive(n) && starts(n, &|| self.solid_touches(world, id, n)) {
                    entering.push(n);
                }
            }
        }
        entering
    }
}
