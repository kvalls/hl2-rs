//! FX_GunshotSplash's particles (Source SDK `game/client/fx_water.cpp`), simulated and drawn by
//! the host each frame: sixteen CTrailParticles drops, eight CSplashParticle gouts clipped at
//! the water line and an FX_WaterRipple quad, all tinted by FX_GetSplashLighting. Slime
//! splashes (`slime_splash_0N` particle systems) are not drawn.
use super::{Splash, RIPPLE_MATERIAL, SPLASH_MATERIAL};
use crate::projectile_visuals::{basis, simple_particle_fade, tracer, Quad, TRACER_UV};
use glam::{Quat, Vec3};

/// SPLASH_MIN_SPEED, SPLASH_MAX_SPEED.
const MIN_SPEED: f32 = 50.;
const MAX_SPEED: f32 = 100.;
/// FX_WaterRipple's lifetime from FX_GunshotSplash.
const RIPPLE_LIFE: f32 = 1.5;

/// What the host knows of the view and the world this frame.
pub struct View<'a> {
    pub time: f64,
    pub eye: Vec3,
    pub direction: Vec3,
    /// engine->GetLightForPoint.
    pub light: &'a dyn Fn(Vec3) -> Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Drop {
    position: Vec3,
    velocity: Vec3,
    life: f32,
    die: f32,
    width: f32,
    length: f32,
    color: [u8; 4],
}

#[derive(Clone, Copy, Debug)]
struct Gout {
    position: Vec3,
    velocity: Vec3,
    life: f32,
    sizes: (f32, f32),
    alpha: f32,
    color: [u8; 3],
    roll: f32,
    roll_delta: f32,
    clip: f32,
}

#[derive(Clone, Copy, Debug)]
struct Ripple {
    position: Vec3,
    life: f32,
    scale: f32,
    alpha: f32,
    yaw: f32,
    yaw_delta: f32,
    color: [u8; 3],
}

#[derive(Default)]
pub struct SplashParticles {
    drops: Vec<Drop>,
    gouts: Vec<Gout>,
    ripples: Vec<Ripple>,
    serial: u64,
    time: Option<f64>,
    rng: u64,
}

/// FX_GetSplashLighting: a quarter of the light's tint over white, and its luminosity times
/// four, at least a quarter.
pub fn splash_lighting(light: Vec3) -> (Vec3, f32) {
    let luminosity = (light.x * 0.30 + light.y * 0.59 + light.z * 0.11) * 4.;
    let max = light.max_element();
    let tint = if max > 0. { light / max } else { Vec3::ZERO };
    (tint * 0.25 + Vec3::splat(0.75), luminosity.clamp(0.25, 1.))
}

/// Bias(x, amount) from mathlib.
fn bias(x: f32, amount: f32) -> f32 {
    x.powf(amount.ln() / 0.5f32.ln())
}

fn byte(value: f32) -> u8 {
    value.clamp(0., 255.) as u8
}

/// RemapValClamped(i, 7, 0, high, low) for the gout index: the last, slowest gout gets
/// `high`, the first and fastest `low`.
pub(super) fn by_index(i: usize, high: f32, low: f32) -> f32 {
    low + (high - low) * (i.min(7) as f32 / 7.)
}

impl SplashParticles {
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((self.rng >> 40) as f32 / (1u64 << 24) as f32)
    }
    fn random_vector(&mut self, lo: f32, hi: f32) -> Vec3 {
        Vec3::new(
            self.random(lo, hi),
            self.random(lo, hi),
            self.random(lo, hi),
        )
    }

    /// Starts new splashes, advances the particles by the scene time since the last frame
    /// (none while paused) and draws them back to front.
    /// Returns the slime splashes that started this frame: FX_GunshotSlimeSplash plays
    /// them as particle systems ([`super::slime_system`]).
    pub fn frame(&mut self, splashes: &[Splash], view: &View, out: &mut Vec<Quad>) -> Vec<Splash> {
        if splashes.iter().all(|s| s.serial < self.serial) && !splashes.is_empty() {
            self.serial = 0; // A new map's splashes number from 1 again.
        }
        let dt = self
            .time
            .map_or(0., |t| (view.time - t).clamp(0., 0.25) as f32);
        self.time = Some(view.time);
        self.advance(dt);
        let last = self.serial;
        let mut slime = Vec::new();
        for splash in splashes.iter().filter(|s| s.serial > last) {
            if splash.slime && !splash.ripple_only {
                slime.push(*splash);
            } else {
                self.start(splash, view.light);
            }
        }
        self.serial = splashes
            .iter()
            .map(|s| s.serial)
            .max()
            .unwrap_or(last)
            .max(last);
        self.draw(view, out);
        slime
    }

    /// Live particles, for tests and reports.
    pub fn live(&self) -> usize {
        self.drops.len() + self.gouts.len() + self.ripples.len()
    }

    /// FX_GunshotSplash(origin, up, scale), or RippleCallback's FX_WaterRipple alone.
    fn start(&mut self, splash: &Splash, light: &dyn Fn(Vec3) -> Vec3) {
        let origin = splash.position;
        let (color, luminosity) = splash_lighting(light(origin + Vec3::Z * splash.scale));
        let scale = (splash.scale / 8.).min(4.);
        if !splash.ripple_only {
            self.start_spray(origin, scale, color, luminosity);
        }
        if let Some(surface) = splash.ripple {
            let tint = color * 255.;
            let ripple = Ripple {
                position: surface + Vec3::Z * 0.5,
                life: 0.,
                scale,
                alpha: luminosity,
                yaw: self.random(0., 360.),
                yaw_delta: self.random(-16., 16.),
                color: [byte(tint.x), byte(tint.y), byte(tint.z)],
            };
            self.ripples.push(ripple);
        }
    }

    /// FX_GunshotSplash's drops and gouts.
    fn start_spray(&mut self, origin: Vec3, scale: f32, color: Vec3, luminosity: f32) {
        for _ in 0..16 {
            let offset = Vec3::new(
                self.random(-8., 8.) * scale,
                self.random(-8., 8.) * scale,
                0.,
            );
            let direction = Vec3::Z + self.random_vector(-0.8, 0.8);
            let speed = self.random(MIN_SPEED * scale * 3., MAX_SPEED * scale * 3.);
            let mut velocity = direction * speed;
            velocity.z += self.random(32., 64.) * scale;
            let ramp = self.random(0.75, 1.25);
            let tint = (color * ramp).min(Vec3::ONE) * 255.;
            let drop = Drop {
                position: origin + offset,
                velocity,
                life: 0.,
                die: self.random(0.25, 0.5),
                width: self.random(1., 3.),
                length: self.random(0.025, 0.05),
                color: [
                    byte(tint.x),
                    byte(tint.y),
                    byte(tint.z),
                    byte(luminosity * 255.),
                ],
            };
            self.drops.push(drop);
        }
        for i in 0..8 {
            let direction =
                (self.random_vector(-0.2, 0.2) + Vec3::Z * self.random(4., 6.)).normalize_or_zero();
            let ramp = self.random(0.75, 1.25);
            let tint = (color * ramp).min(Vec3::ONE) * 255.;
            // The sizes and alpha are bytes on the particle.
            let start = f32::from(byte(24. * scale * by_index(i, 1., 0.5)));
            let gout = Gout {
                position: origin,
                velocity: direction * 50. * scale * (8 - i) as f32,
                life: 0.,
                sizes: (start, (start * 2.).min(255.)),
                alpha: f32::from(byte(by_index(i, 255., 32.) * luminosity)) / 255.,
                color: [byte(tint.x), byte(tint.y), byte(tint.z)],
                roll: self.random(0., 360.).trunc(),
                roll_delta: self.random(-4., 4.),
                clip: origin.z,
            };
            self.gouts.push(gout);
        }
    }

    fn advance(&mut self, dt: f32) {
        if dt <= 0. {
            return;
        }
        for drop in &mut self.drops {
            // CTrailParticles: gravity 800, then bitsPARTICLE_TRAIL_VELOCITY_DAMPEN 2.
            drop.velocity.z -= 800. * dt;
            drop.position += drop.velocity * dt;
            drop.velocity *= (1. - dt * 2.).max(0.);
            drop.life += dt;
        }
        self.drops.retain(|d| d.life < d.die);
        // CSplashParticle::UpdateVelocity: decays to 0.0001 over 3 s, gravity 800.
        let decay = (0.0001f32.ln() * dt / 3.).exp();
        for gout in &mut self.gouts {
            gout.velocity *= decay;
            gout.velocity.z -= 800. * dt;
            gout.position += gout.velocity * dt;
            gout.life += dt;
            gout.roll += gout.roll_delta * dt;
            gout.roll_delta += gout.roll_delta * (dt * -4.);
            if gout.roll_delta.abs() < 0.5 {
                gout.roll_delta = 0.5f32.copysign(gout.roll_delta);
            }
        }
        // Clipped once under the water line, else after their 2 s.
        self.gouts
            .retain(|g| g.position.z + gout_size(g) >= g.clip && g.life < 2.);
        for ripple in &mut self.ripples {
            ripple.life += dt;
            ripple.yaw += ripple.yaw_delta * dt;
        }
        self.ripples.retain(|r| r.life < RIPPLE_LIFE);
    }

    fn draw(&self, view: &View, out: &mut Vec<Quad>) {
        for ripple in &self.ripples {
            // CFXQuad with FXQUAD_BIAS_SCALE (0.7) and FXQUAD_BIAS_ALPHA (0.25).
            let t = ripple.life / RIPPLE_LIFE;
            // Its scale is the quad's full width.
            let size = ripple.scale * (16. + 112. * bias(t, 0.7)) * 0.5;
            let alpha = ripple.alpha * (1. - bias(t, 0.25));
            let rotation = Quat::from_rotation_z(ripple.yaw.to_radians());
            let (x, y) = (rotation * Vec3::X * size, rotation * Vec3::Y * size);
            let p = ripple.position;
            let [r, g, b] = ripple.color;
            out.push(Quad {
                material: RIPPLE_MATERIAL.into(),
                positions: [p - x - y, p - x + y, p + x + y, p + x - y],
                color: [r, g, b, byte(alpha * 255.)],
                uv: crate::explosion_particles::UV,
            });
        }
        for drop in &self.drops {
            let life = 1. - drop.life / drop.die;
            let delta = drop.velocity * (drop.length * life).max(0.01);
            if let Some(positions) = tracer(drop.position, delta, view.eye, drop.width) {
                out.push(Quad {
                    material: SPLASH_MATERIAL.into(),
                    positions,
                    color: drop.color,
                    uv: TRACER_UV,
                });
            }
        }
        let (right, up) = basis(view.direction);
        for gout in &self.gouts {
            let near = simple_particle_fade((gout.position - view.eye).dot(view.direction));
            if near <= 0. {
                continue;
            }
            let size = gout_size(gout);
            // UpdateAlpha with a clip height: fades over the half size under the line.
            let fade = ((gout.position.z - (gout.clip - size * 0.5)) / (size * 0.5).max(1e-3))
                .clamp(0., 1.);
            let (sin, cos) = gout.roll.sin_cos();
            let r = (right * cos + up * sin) * size;
            let u = (-right * sin + up * cos) * size;
            let p = gout.position;
            let [cr, cg, cb] = gout.color;
            out.push(Quad {
                material: SPLASH_MATERIAL.into(),
                positions: [p - r - u, p - r + u, p + r + u, p + r - u],
                color: [cr, cg, cb, byte(gout.alpha * fade * near * 255.)],
                uv: crate::explosion_particles::UV,
            });
        }
    }
}

/// CSimpleEmitter::UpdateScale over the gout's 2 s.
fn gout_size(gout: &Gout) -> f32 {
    gout.sizes.0 + (gout.sizes.1 - gout.sizes.0) * (gout.life / 2.).min(1.)
}
