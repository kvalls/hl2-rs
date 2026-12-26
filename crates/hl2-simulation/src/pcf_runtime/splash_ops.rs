//! What particles/water_impact.pcf's slime splashes add: ownerless one-shot effects
//! (DispatchParticleEffect at a point, removed once every emitter has fired and every
//! particle died), `emit_instantaneously` and `Cull when crossing plane`. `Color Random`'s
//! `tint_perc` (blending with the lighting at the particle) is not applied.
use super::{lerp, strength, ControlPoints, Frame, Instance, Library, Particle, Runtime, Views};
use glam::{Quat, Vec3};
use source_assets::pcf::{Operator, ParticleSystem};

impl Runtime {
    /// DispatchParticleEffect(system, origin): runs once, then goes away.
    pub fn dispatch(&mut self, system: &str, origin: Vec3, library: &Library) {
        let effect = Self::effect(library, system, ControlPoints::at(origin));
        self.one_shots.extend(effect);
    }
    pub(super) fn simulate_one_shots(&mut self, dt: f32, library: &Library, views: Option<&Views>) {
        if self.one_shots.is_empty() {
            return;
        }
        let mut shots = std::mem::take(&mut self.one_shots);
        for effect in &mut shots {
            self.step(effect, dt, library, views);
        }
        shots.retain(|e| !spent(&e.instance));
        self.one_shots = shots;
    }
    /// How many particles the system's emitters start this step: emit_continuously at
    /// `emission_rate` per second inside its window, emit_instantaneously once.
    pub(super) fn emit(
        &mut self,
        def: &ParticleSystem,
        (part, bursts): (&mut f32, &mut u32),
        t: f32,
        dt: f32,
    ) -> usize {
        let mut new = 0;
        for (index, emitter) in def.emitters.iter().enumerate() {
            if emitter.function != "emit_continuously" {
                new += self.emit_more(emitter, index, t, bursts);
                continue;
            }
            let start = emitter.float("emission_start_time").unwrap_or(0.);
            let duration = emitter.float("emission_duration").unwrap_or(0.);
            let rate = emitter.float("emission_rate").unwrap_or(0.);
            if t < start || duration > 0. && t > start + duration {
                continue;
            }
            *part += rate * dt * strength(emitter, t);
            let whole = part.floor();
            *part -= whole;
            new += whole as usize;
        }
        new
    }
    /// Position Within Sphere Random: a random direction scaled per axis by `distance_bias`
    /// (one-sided where `distance_bias_absolute_value` says so), `distance_min` to
    /// `distance_max` from the control point; and the speed it starts with, outwards and along
    /// the control point's own axes.
    pub(super) fn in_sphere(&mut self, op: &Operator, r: f32, rotation: Quat) -> (Vec3, Vec3) {
        let get = |name: &str| op.float(name).unwrap_or(0.);
        let vector = |name: &str| op.vector(name).unwrap_or_default();
        let dir = Vec3::new(r, self.random(), self.random()) * 2. - Vec3::ONE;
        let bias = op.vector("distance_bias").unwrap_or(Vec3::ONE);
        let mut dir = dir.normalize_or(Vec3::Z) * bias;
        let one_sided = vector("distance_bias_absolute_value");
        for axis in (0..3).filter(|&axis| one_sided[axis] != 0.) {
            dir[axis] = dir[axis].abs();
        }
        if op.int("bias in local system").unwrap_or(0) != 0 {
            dir = rotation * dir;
        }
        let off = dir * lerp(get("distance_min"), get("distance_max"), self.random());
        let exponent = op.float("speed_random_exponent").unwrap_or(1.);
        let (slow, fast) = (get("speed_min"), get("speed_max"));
        let speed = lerp(slow, fast, self.random().powf(exponent));
        let own = self.random_between(
            vector("speed_in_local_coordinate_system_min"),
            vector("speed_in_local_coordinate_system_max"),
        );
        (off, dir.normalize_or_zero() * speed + rotation * own)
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
}

/// Cull when crossing plane: particles behind the plane through control point 0, moved
/// `Cull plane offset` along `Plane Normal`, are removed.
pub(super) fn cull_plane(op: &Operator, particles: &mut Vec<Particle>, frame: &Frame) {
    let normal = op.vector("Plane Normal").unwrap_or(Vec3::Z);
    let point = frame.point(0).origin + normal * op.float("Cull plane offset").unwrap_or(0.);
    particles.retain(|p| (p.position - point).dot(normal) >= 0.);
}

/// Whether a one-shot is over: every emitter done and no particle left, children included.
fn spent(instance: &Instance) -> bool {
    let def = &instance.system;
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
    emitted && instance.particles.is_empty() && instance.children.iter().all(spent)
}

#[cfg(test)]
mod tests;
