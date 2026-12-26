//! `env_citadel_energy_core` and `env_alyxemp` (Source SDK citadel_effects.cpp, env_alyxemp.cpp,
//! c_citadel_effects.cpp, c_env_alyxtemp.cpp, particles_attractor.cpp): a glow that charges for a
//! while, discharges and dies down. The Citadel's cores throw sprites every frame, here every
//! tick; the tool that Alyx and Mossman open locks with throws 32 a second and joins its target
//! with a beam.
use super::{between, square, Corner, View, SQUARE_UV};
use crate::entities::{named, number, Scene};
use crate::projectile_visuals::Quad;
use crate::projectiles::{Effect, EffectKind};
use crate::sounds::{entity_emitter, SoundRequest};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;
use std::f32::consts::PI;

const CORE: &str = "env_citadel_energy_core";
const TOOL: &str = "env_alyxemp";
/// SF_ENERGYCORE_NO_PARTICLES and SF_ENERGYCORE_START_ON.
const NO_PARTICLES: u32 = 1;
const START_ON: u32 = 2;
const MUZZLE: &str = "effects/strider_muzzle";
const RING: &str = "effects/combinemuzzle2";
const DARK: &str = "effects/combinemuzzle2_dark";
const SPARK: &str = "effects/ar2_altfire1b";
const BEAM: &str = "effects/laser1";
pub const MATERIALS: &[&str] = &[MUZZLE, RING, DARK, SPARK, BEAM];
/// The tool's TimedEvent: sprites a second.
const TOOL_RATE: f64 = 32.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    Charging,
    Discharging,
}

/// A SimpleParticle of theirs. `drawn_in` flies to its core and shows as half a sine wave
/// (CParticleAttractor); the others grow and fade evenly.
#[derive(Clone, Debug)]
struct Particle {
    material: &'static str,
    born: f64,
    life: f32,
    position: Vec3,
    velocity: Vec3,
    roll: f32,
    /// Its grey, and its first alpha too.
    shade: u8,
    sizes: [u8; 2],
    drawn_in: bool,
}

/// What a core throws when; bytes as in SimpleParticle, whose sizes wrap round at 256.
struct Thrown {
    material: &'static str,
    life: f32,
    velocity: Vec3,
    shade: f32,
    sizes: [f32; 2],
}

#[derive(Clone, Debug)]
struct Core {
    tool: bool,
    scale: f32,
    flags: u32,
    state: State,
    duration: f32,
    since: f64,
    target: Option<usize>,
    /// The beam between StartDischarge and Stop.
    beam: Option<usize>,
    next: f64,
    origin: Vec3,
    particles: Vec<Particle>,
}

#[derive(Clone, Debug, Default)]
pub struct EnergyCores {
    cores: BTreeMap<usize, Core>,
}

fn byte(value: f32) -> u8 {
    value as i32 as u8
}

impl EnergyCores {
    pub(super) fn spawn(&mut self, world: &World, time: f64) {
        self.cores.clear();
        for (id, e) in world.entities.iter().enumerate() {
            let tool = e.class() == TOOL;
            if !tool && e.class() != CORE {
                continue;
            }
            let flags = number(e, "spawnflags", 0.) as u32;
            let on = !tool && flags & START_ON != 0;
            let core = Core {
                tool,
                scale: number(e, "scale", 1.),
                flags,
                state: if on { State::Discharging } else { State::Off },
                duration: 0.,
                since: time,
                target: named(world, e.get("EndTargetName").unwrap_or("")),
                beam: None,
                next: time,
                origin: e.origin(),
                particles: Vec::new(),
            };
            self.cores.insert(id, core);
        }
    }

    /// StartCharge and Stop with their seconds, StartDischarge, and the tool's SetTargetEnt.
    pub(crate) fn input(
        &mut self,
        world: &World,
        (id, input, value): (usize, &str, &str),
        time: f64,
    ) -> Option<Fired> {
        let core = self.cores.get_mut(&id)?;
        let mut fired = Fired::default();
        let mut enter = |core: &mut Core, state, sound| {
            (core.state, core.since) = (state, time);
            fired.sound = core.tool.then_some(sound);
        };
        match input {
            "startcharge" => {
                enter(core, State::Charging, "AlyxEmp.Charge");
                core.duration = value.trim().parse().unwrap_or(0.);
            }
            "startdischarge" => {
                enter(core, State::Discharging, "AlyxEmp.Discharge");
                if core.beam.is_none() && core.tool {
                    core.beam = core.target;
                    fired.struck = core.beam;
                }
            }
            "stop" => {
                enter(core, State::Off, "AlyxEmp.Stop");
                core.duration = value.trim().parse().unwrap_or(0.);
                core.beam = None;
            }
            "settargetent" if core.tool => core.target = named(world, value.trim()),
            _ => return None,
        }
        Some(fired)
    }

    /// The client's think and its particles', a tick of both.
    pub(super) fn think(&mut self, scene: &Scene, seed: &mut u64) {
        let (now, step) = (scene.time, scene.tick_dt);
        for (id, core) in &mut self.cores {
            let Some(state) = scene.states.get(*id).filter(|s| !s.killed) else {
                core.particles.clear();
                core.beam = None;
                continue;
            };
            let place = Place {
                origin: state.origin,
                axes: [Vec3::X, Vec3::NEG_Y, Vec3::Z].map(|axis| state.rotation * axis),
            };
            core.origin = state.origin;
            for particle in &mut core.particles {
                particle.fly(place.origin, step);
            }
            let alive = |p: &Particle| now < p.born + f64::from(p.life);
            core.particles.retain(alive);
            if core.tool {
                while core.next <= now {
                    core.next += 1. / TOOL_RATE;
                    core.spark(&place, now, seed);
                }
            } else {
                core.glow(&place, now, seed);
            }
        }
    }

    /// What they threw, four corners to a sprite, by core and material. A core behind a wall, by
    /// `visible`, shows nothing.
    pub fn sprites(
        &self,
        view: View,
        visible: impl Fn(Vec3) -> bool,
    ) -> BTreeMap<(usize, &'static str), Vec<Corner>> {
        let mut sprites = BTreeMap::<_, Vec<Corner>>::new();
        let forward = view.up.cross(view.right);
        for (id, core) in &self.cores {
            if core.particles.is_empty() || !visible(core.origin) {
                continue;
            }
            for particle in &core.particles {
                // CSimpleEmitter fades what is near the eye, from 64 units to 16.
                let near = ((particle.position - view.eye).dot(forward) - 16.) / 48.;
                if near <= 0. {
                    continue;
                }
                let corners = particle.corners(view, near.min(1.));
                let key = (*id, particle.material);
                sprites.entry(key).or_default().extend(corners);
            }
        }
        sprites
    }

    /// The tools' beams, from their target to their tip.
    pub(super) fn beams(&self, scene: &Scene, view: View, out: &mut Vec<Quad>) {
        for (id, core) in &self.cores {
            let place = |id: usize| scene.states.get(id).filter(|s| !s.killed);
            let Some((target, tip)) = core.beam.and_then(place).zip(place(*id)) else {
                continue;
            };
            let beam = crate::env_beam::Strike {
                material: BEAM,
                ends: (target.origin, tip.origin),
                widths: (4., 8.),
                noise: 16.,
            };
            let mut seed = view.time.to_bits() ^ *id as u64;
            let mut random = || super::unit(&mut seed);
            let eye = (view.eye, view.up.cross(view.right));
            beam.draw(view.time, eye, &mut random, out);
        }
    }
}

/// What `env_alyxemp` plays.
pub const TOOL_SOUNDS: [&str; 3] = ["AlyxEmp.Charge", "AlyxEmp.Discharge", "AlyxEmp.Stop"];

/// What an input sets off beside the glow.
#[derive(Default)]
pub(crate) struct Fired {
    sound: Option<&'static str>,
    /// The entity that the beam starts from.
    struck: Option<usize>,
}

impl Fired {
    /// The tool's sound, and TE GaussExplosion where its beam meets the target.
    pub(crate) fn happen(self, scene: &mut Scene, id: usize) {
        let origin = scene.states[id].origin;
        scene.sounds.extend(self.sound.map(|name| SoundRequest {
            origin: Some(origin),
            emitter: Some(entity_emitter(id)),
            ..name.into()
        }));
        if let Some(target) = self.struck {
            let target = scene.states[target].origin;
            let away = (origin - target).normalize_or_zero();
            let seed = &mut scene.map_effects.seed;
            let normal = Vec3::from_array(std::array::from_fn(|_| between(seed, -1., 1.)));
            scene.impact_effects.push(Effect {
                id: 0,
                magnitude: 0.,
                kind: EffectKind::GaussSparks,
                position: target - away * 4.,
                normal,
                at: scene.time,
                radius: 0.,
            });
        }
    }
}

/// Where a core is: its forward, right and up.
struct Place {
    origin: Vec3,
    axes: [Vec3; 3],
}

impl Core {
    /// GetStateDurationPercentage.
    fn part(&self, now: f64) -> f32 {
        if self.duration == 0. {
            return 0.;
        }
        ((now - self.since) as f32 / self.duration).clamp(0., 1.)
    }

    fn throw(&mut self, place: &Place, now: f64, seed: &mut u64, thrown: Thrown) {
        let first = byte(thrown.sizes[0]);
        self.particles.push(Particle {
            material: thrown.material,
            born: now,
            life: thrown.life,
            position: place.origin,
            velocity: thrown.velocity,
            roll: between(seed, 0., 361.).floor(),
            shade: byte(thrown.shade),
            sizes: [first, byte(thrown.sizes[1])],
            drawn_in: false,
        });
    }

    /// UpdateIdle, UpdateCharging and UpdateDischarging of a Citadel core.
    fn glow(&mut self, place: &Place, now: f64, seed: &mut u64) {
        let part = self.part(now);
        let still = Vec3::ZERO;
        match self.state {
            State::Off if part == 0. => {}
            State::Off => {
                let left = 1. - part;
                self.draw_in((MUZZLE, (4. * left) as usize), (left, 4.), place, now, seed);
            }
            State::Charging if part <= 0. => {}
            State::Charging => {
                for size in [1., 2.].map(|n| 4. * self.scale * part * n) {
                    let thrown = Thrown {
                        material: MUZZLE,
                        life: 0.1,
                        velocity: still,
                        shade: 255.,
                        sizes: [size, f32::from(byte(size)) * 2.],
                    };
                    self.throw(place, now, seed, thrown);
                }
                self.draw_in((MUZZLE, (4. * part) as usize), (part, 4.), place, now, seed);
            }
            State::Discharging => {
                let size = 8. * self.scale;
                let twice = |size: f32| [size, f32::from(byte(size)) * 2.];
                let last_life = if between(seed, 0., 21.) < 1. {
                    0.25
                } else {
                    0.2
                };
                for (material, life, speed, shade, sizes) in [
                    (MUZZLE, 0.2, 32., 128., twice(size * 2.)),
                    (RING, 0.2, 32., 100., twice(size)),
                    (RING, last_life, 64., 100., [size * 2., 0.]),
                ] {
                    let thrown = Thrown {
                        material,
                        life,
                        velocity: place.axes[0] * speed,
                        shade,
                        sizes,
                    };
                    self.throw(place, now, seed, thrown);
                }
                self.draw_in((DARK, 4), (self.scale, 2. * self.scale), place, now, seed);
            }
        }
    }

    /// The specks that fly into a core, from up to 64 units times `reach` in front of it; the
    /// nearer they start, the farther to its side.
    fn draw_in(
        &mut self,
        (material, count): (&'static str, usize),
        (reach, side): (f32, f32),
        place: &Place,
        now: f64,
        seed: &mut u64,
    ) {
        if self.flags & NO_PARTICLES != 0 {
            return;
        }
        let dark = material == DARK;
        for _ in 0..count {
            let far = between(seed, 4. * reach, 64. * reach);
            let share = (far - 4. * reach) / (60. * reach).max(1e-6);
            let side = side * (6. - 5. * share);
            let [forward, right, up] = place.axes;
            let mut aside = |axis: Vec3| axis * between(seed, -side, side);
            let position = place.origin + forward * far + aside(right) + aside(up);
            let shade = if dark { 255. } else { 255. * reach };
            let size = if dark { 1. } else { between(seed, 1., 2.) };
            self.particles.push(Particle {
                material,
                born: now,
                life: 0.5,
                position,
                velocity: Vec3::Z * if dark { 2. } else { 8. },
                roll: between(seed, 0., 361.).floor(),
                shade: byte(shade),
                sizes: [byte(size), 0],
                drawn_in: true,
            });
        }
    }

    /// The tool's UpdateCharging and UpdateDischarging, at EMP_SCALE one half.
    fn spark(&mut self, place: &Place, now: f64, seed: &mut u64) {
        let part = self.part(now);
        let any = Vec3::from_array(std::array::from_fn(|_| between(seed, -32., 32.)));
        let charge = [2. * part, f32::from(byte(2. * part)) * 2.];
        let thrown: &[_] = match self.state {
            State::Charging if part > 0. => &[(0.1, 255. * part, charge, Vec3::ZERO)],
            State::Discharging => &[
                (0.25, 64., [16., 0.], Vec3::ZERO),
                (0.1, 128., [0., 8.], Vec3::ZERO),
                (0.2, 255., [4., 0.], any),
            ],
            _ => &[],
        };
        for &(life, shade, sizes, velocity) in thrown {
            let thrown = Thrown {
                material: SPARK,
                life,
                velocity,
                shade,
                sizes,
            };
            self.throw(place, now, seed, thrown);
        }
    }
}

impl Particle {
    fn fly(&mut self, core: Vec3, step: f32) {
        if self.drawn_in {
            // CParticleAttractor::UpdateVelocity.
            let speed = (self.velocity.length() * 1.2).min(1024.);
            let pull = (core - self.position).normalize_or_zero();
            self.velocity = self.velocity.normalize_or_zero() + pull * speed;
        }
        self.position += self.velocity * step;
    }

    fn corners(&self, view: View, near: f32) -> [Corner; 4] {
        let age = ((view.time - self.born) as f32 / self.life).clamp(0., 1.);
        let [first, last] = self.sizes.map(f32::from);
        let (size, alpha) = match self.drawn_in {
            true => (first * (PI * age).sin(), (PI * age).sin()),
            false => (first + (last - first) * age, 1. - age),
        };
        let shade = self.shade;
        // ar2_altfire1b has no $vertexalpha: its sprites do not fade.
        let alpha = match self.material {
            SPARK => 255.,
            _ => f32::from(shade) * alpha * near,
        };
        let positions = square(self.position, size, self.roll, view);
        std::array::from_fn(|i| Corner {
            position: positions[i],
            uv: SQUARE_UV[i],
            color: [shade, shade, shade, alpha as u8],
        })
    }
}

#[cfg(test)]
mod tests;
