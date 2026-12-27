//! What holds particles to the thing that carries them: the operators, forces and constraints of
//! systems that fly or sit on a hand (`particles/vortigaunt_fx.pcf`). They follow what their
//! parameters say; the particle library itself is not in the SDK.
use super::{lerp, particle_random, paths, point_number, strength};
use super::{ControlPoints, Frame, Particle, Runtime};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem};

/// One system the scene wants on the screen this frame.
#[derive(Clone, Copy, Debug)]
pub struct Playing<'a> {
    /// Tells it from the others, from frame to frame.
    pub key: usize,
    pub system: &'a str,
    pub points: ControlPoints,
    /// StopEmission: nothing new comes, what is out lives on and still follows.
    pub stopped: bool,
    /// The map's own (`info_particle_system`), and whether it stands in the miniature sky.
    pub placed: bool,
    pub sky: bool,
}

impl<'a> Playing<'a> {
    pub fn new(key: usize, system: &'a str, points: ControlPoints) -> Self {
        Self {
            key,
            system,
            points,
            stopped: false,
            placed: false,
            sky: false,
        }
    }
    /// A system that sits on one point.
    pub fn at(key: usize, system: &'a str, at: Vec3, stopped: bool) -> Self {
        Self {
            stopped,
            ..Self::new(key, system, ControlPoints::at(at))
        }
    }
}

/// Movement Lock to Bone: young particles ride with the model; the lock fades out between the
/// lifetime fractions "lifetime fade start" and "... end".
pub(super) fn lock_to_bone(op: &Operator, particles: &mut [Particle], frame: &Frame) {
    let (moved, t) = (frame.moved(point_number(op)), frame.t);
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
    frame: &Frame,
) {
    let (moved, t) = (frame.moved(point_number(op)), frame.t);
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

/// Movement Dampen Relative to Control Point: within "falloff range" of the point a particle
/// slows down, the more the nearer it is, by the "dampen scale" power of its share of the range.
pub(super) fn dampen(op: &Operator, particles: &mut [Particle], frame: &Frame) {
    let range = op.float("falloff range").unwrap_or(100.).max(1e-3);
    let power = op.float("dampen scale").unwrap_or(1.);
    let center = frame.point_of(op).origin;
    for p in particles {
        let part = p.position.distance(center) / range;
        if part < 1. {
            p.position = p.previous + (p.position - p.previous) * part.powf(power);
        }
    }
}

/// Pull towards control point, a force that falls off with a power of the distance.
pub(super) fn pull(def: &ParticleSystem, particles: &mut [Particle], frame: &Frame) {
    let pulls = def.forces.iter();
    for f in pulls.filter(|f| f.function == "Pull towards control point") {
        let amount = f.float("amount of force").unwrap_or(0.) * strength(f, frame.t);
        let falloff = f.float("falloff power").unwrap_or(2.);
        let center = frame.point_of(f).origin;
        for p in particles.iter_mut() {
            let way = center - p.position;
            let far = way.length();
            if far > 1e-3 {
                p.position += way / far * amount * far.powf(-falloff) * frame.dt * frame.dt;
            }
        }
    }
}

impl Runtime {
    /// The constraints of a system: where its particles may be at all.
    pub(super) fn constrain(
        &mut self,
        def: &ParticleSystem,
        particles: &mut [Particle],
        frame: &Frame,
    ) {
        for op in &def.constraints {
            match op.function.as_str() {
                "Constrain distance to control point" => {
                    keep_distance(op, particles, frame.point_of(op).origin);
                }
                "Constrain distance to path between two control points" => {
                    paths::constrain(op, particles, frame);
                }
                "Prevent passing through a plane" => keep_side(op, particles, frame),
                other => self.unsupported(other),
            }
        }
    }
}

fn keep_distance(op: &Operator, particles: &mut [Particle], center: Vec3) {
    let least = op.float("minimum distance").unwrap_or(0.);
    let most = op.float("maximum distance").unwrap_or(100.).max(least);
    for p in particles {
        let way = p.position - center;
        p.position = center + way.normalize_or_zero() * way.length().clamp(least, most);
    }
}

/// Prevent passing through a plane: what is behind it is put back on it. Its point and normal
/// are the control point's unless they are "global".
fn keep_side(op: &Operator, particles: &mut [Particle], frame: &Frame) {
    let point = frame.point_of(op);
    let on = |name: &str| op.int(name).unwrap_or(0) != 0;
    let normal = op.vector("plane normal").unwrap_or(Vec3::Z);
    let normal = if on("global normal") {
        normal
    } else {
        point.rotation * normal
    };
    let normal = normal.normalize_or(Vec3::Z);
    let at = op.vector("plane point").unwrap_or_default();
    let at = if on("global origin") {
        at
    } else {
        point.origin + at
    };
    for p in particles {
        let behind = (p.position - at).dot(normal).min(0.);
        p.position -= normal * behind;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pcf_runtime::{load, Runtime, View, CHARGE_TOKEN, HAND_GLOW};

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn a_vortigaunts_charge_flies_as_one_and_goes_out_where_it_arrived() {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let (library, errors) = load(&vfs, &Default::default());
        assert!(errors.is_empty(), "{errors:?}");
        for system in [CHARGE_TOKEN, HAND_GLOW] {
            let mut runtime = Runtime::default();
            let at = |x: f32| Playing::at(3, system, Vec3::new(x, 0., 40.), false).points;
            let mut x = 0.;
            for _ in 0..200 {
                x += 320. * 0.015;
                runtime.start(3, system, at(x), &library);
                runtime.simulate(0.015, &library, None);
            }
            assert!(runtime.diagnostics.unsupported.is_empty(), "{system}");
            assert!(runtime.diagnostics.particles > 15, "{system}");
            // Only the smoke of the charge (vortigaunt_charge_token_d) stays behind.
            let view = View {
                eye: Vec3::new(x, -300., 40.),
                direction: Vec3::Y,
            };
            let quads = runtime.draw(&view, &library);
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
            runtime.simulate(0.015, &library, None);
            let quads = runtime.draw(&view, &library);
            assert!(quads.iter().any(|q| (middle(q) - 50.).abs() < 4.));
            for _ in 0..300 {
                runtime.simulate(0.015, &library, None);
            }
            assert!(runtime.owners().is_empty(), "{system}");
        }
    }
}
