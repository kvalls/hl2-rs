//! What holds particles to the thing that carries them: the operators, forces and constraints of
//! systems that fly or sit on a hand (`particles/vortigaunt_fx.pcf`). They follow what their
//! parameters say; the particle library itself is not in the SDK.
use super::{lerp, particle_random, ControlPoints, Particle};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem};

/// One system the scene wants on the screen this frame.
#[derive(Clone, Copy, Debug)]
pub struct Playing {
    /// Tells it from the others, from frame to frame.
    pub key: usize,
    pub system: &'static str,
    pub points: ControlPoints,
    /// StopEmission: nothing new comes, what is out lives on and still follows.
    pub stopped: bool,
}

impl Playing {
    /// A system that sits on one point.
    pub fn at(key: usize, system: &'static str, at: Vec3, stopped: bool) -> Self {
        let points = ControlPoints {
            origin: at,
            model_min: at,
            model_max: at,
        };
        Self {
            key,
            system,
            points,
            stopped,
        }
    }
}

/// Movement Lock to Bone: young particles ride with the model; the lock fades out between the
/// lifetime fractions "lifetime fade start" and "... end".
pub(super) fn lock_to_bone(op: &Operator, particles: &mut [Particle], moved: Vec3, t: f32) {
    let (start, end) = (
        op.float("lifetime fade start").unwrap_or(0.),
        op.float("lifetime fade end").unwrap_or(0.),
    );
    for p in particles.iter_mut().filter(|_| moved != Vec3::ZERO) {
        let f = (t - p.created) / p.life.max(1e-3);
        let lock = if end > start {
            1. - ((f - start) / (end - start)).clamp(0., 1.)
        } else {
            f32::from(u8::from(f < end))
        };
        p.position += moved * lock;
        p.previous += moved * lock;
    }
}

/// Movement Lock to Control Point: a particle goes where the point goes, and is let go between
/// its own start and end, parts of its life (the vortigaunt's: never).
pub(super) fn lock_to_point(
    op: &Operator,
    index: usize,
    particles: &mut [Particle],
    moved: Vec3,
    t: f32,
) {
    if moved == Vec3::ZERO {
        return;
    }
    let range = |name: &str| {
        let value = |end: &str| op.float(&format!("{name}_fadeout_{end}")).unwrap_or(1.);
        ["min", "max", "exponent"].map(value)
    };
    let (starts, ends) = (range("start"), range("end"));
    for p in particles {
        let pick = |[min, max, exponent]: [f32; 3], salt: usize| {
            lerp(min, max, particle_random(p.seed, salt).powf(exponent))
        };
        let (start, end) = (pick(starts, index), pick(ends, index + 1000));
        let life = (t - p.created) / p.life.max(1e-3);
        let held = if life < start || end <= start {
            1.
        } else {
            1. - ((life - start) / (end - start)).clamp(0., 1.)
        };
        p.position += moved * held;
        p.previous += moved * held;
    }
}

/// Oscillate Scalar of the rotation (field 4, in radians): a particle turns at its own rate, times
/// a cosine that runs with its life. False for another field.
pub(super) fn oscillate(
    op: &Operator,
    index: usize,
    particles: &mut [Particle],
    (t, dt): (f32, f32),
) -> bool {
    if op.int("oscillation field") != Some(4) {
        return false;
    }
    let range = |name: &str| {
        let value = |end: &str| op.float(&format!("oscillation {name} {end}")).unwrap_or(0.);
        (value("min"), value("max"))
    };
    let (rates, frequencies) = (range("rate"), range("frequency"));
    let multiplier = op.float("oscillation multiplier").unwrap_or(2.);
    let phase = op.float("oscillation start phase").unwrap_or(0.5);
    let of_life = op.int("proportional 0/1").unwrap_or(1) != 0;
    for p in particles {
        let age = t - p.created;
        let age = if of_life { age / p.life.max(1e-3) } else { age };
        let rate = lerp(rates.0, rates.1, particle_random(p.seed, index));
        let often = particle_random(p.seed, index + 1000);
        let turns = multiplier * lerp(frequencies.0, frequencies.1, often) * age + phase;
        p.rotation += (rate * (std::f32::consts::PI * turns).cos() * dt).to_degrees();
    }
    true
}

/// Pull towards control point, a force that falls off with a power of the distance, then Constrain
/// distance to control point.
pub(super) fn draw_in(def: &ParticleSystem, particles: &mut [Particle], center: Vec3, dt: f32) {
    let pulls = def.forces.iter();
    for f in pulls.filter(|f| f.function == "Pull towards control point") {
        let amount = f.float("amount of force").unwrap_or(0.);
        let falloff = f.float("falloff power").unwrap_or(2.);
        for p in particles.iter_mut() {
            let way = center - p.position;
            let far = way.length();
            if far > 1e-3 {
                p.position += way / far * amount * far.powf(-falloff) * dt * dt;
            }
        }
    }
    let limits = def.constraints.iter();
    for c in limits.filter(|c| c.function == "Constrain distance to control point") {
        let least = c.float("minimum distance").unwrap_or(0.);
        let most = c.float("maximum distance").unwrap_or(100.).max(least);
        for p in particles.iter_mut() {
            let way = p.position - center;
            p.position = center + way.normalize_or_zero() * way.length().clamp(least, most);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pcf_runtime::{load, Runtime, CHARGE_TOKEN, HAND_GLOW};

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn a_vortigaunts_charge_flies_as_one_and_goes_out_where_it_arrived() {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let (library, errors) = load(&vfs);
        assert!(errors.is_empty(), "{errors:?}");
        for system in [CHARGE_TOKEN, HAND_GLOW] {
            let mut runtime = Runtime::default();
            let at = |x: f32| Playing::at(3, system, Vec3::new(x, 0., 40.), false).points;
            let mut x = 0.;
            for _ in 0..200 {
                x += 320. * 0.015;
                runtime.start(3, system, at(x), &library);
                runtime.simulate(0.015, &library);
            }
            assert!(runtime.diagnostics.unsupported.is_empty(), "{system}");
            assert!(runtime.diagnostics.particles > 15, "{system}");
            // Only the smoke of the charge (vortigaunt_charge_token_d) stays behind.
            let eye = Vec3::new(x, -300., 40.);
            let quads = runtime.draw(eye, Vec3::Y, &library);
            let middle = |q: &crate::projectile_visuals::Quad| {
                (q.positions[0].x + q.positions[2].x) * 0.5 - x
            };
            let near = quads.iter().filter(|q| middle(q).abs() < 4.).count();
            let behind = quads.iter().filter(|q| middle(q) < -4.).count();
            assert!(near > 15, "{system}: {near}");
            assert_eq!(behind > 0, system == CHARGE_TOKEN, "{system}: {behind}");
            // Arrived: nothing new, and what is out still follows until it has faded.
            runtime.stop(3);
            assert!(runtime.follow(3, at(x + 50.)));
            runtime.simulate(0.015, &library);
            let quads = runtime.draw(eye, Vec3::Y, &library);
            assert!(quads.iter().any(|q| (middle(q) - 50.).abs() < 4.));
            for _ in 0..300 {
                runtime.simulate(0.015, &library);
            }
            assert!(runtime.owners().is_empty(), "{system}");
        }
    }
}
