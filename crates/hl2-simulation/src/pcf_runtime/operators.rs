//! The operators on live particles: which one a definition's function name is, and those that
//! change a particle over its life.
use super::{bias, fire_ops, held, lerp, particle_random, smooth, splash_ops, strength, vectors};
use super::{Frame, Particle, Runtime};
use glam::Vec3;
use source_assets::pcf::Operator;

impl Runtime {
    /// Runs one operator of a system on its particles.
    pub(super) fn operate(
        &mut self,
        op: &Operator,
        index: usize,
        particles: &mut Vec<Particle>,
        forces: &[Operator],
        random: Vec3,
        frame: &Frame,
    ) {
        let (t, dt) = (frame.t, frame.dt);
        let strength = strength(op, t);
        if strength <= 0. {
            return;
        }
        match op.function.as_str() {
            "Movement Basic" => fire_ops::movement(particles, op, forces, random, frame),
            "Lifespan Decay" => particles.retain(|p| t - p.created < p.life),
            "Radius Scale" => radius_scale(op, particles, t),
            "Color Fade" => color_fade(op, particles, t),
            "Alpha Fade In Random" => fade_in(op, index, particles, t),
            "Alpha Fade Out Random" => fade_out(op, index, particles, t),
            "Movement Lock to Bone" => held::lock_to_bone(op, particles, frame),
            "Movement Lock to Control Point" => held::lock_to_point(op, index, particles, frame),
            "Movement Dampen Relative to Control Point" => held::dampen(op, particles, frame),
            "Remap Distance to Control Point to Scalar" => remap_distance(op, particles, frame),
            "Cull when crossing plane" => splash_ops::cull_plane(op, particles, frame),
            "Oscillate Scalar" => self.oscillate(op, index, particles, t, dt * strength),
            "Oscillate Vector" => vectors::oscillate(op, index, particles, t, dt * strength),
            "Noise Vector" => vectors::noise_vector(op, particles),
            "Noise Scalar" => vectors::noise_scalar(op, particles),
            "Remap Scalar" => vectors::remap_scalar(op, particles, t),
            "Alpha Fade and Decay" => fire_ops::fade_and_decay(op, particles, t),
            "Rotation Spin Roll" => fire_ops::spin(op, "spin", particles, t, dt * strength),
            "Rotation Spin Yaw" => fire_ops::spin(op, "yaw", particles, t, dt * strength),
            "Cull Random" => fire_ops::cull(op, index, particles, t),
            // Done with the points themselves (`points`).
            "Set Control Point Positions" | "Set child control points from particle positions" => {}
            other => self.unsupported(other),
        }
    }
}

/// Radius Scale: only particles whose life fraction is in [start, end) change; easing replaces
/// the bias.
fn radius_scale(op: &Operator, particles: &mut [Particle], t: f32) {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let (start, end) = (get("start_time", 0.), get("end_time", 1.));
    let (from, to) = (get("radius_start_scale", 1.), get("radius_end_scale", 1.));
    let b = get("scale_bias", 0.5);
    let ease = op.int("ease_in_and_out").unwrap_or(0) != 0;
    if start >= end {
        return;
    }
    for p in particles.iter_mut().filter(|p| p.life > 0.) {
        let life = (t - p.created) / p.life.max(1e-3);
        if (start..end).contains(&life) {
            let f = (life - start) / (end - start);
            let f = if ease { smooth(f) } else { bias(f, b) };
            p.radius = p.initial_radius * lerp(from, to, f);
        }
    }
}

/// Color Fade, which does nothing when its start is its end.
fn color_fade(op: &Operator, particles: &mut [Particle], t: f32) {
    let [r, g, b, _] = op.color("color_fade").unwrap_or([255; 4]).map(f32::from);
    let target = Vec3::new(r, g, b) / 255.;
    let start = op.float("fade_start_time").unwrap_or(0.);
    let end = op.float("fade_end_time").unwrap_or(1.);
    let ease = op.int("ease_in_and_out").unwrap_or(0) != 0;
    if start == end {
        return;
    }
    for p in particles.iter_mut().filter(|p| p.life > 0.) {
        let f = ((t - p.created) / p.life - start) / (end - start);
        let f = f.clamp(0., 1.);
        p.color = (p.initial_color).lerp(target, if ease { smooth(f) } else { f });
    }
}

/// A particle's own fade time, r^exponent x (max - min) + min, and whether times are parts of
/// its life.
struct FadeTime {
    range: [f32; 2],
    exponent: f32,
    proportional: bool,
}

impl FadeTime {
    fn new(op: &Operator, [min, max, exponent]: [&str; 3]) -> Self {
        Self {
            range: [min, max].map(|name| op.float(name).unwrap_or(0.25)),
            exponent: op.float(exponent).unwrap_or(1.),
            proportional: op.int("proportional 0/1").unwrap_or(1) != 0,
        }
    }
    fn of(&self, p: &Particle, index: usize) -> f32 {
        let r = particle_random(p.seed, index).powf(self.exponent);
        lerp(self.range[0], self.range[1], r)
    }
    /// A particle's age, and how old it gets.
    fn age(&self, p: &Particle, t: f32) -> (f32, f32) {
        if self.proportional {
            ((t - p.created) / p.life.max(1e-3), 1.)
        } else {
            (t - p.created, p.life)
        }
    }
}

/// Alpha Fade In Random: eased, or f^"fade in curve exponent" when that is set.
fn fade_in(op: &Operator, index: usize, particles: &mut [Particle], t: f32) {
    let time = FadeTime::new(
        op,
        [
            "fade in time min",
            "fade in time max",
            "fade in time exponent",
        ],
    );
    let curve = op.float("fade in curve exponent").unwrap_or(0.);
    for p in particles {
        let span = time.of(p, index);
        let (age, _) = time.age(p, t);
        if span > 0. && age < span {
            let f = (age / span).clamp(0., 1.);
            let f = if curve == 0. {
                smooth(f)
            } else {
                f.powf(curve)
            };
            p.alpha = p.initial_alpha * f;
        }
    }
}

/// Alpha Fade Out Random: eased with "ease in and out" (default 1), else by "fade bias".
fn fade_out(op: &Operator, index: usize, particles: &mut [Particle], t: f32) {
    let time = FadeTime::new(
        op,
        [
            "fade out time min",
            "fade out time max",
            "fade out time exponent",
        ],
    );
    let ease = op.int("ease in and out").unwrap_or(1) != 0;
    let fade_bias = op.float("fade bias").unwrap_or(0.5);
    for p in particles {
        let span = time.of(p, index);
        let (age, life) = time.age(p, t);
        let start = life - span;
        if span > 0. && start < age {
            let f = ((age - start) / span).clamp(0., 1.);
            let f = if ease { smooth(f) } else { bias(f, fade_bias) };
            p.alpha = (p.initial_alpha * (1. - f)).max(0.);
        }
    }
}

fn remap_distance(op: &Operator, particles: &mut [Particle], frame: &Frame) {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let (near, far) = (get("distance minimum", 0.), get("distance maximum", 1.));
    let (low, high) = (get("output minimum", 0.), get("output maximum", 1.));
    let field = op.int("output field").unwrap_or(7);
    let center = frame.point_of(op).origin;
    for p in particles {
        let f = (p.position.distance(center) - near) / (far - near).max(1e-3);
        let v = lerp(low, high, f.clamp(0., 1.));
        match field {
            7 => p.alpha = p.initial_alpha * v,
            3 => p.radius = p.initial_radius * v,
            _ => {}
        }
    }
}
