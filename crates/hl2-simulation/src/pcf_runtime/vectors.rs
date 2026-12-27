//! Operators that move or colour particles by waves and noise (particles/skybox_smoke.pcf and the
//! other Episode Two files). Vector fields: 0 position, 6 colour.
use super::{lerp, noise, particle_random, Particle};
use glam::Vec3;
use source_assets::pcf::Operator;

/// A scalar field of a particle, in the units of the definitions: radii, degrees, 0 to 1.
fn field(p: &mut Particle, number: i32) -> Option<&mut f32> {
    Some(match number {
        1 => &mut p.life,
        3 => &mut p.radius,
        4 => &mut p.rotation,
        7 => &mut p.alpha,
        10 => &mut p.trail,
        12 => &mut p.yaw,
        _ => return None,
    })
}

/// Oscillate Vector: each axis goes at its own rate x sin((frequency x time x multiplier + phase)
/// x pi). A place moves at that speed, whatever the frame rate.
pub(super) fn oscillate(op: &Operator, index: usize, particles: &mut [Particle], t: f32, dt: f32) {
    let range = |low: &str, high: &str, default: f32| {
        [low, high].map(|name| op.vector(name).unwrap_or(Vec3::splat(default)))
    };
    let rates = range("oscillation rate min", "oscillation rate max", 0.);
    let frequencies = range("oscillation frequency min", "oscillation frequency max", 1.);
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let starts = [get("start time min", 0.), get("start time max", 0.)];
    let ends = [get("end time min", 1.), get("end time max", 1.)];
    let on = |name: &str| op.int(name).unwrap_or(1) != 0;
    let (by_life, window_by_life) = (on("proportional 0/1"), on("start/end proportional"));
    let multiplier = get("oscillation multiplier", 2.);
    let phase = get("oscillation start phase", 0.5);
    let color = op.int("oscillation field").unwrap_or(0) == 6;
    for p in particles {
        let age = t - p.created;
        let part = age / p.life.max(1e-3);
        let random =
            |salt: u32| particle_random(p.seed.wrapping_add(salt.wrapping_mul(0x632b_e5ab)), index);
        let window = if window_by_life { part } else { age };
        if window < lerp(starts[0], starts[1], random(6))
            || window >= lerp(ends[0], ends[1], random(7))
        {
            continue;
        }
        let time = if by_life { part } else { age };
        let step = Vec3::from_array(std::array::from_fn(|i| {
            let rate = lerp(rates[0][i], rates[1][i], random(i as u32));
            let frequency = lerp(frequencies[0][i], frequencies[1][i], random(3 + i as u32));
            rate * ((frequency * time * multiplier + phase) * std::f32::consts::PI).sin() * dt
        }));
        if color {
            p.color = (p.color + step).clamp(Vec3::ZERO, Vec3::ONE);
        } else {
            p.position += step;
            p.previous += step;
        }
    }
}

/// Noise Vector: the colour of a particle is that of the place it is at.
pub(super) fn noise_vector(op: &Operator, particles: &mut [Particle]) {
    let scale = op.float("noise coordinate scale").unwrap_or(0.1);
    let low = op.vector("output minimum").unwrap_or_default();
    let high = op.vector("output maximum").unwrap_or(Vec3::ONE);
    if op.int("output field").unwrap_or(6) != 6 {
        return;
    }
    for p in particles {
        let at = p.position * scale;
        let part = [0., 171.5, 913.25].map(|apart| noise::noise(at + apart) * 0.5 + 0.5);
        p.color = low + (high - low) * Vec3::from_array(part);
    }
}

/// Noise Scalar: the same for one number. A roll is given in radians here.
pub(super) fn noise_scalar(op: &Operator, particles: &mut [Particle]) {
    let scale = op.float("noise coordinate scale").unwrap_or(0.1);
    let low = op.float("output minimum").unwrap_or(0.);
    let high = op.float("output maximum").unwrap_or(1.);
    let number = op.int("output field").unwrap_or(3);
    let unit = if number == 4 { 1f32.to_degrees() } else { 1. };
    for p in particles {
        let v = lerp(low, high, noise::noise(p.position * scale) * 0.5 + 0.5);
        if let Some(out) = field(p, number) {
            *out = v * unit;
        }
    }
}

/// Remap Scalar: one field follows another.
pub(super) fn remap_scalar(op: &Operator, particles: &mut [Particle], t: f32) {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let (from, to) = (get("input minimum", 0.), get("input maximum", 1.));
    let (low, high) = (get("output minimum", 0.), get("output maximum", 1.));
    let input = op.int("input field").unwrap_or(7);
    let output = op.int("output field").unwrap_or(3);
    for p in particles {
        let age = t - p.created;
        let value = match input {
            8 => p.created,
            // The particle's age stands in for the fields that nobody reads here.
            _ => field(p, input).map_or(age, |v| *v),
        };
        let f = ((value - from) / (to - from).max(1e-6)).clamp(0., 1.);
        if let Some(out) = field(p, output) {
            *out = lerp(low, high, f);
        }
    }
}
