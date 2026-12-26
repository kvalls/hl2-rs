//! env_citadel_energy_core (Source SDK server/hl2/citadel_effects.cpp, client/hl2/
//! c_citadel_effects.cpp): the glow at the ends of the Citadel's ball generators and beams. It
//! gathers what floats before it while it charges, throws its glow forward while it discharges,
//! and cools down when it is stopped.
//!
//! The original adds its particles once a rendered frame. Here they are the ones of a game at
//! [`RATE`] frames a second, worked out from the time alone: the glow is the same at every frame
//! rate and nothing is kept between frames.
use super::{flare::sprite, View};
use crate::entities::{number, Scene};
use crate::fire::roll;
use crate::projectile_visuals::Quad;
use glam::{Quat, Vec3};
use modkit_core::World;

pub const CLASS: &str = "env_citadel_energy_core";
/// SF_ENERGYCORE_NO_PARTICLES and SF_ENERGYCORE_START_ON.
const NO_PARTICLES: u32 = 1;
const START_ON: u32 = 2;
const RATE: f64 = 60.;
const MUZZLE: &str = "effects/strider_muzzle";
const COMBINE: &str = "effects/combinemuzzle2";
const DARK: &str = "effects/combinemuzzle2_dark";
/// The longest life of a particle.
const LIFE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    Charging,
    Discharging,
}

/// A state since a time, over some seconds (0: it has no end to near).
#[derive(Clone, Copy, Debug)]
struct Phase {
    state: State,
    start: f64,
    duration: f32,
}

impl Phase {
    /// GetStateDurationPercentage, as what the particles take: how warm the core is.
    fn warmth(self, time: f64) -> f32 {
        let passed = if self.duration == 0. {
            0.
        } else {
            ((time - self.start) as f32 / self.duration).clamp(0., 1.)
        };
        match self.state {
            // A core that was never on is cold, not at the start of its cooling.
            State::Off if passed == 0. => 0.,
            State::Off => 1. - passed,
            State::Charging => passed,
            State::Discharging => 1.,
        }
    }
}

#[derive(Clone, Debug)]
struct Core {
    id: usize,
    gathers: bool,
    scale: f32,
    origin: Vec3,
    rotation: Quat,
    now: Phase,
    /// The one before, whose particles still fly.
    before: Phase,
}

#[derive(Clone, Debug, Default)]
pub struct EnergyCores(Vec<Core>);

impl EnergyCores {
    pub(super) fn spawn(&mut self, world: &World, time: f64) {
        self.0.clear();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != CLASS {
                continue;
            }
            let flags = number(e, "spawnflags", 0.) as u32;
            let on = flags & START_ON != 0;
            let phase = Phase {
                state: if on { State::Discharging } else { State::Off },
                start: time,
                duration: 0.,
            };
            self.0.push(Core {
                id,
                gathers: flags & NO_PARTICLES == 0,
                scale: number(e, "scale", 1.),
                origin: e.origin(),
                rotation: Quat::IDENTITY,
                now: phase,
                before: phase,
            });
        }
    }

    /// StartCharge(seconds), StartDischarge and Stop(seconds). `false` for any other input.
    pub(crate) fn input(&mut self, (id, input, value): (usize, &str, f32), time: f64) -> bool {
        let (state, duration) = match input {
            "startcharge" => (State::Charging, value),
            "startdischarge" => (State::Discharging, 0.),
            "stop" => (State::Off, value),
            _ => return false,
        };
        if let Some(core) = self.0.iter_mut().find(|core| core.id == id) {
            core.before = core.now;
            core.now = Phase {
                state,
                start: time,
                duration,
            };
        }
        true
    }

    /// The cores where their entities are now; those of removed ones go.
    pub(super) fn think(&mut self, scene: &Scene) {
        self.0.retain_mut(|core| {
            let state = scene.states.get(core.id).filter(|state| !state.killed);
            if let Some(state) = state {
                (core.origin, core.rotation) = (state.origin, state.rotation);
            }
            state.is_some()
        });
    }

    pub(super) fn quads(&self, view: View, visible: &impl Fn(Vec3) -> bool, out: &mut Vec<Quad>) {
        for core in &self.0 {
            let cold = |phase: Phase| phase.state == State::Off && phase.warmth(view.time) <= 0.;
            let still = view.time - core.now.start > f64::from(LIFE);
            if cold(core.now) && (still || cold(core.before)) || !visible(core.origin) {
                continue;
            }
            core.quads(view, out);
        }
    }
}

/// A particle keeps its sizes in a byte: whole, and what is over 255 starts from 0 again. The
/// largest core of the maps, 128, is thus none.
fn byte(size: f32) -> f32 {
    (size as i32 & 255) as f32
}

impl Core {
    fn quads(&self, view: View, out: &mut Vec<Quad>) {
        let last = (view.time * RATE).floor();
        for frame in 0..(f64::from(LIFE) * RATE) as usize {
            let born = (last - frame as f64) / RATE;
            let age = (view.time - born) as f32;
            let phase = if born < self.now.start {
                self.before
            } else {
                self.now
            };
            if born < phase.start || age >= LIFE {
                continue;
            }
            let warmth = phase.warmth(born);
            self.glow(phase.state, warmth, (born, age), view, out);
            if self.gathers {
                self.gather(phase.state, warmth, (born, age), view, out);
            }
        }
    }

    /// A random number of a particle, from its frame's time and its place in that frame's order.
    fn any(&self, (index, born): (u64, f64), salt: u64) -> f32 {
        roll(self.id, born, index * 8 + salt)
    }

    /// The core itself: sprites that grow and fade on their way along its forward.
    fn glow(
        &self,
        state: State,
        warmth: f32,
        (born, age): (f64, f32),
        view: View,
        out: &mut Vec<Quad>,
    ) {
        // Material, life, start and end size over the start one, speed and brightness.
        let layers: &[(&str, f32, f32, f32, f32, f32)] = match state {
            State::Off => return,
            State::Charging => {
                let size = 4. * self.scale * warmth;
                &[
                    (MUZZLE, 0.1, size, 2., 0., 255.),
                    (MUZZLE, 0.1, 2. * size, 2., 0., 255.),
                ]
            }
            State::Discharging => {
                let size = 8. * self.scale;
                &[
                    (MUZZLE, 0.2, 2. * size, 2., 32., 128.),
                    (COMBINE, 0.2, size, 2., 32., 100.),
                    (COMBINE, 0.2, 2. * size, 0., 64., 100.),
                ]
            }
        };
        let forward = self.rotation * Vec3::X;
        for (index, &(material, life, size, growth, speed, bright)) in (0..).zip(layers) {
            let from = byte(size);
            let to = byte(from * growth);
            let share = age / life;
            if share >= 1. || from + to <= 0. {
                continue;
            }
            let particle = (index, born);
            let turn = self.any(particle, 0) * std::f32::consts::TAU;
            let size = from + (to - from) * share;
            let c = bright as u8;
            let color = [c, c, c, (bright * (1. - share)) as u8];
            let at = self.origin + forward * speed * age;
            out.push(sprite(material, at, size, turn, color, view));
        }
    }

    /// CParticleAttractor: specks from before the core that rush into it.
    fn gather(
        &self,
        state: State,
        warmth: f32,
        (born, age): (f64, f32),
        view: View,
        out: &mut Vec<Quad>,
    ) {
        let (material, count, reach, spread) = match state {
            State::Discharging => (DARK, 4, self.scale, 2. * self.scale),
            _ => (MUZZLE, (4. * warmth).floor() as u64, warmth, 4.),
        };
        // UpdateVelocity, once a frame: a fifth faster and one unit more each time.
        let frames = age * RATE as f32;
        let run = 1.08 * (1.2_f32.powf(frames) - 1.);
        let bright = 255. * warmth;
        let swell = (std::f32::consts::PI * age / LIFE).sin();
        for index in 8..8 + count {
            let particle = (index, born);
            let far = self.any(particle, 1);
            let ahead = (4. + 60. * far) * reach;
            let wide = (6. - 5. * far) * spread;
            let side = |salt| (self.any(particle, salt) * 2. - 1.) * wide;
            let offset = self.rotation * Vec3::new(ahead, side(2), side(3));
            let left = (offset.length() - run).max(0.);
            let at = self.origin + offset.normalize_or_zero() * left;
            let c = bright as u8;
            let color = [c, c, c, (bright * swell) as u8];
            let turn = self.any(particle, 4) * std::f32::consts::TAU;
            out.push(sprite(material, at, swell, turn, color, view));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cores(flags: u32) -> EnergyCores {
        let keys = [
            ("classname", CLASS),
            ("origin", "0 0 100"),
            ("scale", "2"),
            ("spawnflags", &flags.to_string()),
        ];
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        let properties = keys.iter().map(own).collect();
        let mut cores = EnergyCores::default();
        let entities = vec![modkit_core::Entity { properties }];
        let world = World {
            entities,
            ..Default::default()
        };
        cores.spawn(&world, 0.);
        cores
    }
    fn drawn(cores: &EnergyCores, time: f64) -> Vec<Quad> {
        let view = View {
            eye: Vec3::ZERO,
            right: Vec3::NEG_Y,
            up: Vec3::Z,
            time,
        };
        let mut out = Vec::new();
        cores.quads(view, &|_| true, &mut out);
        out
    }
    fn of(quads: &[Quad], material: &str) -> usize {
        quads.iter().filter(|q| q.material == *material).count()
    }

    #[test]
    fn a_core_glows_from_the_start_only_with_its_flag_and_gathers_unless_told_not_to() {
        assert!(drawn(&cores(0), 5.).is_empty());
        let quads = drawn(&cores(START_ON), 5.);
        // A fifth of a second of glow, half a second of specks.
        assert_eq!((of(&quads, MUZZLE), of(&quads, COMBINE)), (12, 24));
        assert!((116..=120).contains(&of(&quads, DARK)));
        let quads = drawn(&cores(START_ON | NO_PARTICLES), 5.);
        assert_eq!((of(&quads, MUZZLE), of(&quads, DARK)), (12, 0));
        for quad in &quads {
            let middle = quad.positions.iter().copied().sum::<Vec3>() / 4.;
            assert!(middle.distance(Vec3::Z * 100.) < 13., "{middle}");
        }
    }

    #[test]
    fn sizes_are_bytes() {
        assert_eq!([12.9, 160., 320., 2048.].map(byte), [12., 160., 64., 0.]);
    }

    #[test]
    fn a_stopped_core_cools_down_and_a_charge_swells() {
        let mut core = cores(START_ON);
        assert!(core.input((0, "stop", 1.), 10.));
        assert!(!core.input((0, "break", 0.), 10.));
        // The glow already out fades; then only specks, fewer and fewer, then nothing.
        assert!(of(&drawn(&core, 10.05), COMBINE) > 0);
        let quads = drawn(&core, 10.6);
        assert_eq!(of(&quads, COMBINE), 0);
        assert!(of(&quads, MUZZLE) > 10);
        assert!(drawn(&core, 11.6).is_empty());

        assert!(core.input((0, "startcharge", 4.), 20.));
        let size = |time| {
            let quads = drawn(&core, time);
            let wide = |q: &Quad| q.positions[0].distance(q.positions[2]);
            quads.iter().map(wide).fold(0., f32::max)
        };
        assert!(size(21.) * 2. < size(23.), "{} {}", size(21.), size(23.));
        assert_eq!(size(24.), size(24.), "the same at any frame rate");
        // Stopped at once: nothing cools.
        assert!(core.input((0, "stop", 0.), 30.));
        assert!(drawn(&core, 30.6).is_empty());
    }

    #[test]
    fn a_maps_input_charges_a_core() {
        let entity = modkit_core::Entity {
            properties: [("classname", CLASS), ("targetname", "core"), ("scale", "2")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .to_vec(),
        };
        let world = World {
            entities: vec![entity],
            ..Default::default()
        };
        let mut scene = crate::entities::Scene::new(&world);
        let mut quads = |input: &str, value: &str| {
            scene.send_named("core", input, value, 0.);
            (0..20).for_each(|_| scene.tick(&world, Vec3::ZERO, 0.015));
            drawn(&scene.map_effects.energy_cores, scene.time).len()
        };
        assert_eq!(quads("Stop", "0"), 0);
        assert!(quads("StartCharge", "1") > 0);
    }
}
