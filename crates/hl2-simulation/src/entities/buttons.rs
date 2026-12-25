//! `func_button`, `func_rot_button` (levers) and `momentary_rot_button` (valve wheels), after
//! Source SDK `game/server/buttons.cpp`. A button is pressed by the player's Use or touch, by
//! damage or by an input; it travels in, fires OnIn, waits and comes back out. The wheels, which
//! turn for as long as they are used, are in [`valve`]. By @OrbitalMan (PR #5, 03ec2e68).
//!
//! Sentences (`locked_sentence`, `unlocked_sentence`) are not spoken: no installed map asks for one.

use super::{inputs::Delivery, movers, number, triggers::brush_model_of, Scene, State, PLAYER};
use crate::sounds::{entity_emitter, SoundRequest};
use glam::Vec3;
use modkit_core::{parse_vec3, Entity, World};
use std::collections::BTreeMap;

#[cfg(test)]
mod owned_tests;
#[cfg(test)]
mod tests;
mod valve;

use valve::Valve;

/// A sliding button that stays where it is; on the other two classes, one that is not solid.
const DONT_MOVE: u32 = 1;
const NOT_SOLID: u32 = 1;
const BACKWARDS: u32 = 2;
const TOGGLE: u32 = 32;
const ROLL: u32 = 64;
const PITCH: u32 = 128;
const TOUCH_ACTIVATES: u32 = 256;
const DAMAGE_ACTIVATES: u32 = 512;
const USE_ACTIVATES: u32 = 1024;
const LOCKED: u32 = 2048;
const SPARK_IF_OFF: u32 = 4096;
/// BUTTON_SOUNDWAIT: a locked or unlocked sound, and OnUseLocked, come at most this often.
const LOCKED_WAIT: f64 = 0.5;
/// How near the player's hull has to be to press on a button: movement stops 1/32 short.
const TOUCH_REACH: f32 = 0.1;

/// The brush classes that are pressed.
pub fn is_button(class: &str) -> bool {
    matches!(
        class,
        "func_button" | "func_rot_button" | "momentary_rot_button"
    )
}

fn flags(e: &Entity) -> u32 {
    number(e, "spawnflags", 0.) as u32
}

/// Whether the player's Use reaches the button `e` at all, and whether it works for as long as
/// the key is held (ObjectCaps).
pub(crate) fn takes_use(e: &Entity) -> Option<bool> {
    let usable = is_button(e.class()) && flags(e) & USE_ACTIVATES != 0;
    usable.then(|| e.class() == "momentary_rot_button")
}

/// Whether shots, blows and blasts reach the button `e` (m_takedamage): a sliding one always, a
/// lever with health, a wheel never.
pub fn takes_damage(e: &Entity) -> bool {
    match e.class() {
        "func_button" => true,
        "func_rot_button" => number(e, "health", 0.) > 0.,
        _ => false,
    }
}

/// The sound a button's key asks for by number; 0 is none.
fn numbered_sound(e: &Entity, key: &str) -> Option<String> {
    let number = number(e, key, 0.) as i32;
    (number != 0).then(|| format!("Buttons.snd{number}"))
}

/// Everything the button `e` can play, for the map's sound preload.
pub fn sound_cues(e: &Entity) -> impl Iterator<Item = String> + '_ {
    let keys: &[&str] = match e.class() {
        "func_button" => &["sounds", "locked_sound", "unlocked_sound"],
        "func_rot_button" | "momentary_rot_button" => &["sounds"],
        _ => &[],
    };
    let sparks = is_button(e.class()) && flags(e) & SPARK_IF_OFF != 0;
    keys.iter()
        .filter_map(|key| numbered_sound(e, key))
        .chain(sparks.then(|| "DoSpark".to_owned()))
}

/// TOGGLE_STATE: out is "unpressed" (TS_AT_BOTTOM), in is "pressed" (TS_AT_TOP).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Out,
    GoingIn,
    In,
    GoingOut,
}

/// BUTTON_CODE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    /// In when it is out, out when it is in.
    Either,
    In,
    Out,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Think {
    Spark,
    Return,
}

#[derive(Clone, Debug)]
struct Button {
    flags: u32,
    health: i32,
    /// Its way as a share of the whole one, each second; `None` when it has no way to go.
    rate: Option<f32>,
    /// Seconds it stays in; `None` when it stays until it is pressed again.
    wait: Option<f64>,
    sound: Option<String>,
    locked_sound: Option<String>,
    unlocked_sound: Option<String>,
    next_lock_sound: f64,
    next_use_locked: f64,
    phase: Phase,
    think: Option<(f64, Think)>,
    /// The touch function is set: not while it travels.
    touchable: bool,
    /// The player has pushed it by touch and not stepped away since.
    touched: bool,
    /// When and by whom it was last hit: the pellets of one shot are one hit.
    last_hit: Option<(f64, usize)>,
    activator: usize,
    valve: Option<Valve>,
}

impl Button {
    /// ButtonResponseToTouch: what a touch or a hit does to it now.
    fn response(&self) -> Option<Press> {
        match self.phase {
            Phase::Out => Some(Press::In),
            Phase::In if self.wait.is_some() && self.flags & TOGGLE != 0 => Some(Press::Out),
            _ => None,
        }
    }

    fn touch_activates(&self) -> bool {
        self.flags & TOUCH_ACTIVATES != 0
    }
}

/// The buttons of the map by entity.
#[derive(Clone, Debug, Default)]
pub struct Buttons {
    items: BTreeMap<usize, Button>,
}

impl Buttons {
    /// The share of its way a button that moves is at after this tick.
    pub(super) fn next_fraction(&self, id: usize, now: f32, dt: f32) -> Option<f32> {
        let button = self.items.get(&id).filter(|b| b.valve.is_none())?;
        let to = match button.phase {
            Phase::GoingIn => 1.,
            Phase::GoingOut => 0.,
            _ => return None,
        };
        let step = button.rate.unwrap_or(f32::MAX) * dt;
        (now != to).then(|| now + (to - now).clamp(-step, step))
    }

    /// Whether some button works for as long as the Use key is held.
    pub(crate) fn any_held(&self) -> bool {
        self.items
            .values()
            .any(|b| b.valve.is_some() && b.flags & USE_ACTIVATES != 0)
    }

    /// Gives a button its place, its way and its behavior from its keys.
    pub(super) fn spawn_one(
        &mut self,
        world: &World,
        states: &mut [State],
        (id, time): (usize, f64),
    ) {
        let e = &world.entities[id];
        if !is_button(e.class()) {
            return;
        }
        let flags = flags(e);
        let or = |key: &str, zero: f32| {
            Some(number(e, key, 0.))
                .filter(|v| *v != 0.)
                .unwrap_or(zero)
        };
        let state = &mut states[id];
        // Drawn or not, it is there to be pressed: `rendermode` only hides it.
        state.solid_unseen = true;
        state.locked = flags & LOCKED != 0 && e.class() != "func_rot_button";
        (state.fraction, state.target) = (0., 0.);
        let (way, valve) = if e.class() == "func_button" {
            (slide(world, e, state, or("lip", 4.)), None)
        } else {
            state.not_solid = flags & NOT_SOLID != 0;
            state.axis = match flags {
                f if f & ROLL != 0 => Vec3::X,
                f if f & PITCH != 0 => Vec3::Y,
                _ => Vec3::Z,
            };
            state.translation = Vec3::ZERO;
            let degrees = number(e, "distance", 0.);
            let wheel = e.class() == "momentary_rot_button";
            let back = !wheel && flags & BACKWARDS != 0;
            state.angle = degrees.to_radians() * if back { -1. } else { 1. };
            (degrees.abs(), wheel.then(|| Valve::new(e)))
        };
        let speed = or("speed", if valve.is_some() { 100. } else { 40. });
        let wait = or("wait", 1.);
        let sliding = e.class() == "func_button";
        let sounds = valve.is_none() || flags & USE_ACTIVATES != 0;
        self.items.insert(
            id,
            Button {
                flags,
                health: number(e, "health", 0.) as i32,
                rate: (way > 0.).then_some(speed / way),
                wait: (wait != -1.).then_some(f64::from(wait)),
                sound: numbered_sound(e, "sounds").filter(|_| sounds),
                // Only CBaseButton::Spawn looks these two up.
                locked_sound: numbered_sound(e, "locked_sound").filter(|_| sliding),
                unlocked_sound: numbered_sound(e, "unlocked_sound").filter(|_| sliding),
                next_lock_sound: f64::MIN,
                next_use_locked: f64::MIN,
                phase: Phase::Out,
                think: (sliding && flags & SPARK_IF_OFF != 0).then_some((time + 0.5, Think::Spark)),
                touchable: true,
                touched: false,
                last_hit: None,
                activator: PLAYER,
                valve,
            },
        );
    }
}

/// A sliding button's way: along `movedir` by its own size there less `lip`. Under a unit it
/// does not move. (The engine makes a brush model's box one unit larger on each side and the
/// button takes two off again, so this is the size as compiled.)
fn slide(world: &World, e: &Entity, state: &mut State, lip: f32) -> f32 {
    let angles = parse_vec3(e.get("movedir").unwrap_or("0 0 0")).unwrap_or(Vec3::ZERO);
    let direction = crate::physics::angles(angles) * Vec3::X;
    let size = brush_model_of(world, e).map_or(Vec3::ZERO, |m| m.maxs - m.mins);
    let way = size.dot(direction.abs()) - lip;
    let moves = flags(e) & DONT_MOVE == 0 && way.abs() >= 1.;
    state.angle = 0.;
    state.translation = if moves { direction * way } else { Vec3::ZERO };
    if moves {
        way.abs()
    } else {
        0.
    }
}

/// The inputs of the three classes.
pub(super) fn input(scene: &mut Scene, d: &Delivery) -> bool {
    let activator = d.pending.activator;
    let press = match d.input {
        "press" => Press::Either,
        "pressin" => Press::In,
        "pressout" => Press::Out,
        "use" => {
            scene.button_use_input(d.world, d.id, activator);
            return true;
        }
        "lock" | "unlock" => {
            scene.lock_button(d.id, d.input == "lock");
            return true;
        }
        _ => return scene.valve_input(d),
    };
    scene.press_button(d.world, d.id, press, activator);
    true
}

impl Scene {
    fn button(&mut self, id: usize) -> Option<&mut Button> {
        self.buttons.items.get_mut(&id)
    }

    /// The middle of a brush entity's box as it stands, where its sounds and sparks are.
    pub(crate) fn brush_center(&self, world: &World, id: usize) -> Vec3 {
        let state = &self.states[id];
        let model = self.brush_model(world, id);
        let middle = model.map_or(Vec3::ZERO, |m| (m.mins + m.maxs) / 2.);
        state.origin + state.rotation * middle
    }

    fn button_plays(&mut self, world: &World, id: usize, sound: Option<String>) {
        let Some(name) = sound else {
            return;
        };
        self.sounds.push(SoundRequest {
            origin: Some(self.brush_center(world, id)),
            emitter: Some(entity_emitter(id)),
            ..name.into()
        });
    }

    /// PlayLockSounds.
    fn button_lock_sound(&mut self, world: &World, id: usize, locked: bool) {
        let time = self.time;
        let Some(button) = self.button(id) else {
            return;
        };
        let silent = button.flags & SPARK_IF_OFF != 0;
        let sound = match locked {
            true => button.locked_sound.clone(),
            false => button.unlocked_sound.clone(),
        };
        if silent || sound.is_none() || time <= button.next_lock_sound {
            return;
        }
        button.next_lock_sound = time + LOCKED_WAIT;
        self.button_plays(world, id, sound);
    }

    /// OnUseLocked: whether the output fired.
    fn button_used_locked(&mut self, world: &World, id: usize, activator: usize) -> bool {
        self.button_lock_sound(world, id, true);
        let time = self.time;
        let due = self.button(id).is_some_and(|button| {
            let due = time > button.next_use_locked;
            if due {
                button.next_use_locked = time + LOCKED_WAIT;
            }
            due
        });
        if due {
            self.fire(id, "OnUseLocked", activator);
        }
        due
    }

    /// The Use input; a sliding button takes it only when its flag says so (SetUse).
    pub(super) fn button_use_input(&mut self, world: &World, id: usize, activator: usize) {
        let entity = &world.entities[id];
        if entity.class() != "func_button" || flags(entity) & USE_ACTIVATES != 0 {
            self.use_button(world, id, activator);
        }
    }

    /// The player's (or an input's) Use: once for a button or lever, each tick of the held key
    /// for a wheel.
    pub fn use_button(&mut self, world: &World, id: usize, activator: usize) {
        let locked = self.states[id].locked;
        let Some(button) = self.button(id) else {
            return;
        };
        if button.valve.is_some() {
            return self.use_valve(world, id, activator);
        }
        if matches!(button.phase, Phase::GoingIn | Phase::GoingOut) {
            return;
        }
        if locked {
            self.button_used_locked(world, id, activator);
            return;
        }
        button.activator = activator;
        match button.phase {
            Phase::In if button.flags & TOGGLE == 0 => {}
            Phase::In => self.push_button(world, id, Press::Out),
            _ => self.push_button(world, id, Press::In),
        }
    }

    /// The Press, PressIn and PressOut inputs.
    pub(super) fn press_button(&mut self, world: &World, id: usize, how: Press, activator: usize) {
        let locked = self.states[id].locked;
        let Some(button) = self.button(id) else {
            return;
        };
        let to = match (how, button.phase) {
            (Press::Either | Press::Out, Phase::In) | (Press::Out, Phase::GoingIn) => Press::Out,
            (Press::Either | Press::In, Phase::Out) | (Press::In, Phase::GoingOut) => Press::In,
            _ => return,
        };
        if locked {
            return self.button_lock_sound(world, id, true);
        }
        button.activator = activator;
        self.push_button(world, id, to);
    }

    /// OnTakeDamage: whether `id` is a button, which takes damage as a push.
    pub(crate) fn hit_button(&mut self, world: &World, id: usize, attacker: usize) -> bool {
        let Some(entity) = world.entities.get(id).filter(|e| is_button(e.class())) else {
            return false;
        };
        if !takes_damage(entity) || self.states[id].killed {
            return true;
        }
        let (locked, time) = (self.states[id].locked, self.time);
        let Some(button) = self.button(id) else {
            return true;
        };
        let hit = Some((time, attacker));
        if std::mem::replace(&mut button.last_hit, hit) == hit {
            return true;
        }
        let last = button.activator;
        let activates = button.flags & DAMAGE_ACTIVATES != 0 || button.health != 0;
        let response = button.response().filter(|_| activates);
        if response.is_some() {
            button.activator = attacker;
        }
        self.fire(id, "OnDamaged", last);
        if let Some(to) = response.filter(|_| !locked) {
            self.push_button(world, id, to);
        }
        true
    }

    /// ButtonTouch: the player's hull comes against a button that works by touch. One that
    /// stands there does not push it again (the SDK's touch comes from moving into it).
    fn touch_button(&mut self, world: &World, id: usize) {
        let by_touch = |b: &Button| b.touch_activates() && b.valve.is_none();
        if !self.buttons.items.get(&id).is_some_and(by_touch) {
            return;
        }
        let half = Vec3::new(16., 16., 36.) + TOUCH_REACH;
        let touches =
            !self.player_dead && self.touches(world, id, self.player_feet + Vec3::Z * 36., half);
        let button = self.button(id).expect("a button");
        button.touched &= touches;
        if !touches || button.touched || !button.touchable || button.response().is_none() {
            return;
        }
        button.touched = true;
        if self.states[id].locked {
            return self.button_lock_sound(world, id, true);
        }
        let button = self.button(id).expect("a button");
        button.activator = PLAYER;
        let to = button.response().expect("it responds");
        self.push_button(world, id, to);
    }

    /// OnPressed, the sound and ButtonActivate or ButtonReturn.
    fn push_button(&mut self, world: &World, id: usize, to: Press) {
        let Some(button) = self.button(id) else {
            return;
        };
        button.touchable = false;
        let (activator, sound) = (button.activator, button.sound.clone());
        self.fire(id, "OnPressed", activator);
        self.button_plays(world, id, sound);
        if to == Press::Out {
            return self.button_returns(id);
        }
        self.button_lock_sound(world, id, false);
        let button = self.button(id).expect("a button");
        button.phase = Phase::GoingIn;
        if button.rate.is_none() {
            self.button_is_in(id);
        }
    }

    fn button_returns(&mut self, id: usize) {
        let Some(button) = self.button(id) else {
            return;
        };
        button.phase = Phase::GoingOut;
        if button
            .think
            .is_some_and(|(_, think)| think == Think::Return)
        {
            button.think = None;
        }
        if button.rate.is_none() {
            self.button_is_out(id);
        }
    }

    /// TriggerAndWait. One locked on its way in stays between the two for good, as in the SDK.
    fn button_is_in(&mut self, id: usize) {
        let (time, locked) = (self.time, self.states[id].locked);
        let Some(button) = self.button(id).filter(|_| !locked) else {
            return;
        };
        button.phase = Phase::In;
        match button.wait {
            Some(wait) if button.flags & TOGGLE == 0 => {
                button.think = Some((time + wait, Think::Return));
            }
            _ => button.touchable = true,
        }
        let activator = button.activator;
        self.fire(id, "OnIn", activator);
    }

    /// ButtonBackHome.
    fn button_is_out(&mut self, id: usize) {
        let time = self.time;
        let Some(button) = self.button(id) else {
            return;
        };
        button.phase = Phase::Out;
        button.touchable = true;
        if button.flags & SPARK_IF_OFF != 0 {
            button.think = Some((time + 0.5, Think::Spark));
        }
        let activator = button.activator;
        self.fire(id, "OnOut", activator);
    }

    /// ButtonSpark: one spark, and the next after 0.1 to 1.6 seconds.
    fn button_sparks(&mut self, world: &World, id: usize) {
        self.impact_effects.push(crate::projectiles::Effect {
            id: 0,
            magnitude: 1.,
            kind: crate::projectiles::EffectKind::Sparks,
            position: self.brush_center(world, id),
            normal: Vec3::ZERO,
            at: self.time,
            radius: 0.,
        });
        let next = self.time + f64::from(self.random_range(0.1, 1.6));
        if let Some(button) = self.button(id) {
            button.think = Some((next, Think::Spark));
        }
        self.button_plays(world, id, Some("DoSpark".into()));
    }

    /// One tick of a button: what it waits for, then its way.
    pub(super) fn advance_button(&mut self, world: &World, id: usize, dt: f32) {
        let time = self.time;
        let Some(button) = self.button(id) else {
            return;
        };
        if button.valve.is_some() {
            return self.advance_valve(id, dt);
        }
        if let Some((_, think)) = button.think.filter(|(at, _)| *at <= time) {
            button.think = None;
            match think {
                Think::Return => self.button_returns(id),
                Think::Spark => self.button_sparks(world, id),
            }
        }
        self.touch_button(world, id);
        let Some(button) = self.buttons.items.get(&id) else {
            return;
        };
        let to = match button.phase {
            Phase::GoingIn => 1.,
            _ => 0.,
        };
        // Locked on its way, or without a way.
        let Some(next) = (self.buttons).next_fraction(id, self.states[id].fraction, dt) else {
            return;
        };
        let state = &mut self.states[id];
        state.fraction = next;
        movers::take_pose(state);
        if (to - state.fraction).abs() < 1e-5 {
            state.fraction = to;
            match to {
                1. => self.button_is_in(id),
                _ => self.button_is_out(id),
            }
        }
    }

    /// Lock and Unlock; a wheel also stops, or starts its way back.
    pub(super) fn lock_button(&mut self, id: usize, locked: bool) {
        self.states[id].locked = locked;
        let time = self.time;
        if let Some(valve) = self.button(id).and_then(|b| b.valve.as_mut()) {
            valve.lock(locked, time);
        }
    }
}
