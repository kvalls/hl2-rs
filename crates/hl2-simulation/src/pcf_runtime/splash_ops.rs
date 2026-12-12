//! What particles/water_impact.pcf's slime splashes add: ownerless one-shot effects
//! (DispatchParticleEffect at a point, removed once every emitter has fired and every
//! particle died), `emit_instantaneously`, `Rotation Yaw Random` and `Cull when crossing
//! plane`. `Trail Length Random` only feeds trail renderers, so under
//! render_animated_sprites it changes nothing. `Color Random`'s `tint_perc` (blending with
//! the lighting at the particle) is not applied.
use super::{lerp, ControlPoints, Effect, Instance, Library, Particle, Runtime, View};
use glam::Vec3;
use source_assets::pcf::{Operator, ParticleSystem};

impl Runtime {
    /// DispatchParticleEffect(system, origin): runs once, then goes away.
    pub fn dispatch(&mut self, system: &str, origin: Vec3, library: &Library) {
        if let Some(instance) = Self::instance(library, system, 0.) {
            self.one_shots.push(Effect {
                instance,
                points: ControlPoints {
                    origin,
                    model_min: origin,
                    model_max: origin,
                },
                stopped: false,
                moved: Vec3::ZERO,
                awake: library.sleep_time(system),
            });
        }
    }
    pub(super) fn simulate_one_shots(&mut self, dt: f32, library: &Library, view: Option<&View>) {
        if self.one_shots.is_empty() {
            return;
        }
        let mut shots = std::mem::take(&mut self.one_shots);
        for effect in &mut shots {
            self.step(effect, dt, library, view);
        }
        shots.retain(|e| !spent(&e.instance, library));
        self.one_shots = shots;
    }
    /// How many particles the system's emitters start this step: emit_continuously at
    /// `emission_rate` per second inside its window, emit_instantaneously once.
    pub(super) fn emit(
        &mut self,
        def: &ParticleSystem,
        instance: &mut Instance,
        t: f32,
        dt: f32,
    ) -> usize {
        let mut new = 0;
        for (index, emitter) in def.emitters.iter().enumerate() {
            if emitter.function != "emit_continuously" {
                new += self.emit_more(emitter, index, t, &mut instance.bursts);
                continue;
            }
            let start = emitter.float("emission_start_time").unwrap_or(0.);
            let duration = emitter.float("emission_duration").unwrap_or(0.);
            let rate = emitter.float("emission_rate").unwrap_or(0.);
            if t < start || duration > 0. && t > start + duration {
                continue;
            }
            instance.emitted += rate * dt;
            let whole = instance.emitted.floor();
            instance.emitted -= whole;
            new += whole as usize;
        }
        new
    }
    /// Position Within Sphere Random: a random direction scaled per axis by
    /// `distance_bias`, `distance_min` to `distance_max` from control point 0.
    pub(super) fn in_sphere(&mut self, op: &Operator, r: f32, origin: Vec3) -> Vec3 {
        let (dmin, dmax) = (
            op.float("distance_min").unwrap_or(0.),
            op.float("distance_max").unwrap_or(0.),
        );
        let dir = Vec3::new(r, self.random(), self.random()) * 2. - Vec3::ONE;
        let bias = op.vector("distance_bias").unwrap_or(Vec3::ONE);
        origin + dir.normalize_or(Vec3::Z) * bias * lerp(dmin, dmax, self.random())
    }
    /// Emitters other than emit_continuously: how many particles start now.
    /// emit_instantaneously emits `num_to_emit` once, at `emission_start_time`.
    fn emit_more(&mut self, emitter: &Operator, index: usize, t: f32, bursts: &mut u32) -> usize {
        if emitter.function != "emit_instantaneously" || index >= 32 {
            self.unsupported(&emitter.function);
            return 0;
        }
        let start = emitter.float("emission_start_time").unwrap_or(0.);
        if t < start || *bursts & 1 << index != 0 {
            return 0;
        }
        *bursts |= 1 << index;
        emitter.int("num_to_emit").unwrap_or(100).max(0) as usize
    }
    /// Initializers of this module; anything else is unsupported.
    pub(super) fn initialize_splash(&mut self, op: &Operator, r: f32, p: &mut Particle) {
        match op.function.as_str() {
            "Rotation Yaw Random" => {
                let exponent = op.float("yaw_random_exponent").unwrap_or(1.);
                p.yaw = op.float("yaw_initial").unwrap_or(0.)
                    + lerp(
                        op.float("yaw_offset_min").unwrap_or(0.),
                        op.float("yaw_offset_max").unwrap_or(360.),
                        r.powf(exponent),
                    );
            }
            "Trail Length Random" => {}
            other => self.unsupported(other),
        }
    }
}

/// Cull when crossing plane: particles behind the plane through control point 0, moved
/// `Cull plane offset` along `Plane Normal`, are removed.
pub(super) fn cull_plane(op: &Operator, points: &ControlPoints, particles: &mut Vec<Particle>) {
    let normal = op.vector("Plane Normal").unwrap_or(Vec3::Z);
    let point = points.origin + normal * op.float("Cull plane offset").unwrap_or(0.);
    particles.retain(|p| (p.position - point).dot(normal) >= 0.);
}

/// Whether a one-shot is over: every emitter done and no particle left, children included.
fn spent(instance: &Instance, library: &Library) -> bool {
    let Some(def) = library.systems.get(&instance.system) else {
        return true;
    };
    let t = instance.time - instance.delay;
    let emitted = def
        .emitters
        .iter()
        .enumerate()
        .all(|(i, e)| match e.function.as_str() {
            "emit_instantaneously" => i >= 32 || instance.bursts & 1 << i != 0,
            "emit_continuously" => {
                let start = e.float("emission_start_time").unwrap_or(0.);
                let duration = e.float("emission_duration").unwrap_or(0.);
                duration > 0. && t > start + duration
            }
            _ => true,
        });
    emitted && instance.particles.is_empty() && instance.children.iter().all(|c| spent(c, library))
}

#[cfg(test)]
mod tests;
