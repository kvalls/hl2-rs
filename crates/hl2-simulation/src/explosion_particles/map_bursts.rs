//! The bursts of effect entities that a map's logic fires: env_muzzleflash (FX_MuzzleEffect),
//! env_dustpuff (FX_Dust) and env_ar2explosion (C_AR2Explosion). Source SDK client/fx.cpp,
//! client/c_func_dust.cpp and client/hl2/c_ar2_explosion.cpp.
use super::{Kind, Motion, Particle, Particles, Random};
use crate::physics::Physics;
use crate::projectiles::{DustMaterial, Effect, EffectKind};
use glam::Vec3;

pub const MATERIALS: &[&str] = &[
    "effects/muzzleflash1",
    "effects/muzzleflash2",
    "effects/muzzleflash3",
    "effects/muzzleflash4",
    "particle/particle_smokegrenade",
    "particle/particle_noisesphere",
    "effects/combinemuzzle2",
];
const DUST: [&str; 2] = [
    "particle/particle_smokegrenade",
    "particle/particle_noisesphere",
];
/// C_AR2Explosion's particles, their reach, first speed, life (4 s and up to 6 more), opacity,
/// fade-in and first size.
const AR2_PARTICLES: usize = 70;
const AR2_RADIUS: f32 = 240.;
const AR2_SPEED: f32 = 10_000.;
const AR2_LIFE: (f32, f32) = (4., 6.);
const AR2_ALPHA: f32 = 0.5;
const AR2_FADE_IN: f32 = 0.25;
const AR2_SIZE: f32 = 8.;
/// The dust appears as the sound of the blast reaches it (units/s), and 0.1 s later.
const SOUND_SPEED: f32 = 13_031.5;
const AR2_DELAY: f32 = 0.1;
const AR2_COLORS: [Vec3; 2] = [Vec3::new(0.35, 0.345, 0.33), Vec3::new(0.75, 0.75, 0.7)];
/// C_RotorWashEmitter's ring: so many puffs of dust, this far from its middle.
const RING: usize = 32;
const RING_RADIUS: f32 = 128.;

impl DustMaterial {
    pub fn name(self) -> &'static str {
        match self {
            Self::NoiseSphere => "particle/particle_noisesphere",
            Self::SmokeGrenade => "particle/particle_smokegrenade",
            Self::CombineMuzzle => "effects/combinemuzzle2",
        }
    }
}

/// One step of C_AR2Explosion::SimulateParticles: the dust flies out, its size grows with the
/// way it has gone, and the air stops it with 100 / (100 + (speed x dt)^2) per step.
pub(super) fn ar2_dust_step(p: &mut Particle, dt: f32) {
    let way = p.velocity.length() * dt;
    p.position += p.velocity * dt;
    p.sizes = [p.sizes[0] + way; 2];
    p.velocity *= 100. / (100. + way * way);
    p.roll += p.roll_rate * dt;
    if p.roll_rate.to_radians().abs() > 0.2 {
        p.roll_rate *= (0.3_f32.ln() * dt).exp();
    }
    let lived = (p.updated - p.born) as f32 + dt;
    let gone = (lived - AR2_FADE_IN) / p.life;
    p.color = AR2_COLORS[0].lerp(AR2_COLORS[1], gone);
    let alpha = if lived < AR2_FADE_IN {
        AR2_ALPHA * lived / AR2_FADE_IN
    } else {
        AR2_ALPHA * (1. - gone)
    };
    p.alpha = [alpha.clamp(0., 1.); 2];
}

/// One step of WashEmitter: a puff slows to 80% every 0.05 s while it floats up, turns ever slower
/// and is the most opaque in the middle of its life.
pub(super) fn wash_step(p: &mut Particle, alpha: f32, dt: f32) {
    p.velocity.z += 64. * dt;
    p.velocity *= (0.8_f32.ln() * dt / 0.05).exp();
    p.position += p.velocity * dt;
    p.roll += p.roll_rate * dt;
    p.roll_rate *= 1. - 2. * dt;
    let lived = (p.updated - p.born) as f32 + dt;
    let now = (std::f32::consts::PI * lived / p.life).sin().max(0.);
    p.alpha = [alpha * now; 2];
}

impl Particles {
    pub(super) fn map_burst(&mut self, e: &Effect, physics: &Physics, rng: &mut Random) {
        match e.kind {
            EffectKind::MapMuzzleFlash => self.map_muzzle_flash(e, rng),
            EffectKind::DustPuff(light) => self.map_dust(e, light, rng),
            EffectKind::RotorDust => self.rotor_dust(e, rng),
            EffectKind::Ar2Dust(material) => self.ar2_dust(e, material.name(), physics, rng),
            _ => {}
        }
    }

    /// FX_MuzzleEffect: eight flashes in a row along the direction, smaller farther out, 0.1 s.
    fn map_muzzle_flash(&mut self, e: &Effect, rng: &mut Random) {
        let scale = e.magnitude;
        let size = rng.float(scale - 0.25, scale + 0.25).clamp(0.5, 8.);
        for i in 1..9 {
            let material = MATERIALS[rng.int(0, 3) as usize];
            let mut p = Particle::new(Kind::Fire, material, e, 0.1);
            p.position += e.normal * (i as f32 * 2. * scale);
            p.alpha = [1., 128. / 255.];
            p.sizes = [(rng.float(6., 9.) * (12 - i) as f32 / 9. * size).floor(); 2];
            p.roll = rng.int(0, 360) as f32;
            self.add(p);
        }
    }

    /// FX_Dust: `size` / 2 puffs (1 to 32) around the point `size` along the direction, the later
    /// ones faster, level, brightened by the light there.
    fn map_dust(&mut self, e: &Effect, light: [u8; 3], rng: &mut Random) {
        let size = e.radius;
        let puffs = ((size * 0.5) as i32).clamp(1, 32);
        let speed = e.magnitude * 0.1;
        let speed = if speed < 0. { 1. } else { speed.min(48.) };
        let light = Vec3::from_array(light.map(|c| f32::from(c) / 255.));
        for i in 0..puffs {
            let material = DUST[rng.int(0, 1) as usize];
            let mut p = Particle::new(Kind::Smoke, material, e, rng.float(0.4, 1.));
            p.position += e.normal * size + rng.vector(-size * 0.25, size * 0.25);
            p.velocity = e.normal * rng.float(speed * 0.5, speed) * i as f32;
            p.velocity.z = 0.;
            let gray = rng.int(48, 64) as f32;
            let tint = Vec3::new(gray + 16., gray + 8., gray) + light * gray;
            p.color = (tint / 255.).min(Vec3::ONE);
            p.alpha = [rng.int(64, 128) as f32 / 255., 0.];
            p.sizes = [rng.int(2, 8) as f32, rng.int(24, 48) as f32];
            p.roll = rng.int(0, 360) as f32;
            p.roll_rate = rng.float(-0.5, 0.5).to_degrees();
            self.add(p);
        }
    }

    /// C_RotorWashEmitter::ClientThink over solid ground: a ring of dust that flies outward.
    fn rotor_dust(&mut self, e: &Effect, rng: &mut Random) {
        let turn = std::f32::consts::TAU;
        let first = rng.float(0., turn);
        for i in 0..RING {
            let (y, x) = (first + turn * i as f32 / RING as f32).sin_cos();
            let out = Vec3::new(x, y, 0.);
            let material = DUST[rng.int(0, 1) as usize];
            let mut p = Particle::new(Kind::Smoke, material, e, rng.float(0.25, 1.));
            p.position = e.position + out * RING_RADIUS + rng.vector(-4., 4.);
            p.velocity = out * rng.float(1000., 1500.);
            p.motion = Motion::Wash(rng.float(16., 32.) / 255. * e.magnitude);
            p.color = Vec3::new(0.35, 0.3, 0.25);
            p.alpha = [0.; 2];
            let size = rng.int(16, 64) as f32;
            p.sizes = [size, f32::from((size as u32 * 4) as u8)];
            p.roll = rng.int(0, 360) as f32;
            p.roll_rate = rng.float(-16., 16.).to_degrees();
            self.add(p);
        }
    }

    /// C_AR2Explosion::Start: each particle tries three times to find a surface of the world on a
    /// line between two points of the sphere around the blast, and flies off it as a reflection of
    /// the blast; the ones without a surface are smoke in the middle.
    fn ar2_dust(
        &mut self,
        e: &Effect,
        material: &'static str,
        physics: &Physics,
        rng: &mut Random,
    ) {
        let center = e.position;
        let mut on_surfaces = 0;
        for _ in 0..AR2_PARTICLES {
            let hit = (0..3).find_map(|_| {
                let start = center + rng.vector(-1., 1.).normalize_or_zero() * AR2_RADIUS;
                let end = center + rng.vector(-1., 1.).normalize_or_zero() * AR2_RADIUS;
                surface(physics, start, end)
            });
            let Some((point, normal)) = hit else {
                continue;
            };
            on_surfaces += 1;
            let direction = (point - center).normalize_or_zero();
            let distance = (point - center).length().min(AR2_RADIUS);
            let falloff = (1. - distance / AR2_RADIUS).powi(2);
            let away = (direction - 2. * direction.dot(normal) * normal).normalize_or_zero();
            let life = AR2_LIFE.0 + rng.float(0., AR2_LIFE.1);
            let spin = rng.float(-1., 1.) * 0.4;
            self.ar2_particle(e, material, (point, distance), life, spin, rng);
            if let Some(p) = self.particles.last_mut() {
                p.velocity = away * AR2_SPEED * falloff;
            }
        }
        for _ in on_surfaces..AR2_PARTICLES {
            let direction = rng.vector(-1., 1.).normalize_or_zero();
            let point = center + direction * AR2_RADIUS / 4.;
            let distance = (AR2_RADIUS / 4. + rng.float(0., AR2_RADIUS / 4.)).min(AR2_RADIUS);
            let falloff = (1. - distance / (AR2_RADIUS / 2.)).powi(2);
            let life = 0.5 * (AR2_LIFE.0 + rng.float(0., AR2_LIFE.1));
            let spin = rng.float(-1., 1.) * 4.;
            self.ar2_particle(e, material, (point, distance), life, spin, rng);
            if let Some(p) = self.particles.last_mut() {
                p.velocity = direction * AR2_SPEED * falloff;
            }
        }
    }

    fn ar2_particle(
        &mut self,
        e: &Effect,
        material: &'static str,
        (position, distance): (Vec3, f32),
        life: f32,
        spin: f32,
        rng: &mut Random,
    ) {
        let mut p = Particle::new(Kind::Smoke, material, e, life);
        p.position = position;
        p.born = e.at + f64::from(distance / SOUND_SPEED + AR2_DELAY);
        p.updated = p.born;
        p.sizes = [AR2_SIZE; 2];
        p.alpha = [0.; 2];
        p.color = AR2_COLORS[0];
        p.roll = rng.float(0., 360.);
        p.roll_rate = spin.to_degrees();
        p.motion = Motion::Ar2Dust;
        p.near_clip = true;
        self.add(p);
    }
}

/// A world surface between two points, from whichever end is in the open.
fn surface(physics: &Physics, start: Vec3, end: Vec3) -> Option<(Vec3, Vec3)> {
    let world = |entity: usize| entity == 0 || entity == usize::MAX;
    [(start, end), (end, start)].into_iter().find_map(|(a, b)| {
        let hit = physics.filtered_ray(a, b, &world)?;
        (hit.position.distance(a) > 0.01).then_some((hit.position, hit.normal))
    })
}
