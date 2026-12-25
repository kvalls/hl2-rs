//! env_flare (Source SDK server/hl2/weapon_flaregun.cpp CFlare, client/hl2/c_te_flare.cpp
//! C_Flare): the burning end of a flare. Start burns it for its parameter's seconds (0 and less:
//! for ever), Launch throws it along its forward and burns it 8 s, Die ends it after its
//! parameter's seconds. While it burns it glows red with a white core, lights models, smokes
//! eight puffs a second and throws sparks in one think of nine; its last 10 s dim it and fade its
//! sound. Not modeled: its light on the world, bubbles under water, its burning touch and the
//! scorch it leaves.
use super::{between, unit, View};
use crate::entities::{number, Scene};
use crate::projectile_visuals::Quad;
use crate::projectiles::{Effect, EffectKind};
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::lighting::{DynamicLight, WorldLight};
use modkit_core::World;
use std::collections::BTreeMap;

pub const BURN_SOUND: &str = "Weapon_FlareGun.Burn";
/// SF_FLARE_NO_DLIGHT, SF_FLARE_NO_SMOKE, SF_FLARE_INFINITE and SF_FLARE_START_OFF.
const NO_LIGHT: u32 = 1;
const NO_SMOKE: u32 = 2;
const INFINITE: u32 = 4;
const START_OFF: u32 = 8;
/// CFlare::Spawn burns 30 s; FLARE_DECAY_TIME; Launch burns 8 s at 1500 u/s.
const SPAWN_TIME: f64 = 30.;
const DECAY_TIME: f64 = 10.;
const LAUNCH_TIME: f32 = 8.;
const LAUNCH_SPEED: f32 = 1500.;
const THINK: f64 = 0.1;
/// C_Flare's TimedEvent: smoke puffs a second.
const SMOKE_RATE: f64 = 8.;
/// sv_gravity; MOVECOLLIDE_FLY_BOUNCE keeps this much of the speed off a surface.
const GRAVITY: f32 = 600.;

#[derive(Clone, Debug)]
struct Smoke {
    born: f64,
    position: Vec3,
    velocity: Vec3,
    alpha: f32,
    size: f32,
    roll: f32,
    roll_rate: f32,
}

#[derive(Clone, Debug)]
struct Flare {
    flags: u32,
    scale: f32,
    /// EF_NODRAW is off.
    shown: bool,
    /// m_flTimeBurnOut; `None` burns for ever.
    burn_out: Option<f64>,
    next_think: Option<f64>,
    fading: bool,
    sound: bool,
    /// A launched flare's velocity.
    velocity: Option<Vec3>,
    origin: Vec3,
    next_smoke: f64,
    smoke: Vec<Smoke>,
    /// This tick's flicker: the light's radius factor and green and blue, the two glows' sizes,
    /// brightness, shake and roll.
    light: (f32, u8),
    outer: (f32, f32, Vec3, f32),
    inner: (f32, Vec3, f32),
}

#[derive(Clone, Debug, Default)]
pub struct Flares {
    flares: BTreeMap<usize, Flare>,
}

fn burn_sound(id: usize, op: PatchOp) -> SoundRequest {
    SoundRequest::patch(BURN_SOUND, entity_emitter(id), op)
}

impl Flare {
    /// C_Flare::Update's scale: the last 10 s shrink it.
    fn scale(&self, time: f64) -> f32 {
        let left = self.burn_out.map_or(DECAY_TIME, |end| end - time);
        if left <= DECAY_TIME {
            self.scale * (left / DECAY_TIME).max(0.) as f32
        } else {
            self.scale
        }
    }

    fn burns(&self, time: f64) -> bool {
        self.shown && self.scale(time) >= 0.01
    }
}

impl Flares {
    pub(super) fn spawn(&mut self, world: &World, time: f64) {
        self.flares.clear();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_flare" {
                continue;
            }
            let flags = number(e, "spawnflags", 0.) as u32;
            let flare = Flare {
                flags,
                scale: number(e, "scale", 1.),
                shown: flags & START_OFF == 0,
                burn_out: (flags & INFINITE == 0).then_some(time + SPAWN_TIME),
                next_think: None,
                fading: false,
                sound: false,
                velocity: None,
                origin: e.origin(),
                next_smoke: time,
                smoke: Vec::new(),
                light: (1., 48),
                outer: (40., 0.45, Vec3::ZERO, 0.),
                inner: (3., Vec3::ZERO, 0.),
            };
            self.flares.insert(id, flare);
        }
    }

    /// CFlare::Start: the burning sound swells in two seconds, and the think runs.
    fn start(&mut self, id: usize, seconds: f32, time: f64, sounds: &mut Vec<SoundRequest>) {
        let Some(flare) = self.flares.get_mut(&id) else {
            return;
        };
        flare.burn_out = (seconds > 0.).then_some(time + f64::from(seconds));
        flare.shown = true;
        flare.next_think = Some(time + THINK);
        flare.next_smoke = time;
        flare.sound = true;
        let (volume, pitch, seconds) = (0., 60., 2.);
        sounds.push(burn_sound(id, PatchOp::Play { volume, pitch }));
        let volume = 0.8;
        sounds.push(burn_sound(id, PatchOp::Volume { volume, seconds }));
        let pitch = 100.;
        sounds.push(burn_sound(id, PatchOp::Pitch { pitch, seconds }));
    }

    /// Start, Die and Launch, all with a number.
    pub(crate) fn input(
        &mut self,
        (id, input, value): (usize, &str, f32),
        (time, forward): (f64, Vec3),
        sounds: &mut Vec<SoundRequest>,
    ) -> bool {
        let Some(flare) = self.flares.get_mut(&id) else {
            return false;
        };
        match input {
            "start" => self.start(id, value, time, sounds),
            "die" => {
                flare.burn_out = Some(time + f64::from(value));
                flare.next_think = Some(time + THINK);
            }
            "launch" => {
                let speed = if value == 0. { LAUNCH_SPEED } else { value };
                flare.velocity = Some(forward * speed);
                let endless = flare.flags & INFINITE != 0;
                let seconds = if endless { -1. } else { LAUNCH_TIME };
                self.start(id, seconds, time, sounds);
            }
            _ => return false,
        }
        true
    }

    /// CFlare::FlareThink every 0.1 s and C_Flare::Update's flicker and smoke every tick.
    pub(super) fn think(&mut self, scene: &mut Scene, seed: &mut u64) {
        let time = scene.time;
        let mut gone = Vec::new();
        for (&id, flare) in &mut self.flares {
            let Some(state) = scene.states.get_mut(id).filter(|s| !s.killed) else {
                gone.push(id);
                continue;
            };
            if let Some(velocity) = &mut flare.velocity {
                velocity.z -= GRAVITY * scene.tick_dt;
                state.origin += *velocity * scene.tick_dt;
            }
            flare.origin = state.origin;
            flare.smoke.retain(|s| time < s.born + 1.);
            if flare.burns(time) {
                flicker(flare, seed);
                smoke(flare, time, seed);
            }
            if flare.next_think.is_none_or(|due| due > time) {
                continue;
            }
            flare.next_think = Some(time + THINK);
            if let Some(end) = flare.burn_out {
                let left = end - time;
                if left <= DECAY_TIME && !flare.fading {
                    flare.fading = true;
                    let seconds = left.max(0.) as f32;
                    let pitch = 60.;
                    scene
                        .sounds
                        .push(burn_sound(id, PatchOp::Pitch { pitch, seconds }));
                    scene
                        .sounds
                        .push(burn_sound(id, PatchOp::FadeOut { seconds }));
                }
                if left < 0. {
                    gone.push(id);
                    continue;
                }
            }
            // g_pEffects->Sparks in one think of nine.
            if (unit(seed) * 9.) as u32 == 1 {
                scene.impact_effects.push(Effect {
                    id: 0,
                    magnitude: 1.,
                    kind: EffectKind::Sparks,
                    position: flare.origin,
                    normal: Vec3::Z,
                    at: time,
                    radius: 0.,
                });
            }
        }
        for id in gone {
            if self.flares.remove(&id).is_some_and(|f| f.sound) {
                scene.sounds.push(burn_sound(id, PatchOp::Destroy));
            }
            if scene.states.get(id).is_some_and(|s| !s.killed) {
                scene.send_delayed(id, "Kill", "", 0.);
            }
        }
    }

    /// The flares' dlights, for the models near them: red, 110 to 128 units times the scale.
    pub fn lights(&self, time: f64, floor: f32) -> impl Iterator<Item = WorldLight> + '_ {
        self.flares
            .values()
            .filter(move |f| f.flags & NO_LIGHT == 0 && f.burns(time))
            .map(move |f| {
                DynamicLight {
                    origin: f.origin,
                    radius: f.scale(time) * f.light.0,
                    color: [255, f.light.1, f.light.1],
                    exponent: 0,
                    minlight: 0.,
                }
                .world_light(floor)
            })
    }

    pub(super) fn quads(
        &self,
        view: View,
        visible: &impl Fn(Vec3) -> bool,
        out: &mut Vec<Quad>,
    ) {
        for flare in self.flares.values() {
            for s in &flare.smoke {
                let age = (view.time - s.born) as f32;
                if !(0. ..1.).contains(&age) {
                    continue;
                }
                let size = s.size * (1. + 7. * age);
                let alpha = (s.alpha * (1. - age)).round() as u8;
                let at = s.position + s.velocity * age;
                let roll = s.roll + s.roll_rate * age;
                out.push(sprite(SMOKE, at, size, roll, [255, 48, 48, alpha], view));
            }
            let scale = flare.scale(view.time);
            if !flare.burns(view.time) || !visible(flare.origin) {
                continue;
            }
            let (size, bright, shake, roll) = flare.outer;
            let c = (bright * 255.).round() as u8;
            let at = flare.origin + shake * scale;
            let color = [c, c, c, 255];
            out.push(sprite(OUTER, at, scale * size, roll, color, view));
            let (size, shake, roll) = flare.inner;
            let at = flare.origin + shake * scale;
            out.push(sprite(INNER, at, scale * size, roll, [255; 4], view));
        }
    }
}

const SMOKE: &str = "particle/particle_noisesphere";
const OUTER: &str = "effects/redflare";
const INNER: &str = "effects/yellowflare_noz";

/// C_Flare::Update's random sizes, brightness and shake of the glows and the light.
fn flicker(flare: &mut Flare, seed: &mut u64) {
    let mut any = |low: f32, high: f32| between(seed, low, high);
    flare.light = (any(110., 128.), any(32., 65.) as u8);
    let shake = Vec3::new(any(-0.5, 0.5), any(-0.5, 0.5), any(-0.5, 0.5));
    let mut roll = flare.outer.3;
    if any(0., 5.) as u32 == 3 {
        roll += any(2., 9.).floor();
    }
    flare.outer = (
        any(32., 49.).floor(),
        any(100., 129.).floor() / 255.,
        shake,
        roll,
    );
    let shake = Vec3::new(any(-1., 1.), any(-1., 1.), any(-1., 1.));
    flare.inner = (any(2., 5.).floor(), shake, any(0., 360.));
}

/// The smoke puffs due by now: up from just above the flare, growing eightfold in a second.
fn smoke(flare: &mut Flare, time: f64, seed: &mut u64) {
    if flare.flags & NO_SMOKE != 0 {
        return;
    }
    let lift = Vec3::Z * flare.scale(time) * 4.;
    while flare.next_smoke <= time {
        let mut any = |low: f32, high: f32| between(seed, low, high);
        let puff = Smoke {
            born: flare.next_smoke,
            position: flare.origin + lift,
            velocity: Vec3::new(any(-16., 16.), any(-16., 16.), any(8., 16.) + 32.),
            alpha: any(64., 91.).floor(),
            size: any(2., 5.).floor(),
            roll: any(0., 7.).floor(),
            roll_rate: any(-1., 1.) * std::f32::consts::PI / 6.,
        };
        flare.smoke.push(puff);
        flare.next_smoke += 1. / SMOKE_RATE;
    }
}

/// A sprite facing the view, `size` from its middle to its edges.
pub(super) fn sprite(
    material: &str,
    center: Vec3,
    size: f32,
    roll: f32,
    color: [u8; 4],
    view: View,
) -> Quad {
    let (sin, cos) = roll.sin_cos();
    let r = (view.right * cos + view.up * sin) * size;
    let u = (view.up * cos - view.right * sin) * size;
    Quad {
        material: material.into(),
        positions: [
            center - r - u,
            center - r + u,
            center + r + u,
            center + r - u,
        ],
        color,
        uv: [[0., 1.], [0., 0.], [1., 0.], [1., 1.]],
    }
}
