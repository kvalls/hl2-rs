//! Triggers that push what is inside them (trigger_push), take it away (trigger_remove) or let the
//! leeches have it (trigger_waterydeath): Source SDK `game/server/triggers.cpp` and
//! `game/server/hl2/hl2_triggers.cpp`. After @OrbitalMan's PR #5. The leeches are heard, not drawn,
//! and a push does not reach characters.

pub mod motion;

use super::{number, Scene, PLAYER};
use crate::object_orders::Order;
use crate::player_damage::DamageInfo;
use crate::projectiles::{Attacker, Damage, DamageTarget};
use crate::sounds::{PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// CHL2_Player::StartWaterDeathSounds, for as long as the player is inside a trigger_waterydeath.
pub const WATERY_DEATH_SOUNDS: [&str; 2] =
    ["coast.leech_bites_loop", "coast.leech_water_churn_loop"];
/// SF_TRIG_PUSH_ONCE and SF_TRIG_PUSH_AFFECT_PLAYER_ON_LADDER.
const PUSH_ONCE: u32 = 0x80;
const PUSH_OFF_LADDERS: u32 = 0x100;
/// WD_KILLTIME_NEXT_BITE, WD_PAINVALUE_STEP and WD_MAX_DAMAGE.
const NEXT_BITE: f64 = 0.3;
const PAIN_STEP: f32 = 2.;
const MOST_PAIN: f32 = 15.;

/// What the trigger_pushes of a tick do to the local player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPush {
    /// SetBaseVelocity: it carries him for as long as he is inside.
    pub base: Vec3,
    /// ApplyAbsVelocityImpulse of a trigger that works once.
    pub impulse: Vec3,
    /// It also takes him off a ladder.
    pub ladder: bool,
}

/// Who is inside a trigger_waterydeath, and when each of them is bitten next.
#[derive(Clone, Debug, Default)]
pub(super) struct WateryDeath {
    bites: BTreeMap<usize, f64>,
    pain: f32,
}

impl Scene {
    /// CTriggerPush::Touch: along `pushdir`, which turns with the trigger. One that works once
    /// gives its speed to the first and is gone.
    pub(super) fn trigger_push(&mut self, world: &World, id: usize) {
        let Some(&first) = self.states[id].touchers.first() else {
            return;
        };
        let e = self.ent(world, id);
        let flags = number(e, "spawnflags", 1.) as u32;
        let speed = Some(number(e, "speed", 0.)).filter(|speed| *speed != 0.);
        let turned = |key: &str| {
            let angles = e.get(key).and_then(modkit_core::parse_vec3);
            crate::physics::angles(angles.unwrap_or_default())
        };
        // Spawn keeps the direction in the trigger's own frame.
        let own = turned("angles").inverse() * (turned("pushdir") * Vec3::X);
        let velocity = self.states[id].rotation * own * speed.unwrap_or(100.);
        if flags & PUSH_ONCE != 0 {
            if first == PLAYER {
                self.trains.player_push.impulse += velocity;
            } else {
                let once = true;
                let order = Order::Push { velocity, once };
                self.trains.object_orders.push((first, order));
            }
            self.states[id].killed = true;
            self.states[id].touchers.clear();
            return;
        }
        for other in self.states[id].touchers.clone() {
            if other == PLAYER {
                self.trains.player_push.base += velocity;
                self.trains.player_push.ladder |= flags & PUSH_OFF_LADDERS != 0;
            } else if self.states[other].parent.is_none() && !self.resting(other) {
                // An object touches triggers only while it moves.
                let once = false;
                let order = Order::Push { velocity, once };
                self.trains.object_orders.push((other, order));
            }
        }
    }

    /// CTriggerRemove::Touch: whatever passes its filters is gone. The SDK names an output for
    /// that, OnRemove, and never fires it.
    pub(super) fn trigger_remove(&mut self, id: usize) {
        for other in self.states[id].touchers.clone() {
            if other != PLAYER {
                self.remove_entity(other);
            }
        }
    }

    /// PassesTriggerFilters of the leeches: the living, and what can be broken.
    fn can_be_eaten(&self, world: &World, other: usize) -> bool {
        if other == PLAYER {
            return !self.player_dead;
        }
        let class = self.ent(world, other).class();
        !self.states[other].dead()
            && (crate::npc_makers::is_npc_class(class)
                || crate::gameplay::breakable_health(world, self, other).is_some())
    }

    /// CTriggerWateryDeath: a bite every 0.3 seconds, for the player harder each time.
    pub(super) fn trigger_waterydeath(&mut self, world: &World, id: usize) {
        let mut own = self.watery_deaths.remove(&id).unwrap_or_default();
        let mut inside = self.states[id].touchers.clone();
        inside.retain(|&other| self.can_be_eaten(world, other));
        if own.bites.contains_key(&PLAYER) && !inside.contains(&PLAYER) {
            self.leeches_heard(id, PatchOp::FadeOut { seconds: 0.5 });
        }
        own.bites.retain(|other, _| inside.contains(other));
        for other in inside {
            let after = self.time + NEXT_BITE;
            let Some(next) = own.bites.get_mut(&other) else {
                // StartTouch.
                own.pain = 0.;
                own.bites.insert(other, after);
                if other == PLAYER {
                    let (volume, pitch) = (1., 100.);
                    self.leeches_heard(id, PatchOp::Play { volume, pitch });
                }
                continue;
            };
            if self.time > *next {
                *next = after;
                own.pain = match other {
                    PLAYER => (own.pain + PAIN_STEP).min(MOST_PAIN),
                    _ => MOST_PAIN,
                };
                self.bite(id, other, own.pain);
            }
        }
        if !own.bites.is_empty() {
            self.watery_deaths.insert(id, own);
        }
    }

    fn leeches_heard(&mut self, id: usize, op: PatchOp) {
        for sound in WATERY_DEATH_SOUNDS {
            self.sounds.push(SoundRequest::patch(sound, id as u64, op));
        }
    }

    /// A trigger that is taken out of the map falls silent.
    pub(super) fn leeches_gone(&mut self, id: usize) {
        let own = self.watery_deaths.remove(&id);
        if own.is_some_and(|own| own.bites.contains_key(&PLAYER)) {
            self.leeches_heard(id, PatchOp::FadeOut { seconds: 0.5 });
        }
    }

    /// The victim does it to itself (DMG_GENERIC), so that the player's skill setting does not
    /// scale it.
    fn bite(&mut self, id: usize, other: usize, amount: f32) {
        if other == PLAYER {
            let bite = DamageInfo::self_generic(amount, self.player_feet);
            return self.player_damage.push(bite);
        }
        let origin = self.states[other].origin;
        self.entity_damage.push(Damage {
            target: DamageTarget::Entity(other),
            amount,
            kind: 0,
            dissolve: false,
            direction: (origin - self.states[id].origin).normalize_or_zero(),
            origin,
            attacker: Attacker::None,
        });
    }
}
