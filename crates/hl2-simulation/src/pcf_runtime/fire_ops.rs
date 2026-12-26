//! Operators, initializers and forces the env_fire systems (hl2 particles/fire_01.pcf:
//! env_fire_{tiny,small,medium,large}[_smoke] and their children) use, and Movement
//! Basic with its forces. Like the rest of the runtime these follow the PCF parameters'
//! meaning and the SDK's particle attributes (public/particles/particles.h); the
//! particle library's operator code is not in the SDK and none of this is
//! native-verified. Time windows are fractions of the particle's life unless a flag says
//! otherwise; per-particle randoms come from the particle's random table
//! (`particle_random`), so one particle keeps its rate, frequency and cull decision.
use super::{lerp, particle_random, Particle, Runtime};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem};

/// One of several independent per-particle randoms of one operator.
fn salted(seed: u32, operator: usize, salt: u32) -> f32 {
    particle_random(seed.wrapping_add(salt.wrapping_mul(0x632b_e5ab)), operator)
}

/// The particle's age in seconds and as a fraction of its life.
fn ages(p: &Particle, t: f32) -> (f32, f32) {
    let age = t - p.created;
    (age, age / p.life.max(1e-3))
}

/// The sum of this tick's "random force" forces (one draw per system and tick, as
/// before); "twist around axis" is per particle and applied in `movement`, the pull towards
/// a control point in [`super::held`]. Any other force is counted as unsupported.
pub(super) fn random_forces(runtime: &mut Runtime, def: &ParticleSystem) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for f in &def.forces {
        match f.function.as_str() {
            "random force" => {
                let (min, max) = (
                    f.vector("min force").unwrap_or_default(),
                    f.vector("max force").unwrap_or_default(),
                );
                sum += Vec3::new(
                    lerp(min.x, max.x, runtime.random()),
                    lerp(min.y, max.y, runtime.random()),
                    lerp(min.z, max.z, runtime.random()),
                );
            }
            "twist around axis" | "Pull towards control point" => {}
            other => runtime.unsupported(other),
        }
    }
    sum
}

/// "twist around axis": a force of "amount of force" along axis x (position - CP0),
/// normalized, so particles swirl around the axis through the control point. Object
/// local axes ("object local space axis 0/1") are not supported (the world axis is used:
/// every env_fire system sets 0).
fn twists(forces: &[Operator]) -> Option<(Vec3, f32)> {
    let mut twist = forces
        .iter()
        .filter(|f| f.function == "twist around axis")
        .map(|f| {
            let axis = f.vector("twist axis").unwrap_or(Vec3::Z);
            (axis, f.float("amount of force").unwrap_or(0.))
        });
    let first = twist.next()?;
    // Every installed system has at most one; more would need a list.
    Some(first)
}

/// The twist force at `position` around the axis through `origin`.
fn twist((axis, amount): (Vec3, f32), position: Vec3, origin: Vec3) -> Vec3 {
    axis.cross(position - origin).normalize_or_zero() * amount
}

/// Movement Basic: Verlet integration of gravity plus the forces.
pub(super) fn movement(
    particles: &mut [Particle],
    op: &Operator,
    forces: &[Operator],
    random: Vec3,
    origin: Vec3,
    (dt, ratio): (f32, f32),
) {
    let gravity = op.vector("gravity").unwrap_or_default() + random;
    // Retail C_OP_BasicMovement: drag normalized to 30 steps a second,
    // exp(log(1 - drag) x 30 x dt), times dt / previous dt (`ratio`, 1 on the first step):
    // the Verlet step keeps the speed when the frame time changes.
    let drag = op.float("drag").unwrap_or(0.).clamp(0., 1.);
    let keep = (1. - drag).powf(30. * dt) * ratio;
    let twist_force = twists(forces);
    for p in particles {
        let swirl = twist_force.map_or(Vec3::ZERO, |t| twist(t, p.position, origin));
        let acceleration = gravity + swirl;
        let velocity = (p.position - p.previous) * keep;
        p.previous = p.position;
        p.position += velocity + acceleration * dt * dt;
    }
}

impl Runtime {
    /// The live-particle operators of this module; anything else is unsupported.
    pub(super) fn operate(
        &mut self,
        op: &Operator,
        op_index: usize,
        particles: &mut Vec<Particle>,
        t: f32,
        dt: f32,
    ) {
        match op.function.as_str() {
            "Oscillate Scalar" => self.oscillate(op, op_index, particles, t, dt),
            "Alpha Fade and Decay" => fade_and_decay(op, particles, t),
            "Rotation Spin Roll" => spin(op, particles, t, dt),
            "Cull Random" => cull(op, op_index, particles, t),
            other => self.unsupported(other),
        }
    }
    /// Oscillate Scalar: field += rate x sin((frequency x time x multiplier + phase) x pi)
    /// x dt while the particle is inside [start, end). Rate and frequency are drawn per
    /// particle from [min, max]; time is the life fraction when "proportional 0/1",
    /// seconds otherwise; the window is in life fractions when "start/end proportional",
    /// seconds otherwise. Fields: 3 radius, 4 roll (stored in radians by the particle
    /// library, so the rate is converted to this runtime's degrees), 7 alpha.
    fn oscillate(
        &mut self,
        op: &Operator,
        op_index: usize,
        particles: &mut [Particle],
        t: f32,
        dt: f32,
    ) {
        let field = op.int("oscillation field").unwrap_or(7);
        if !matches!(field, 3 | 4 | 7) {
            self.unsupported("Oscillate Scalar field");
            return;
        }
        let range = |(min, max): (&str, &str), default: f32| {
            (
                op.float(min).unwrap_or(default),
                op.float(max).unwrap_or(default),
            )
        };
        let rate = range(("oscillation rate min", "oscillation rate max"), 0.);
        let frequency = range(
            ("oscillation frequency min", "oscillation frequency max"),
            1.,
        );
        let start = range(("start time min", "start time max"), 0.);
        let end = range(("end time min", "end time max"), 1.);
        let proportional = op.int("proportional 0/1").unwrap_or(1) != 0;
        let window_proportional = op.int("start/end proportional").unwrap_or(1) != 0;
        let multiplier = op.float("oscillation multiplier").unwrap_or(2.);
        let phase = op.float("oscillation start phase").unwrap_or(0.5);
        for p in particles {
            let (age, fraction) = ages(p, t);
            let window = if window_proportional { fraction } else { age };
            let draw = |salt, (lo, hi): (f32, f32)| lerp(lo, hi, salted(p.seed, op_index, salt));
            if window < draw(2, start) || window >= draw(3, end) {
                continue;
            }
            let time = if proportional { fraction } else { age };
            let wave =
                ((draw(1, frequency) * time * multiplier + phase) * std::f32::consts::PI).sin();
            let delta = draw(0, rate) * wave * dt;
            match field {
                3 => p.radius += delta,
                4 => p.rotation += delta.to_degrees(),
                _ => p.alpha += delta,
            }
        }
    }
    /// The initializers of this module; anything else is unsupported.
    pub(super) fn initialize_more(&mut self, op: &Operator, r: f32, p: &mut Particle) {
        match op.function.as_str() {
            // Lifetime Pre-Age Noise: the particle starts already aged by a fraction of
            // its life in ["start age minimum", "start age maximum"] (a uniform draw
            // stands in for the noise field, like the other noise operators; with
            // "absolute value" the draw is |2r - 1|, inverted by "invert absolute
            // value"). Runs after the lifetime initializers in every env_fire system.
            "Lifetime Pre-Age Noise" => {
                let mut n = r;
                if op.int("absolute value").unwrap_or(0) != 0 {
                    n = (2. * r - 1.).abs();
                    if op.int("invert absolute value").unwrap_or(0) != 0 {
                        n = 1. - n;
                    }
                }
                let (min, max) = (
                    op.float("start age minimum").unwrap_or(0.),
                    op.float("start age maximum").unwrap_or(1.),
                );
                p.created -= p.life * lerp(min, max, n);
            }
            // Sequence Two Random sets the second sequence (SpriteCard's dual sequence,
            // blended with "second sequence animation rate"). Approximation: a quad has
            // one UV rect here, so only the first sequence (Sequence Random) is drawn and
            // this initializer changes nothing.
            "Sequence Two Random" => {}
            _ => self.initialize_splash(op, r, p),
        }
    }
}

/// Alpha Fade and Decay: alpha = initial alpha x a ramp from "start_alpha" to 1 over
/// [start_fade_in_time, end_fade_in_time], then from 1 to "end_alpha" over
/// [start_fade_out_time, end_fade_out_time] (life fractions); the particle dies at the
/// end of its life (these systems have no Lifespan Decay).
fn fade_and_decay(op: &Operator, particles: &mut Vec<Particle>, t: f32) {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let (start_alpha, end_alpha) = (get("start_alpha", 1.), get("end_alpha", 0.));
    let fade_in = (get("start_fade_in_time", 0.), get("end_fade_in_time", 0.5));
    let fade_out = (
        get("start_fade_out_time", 0.5),
        get("end_fade_out_time", 1.),
    );
    let ramp =
        |f: f32, (start, end): (f32, f32)| ((f - start) / (end - start).max(1e-6)).clamp(0., 1.);
    particles.retain_mut(|p| {
        let (_, f) = ages(p, t);
        if p.life <= 0. || f >= 1. {
            return false;
        }
        let scale = if f < fade_in.1 {
            lerp(start_alpha, 1., ramp(f, fade_in))
        } else if f >= fade_out.0 {
            lerp(1., end_alpha, ramp(f, fade_out))
        } else {
            1.
        };
        p.alpha = p.initial_alpha * scale;
        true
    });
}

/// Rotation Spin Roll: roll += "spin_rate_degrees" per second; with a "spin_stop_time"
/// (seconds) the rate eases linearly to "spin_rate_min" by then.
fn spin(op: &Operator, particles: &mut [Particle], t: f32, dt: f32) {
    let rate = op.float("spin_rate_degrees").unwrap_or(0.);
    let min = op.float("spin_rate_min").unwrap_or(0.);
    let stop = op.float("spin_stop_time").unwrap_or(0.);
    for p in particles {
        let rate = if stop > 0. {
            lerp(rate, min, (ages(p, t).0 / stop).clamp(0., 1.))
        } else {
            rate
        };
        p.rotation += rate * dt;
    }
}

/// Cull Random: a fraction "Cull Percentage" of the particles dies, each at its own
/// time in ["Cull Start Time", "Cull End Time"] (life fractions, spread by r^"Cull Time
/// Exponent"). The decision is drawn once per particle, so the culled fraction does not
/// depend on the tick rate.
fn cull(op: &Operator, op_index: usize, particles: &mut Vec<Particle>, t: f32) {
    let start = op.float("Cull Start Time").unwrap_or(0.);
    let end = op.float("Cull End Time").unwrap_or(1.);
    let exponent = op.float("Cull Time Exponent").unwrap_or(1.);
    let percentage = op.float("Cull Percentage").unwrap_or(0.5);
    particles.retain(|p| {
        if salted(p.seed, op_index, 0) >= percentage {
            return true;
        }
        let at = lerp(start, end, salted(p.seed, op_index, 1).powf(exponent));
        ages(p, t).1 < at
    });
}

#[cfg(test)]
mod tests;
