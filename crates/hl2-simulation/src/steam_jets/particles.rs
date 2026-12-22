//! The jets' particles, simulated and drawn by the host each frame (the client effects in
//! `c_steamjet.cpp` and `c_smokestack.cpp`). Like the client, a jet emits only while it was
//! seen (WasDrawnPrevFrame; here a view-cone test from the host), and while emitting its
//! puffs freeze out of view; a smoke stack simulates regardless for its first 5 s.
use super::{Jet, Kind, SteamJets};
use crate::projectile_visuals::Quad;
use glam::{Quat, Vec3};
use std::collections::BTreeMap;

/// STEAMJET_NUMRAMPS.
const RAMPS: usize = 5;
/// The client's particle manager has no per-effect cap; this bounds a misauthored jet.
const MAX_PER_JET: usize = 1024;
/// C_SmokeStack::Start: SetAlwaysSimulate until its first think, 5 s later.
const ALWAYS_SIMULATE: f64 = 5.;

#[derive(Clone, Copy)]
struct Puff {
    position: Vec3,
    velocity: Vec3,
    age: f32,
    /// Degrees for smoke stacks, radians for steam (c_steamjet.cpp draws its roll unconverted).
    roll: f32,
    roll_rate: f32,
    /// A steam puff's life, JetLength / Speed when it left (its m_DieTime).
    life: f32,
}

struct State {
    spawn_origin: Vec3,
    puffs: Vec<Puff>,
    /// TimedEvent: seconds to the next puff, and between puffs (the rate when it started).
    next_event: f32,
    interval: f32,
    ramp: Option<[Vec3; RAMPS]>,
    started: f64,
}

/// A jet's live pose and what the host knows of the view and the world.
pub struct View<'a> {
    pub time: f64,
    pub eye: Vec3,
    pub direction: Vec3,
    pub pose: &'a dyn Fn(usize) -> Option<(Vec3, Quat)>,
    /// Whether a sphere (center, radius) is in view.
    pub visible: &'a dyn Fn(Vec3, f32) -> bool,
    /// WorldGetLightForPoint.
    pub light: &'a dyn Fn(Vec3) -> Vec3,
}

#[derive(Default)]
pub struct JetParticles {
    states: BTreeMap<usize, State>,
    time: Option<f64>,
    rng: u64,
    order: Vec<(f32, usize, u32)>,
}

/// TimedEvent::NextEvent repeated over one frame.
fn events(next: &mut f32, interval: f32, mut delta: f32) -> usize {
    let mut count = 0;
    while delta >= *next {
        delta -= *next;
        *next = interval;
        count += 1;
        if !interval.is_finite() || interval <= 0. || count > MAX_PER_JET {
            break;
        }
    }
    if delta < *next {
        *next -= delta;
    }
    count
}

/// Forward, right and up of a jet: env_steamjet faces its -right.
fn axes(jet: &Jet, rotation: Quat) -> (Vec3, Vec3, Vec3) {
    let (forward, right, up) = (rotation * Vec3::X, rotation * -Vec3::Y, rotation * Vec3::Z);
    match jet.kind {
        Kind::Steam {
            face_left: true, ..
        } => (-right, forward, up),
        _ => (forward, right, up),
    }
}

/// RemapValClamped-free FLerp of the client.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// CParticleSphereRenderer::ClampColor (as 0..1).
fn clamp_color(color: Vec3) -> Vec3 {
    let max = color.max_element();
    if max > 1. {
        color / max
    } else {
        color.max(Vec3::ZERO)
    }
}

impl JetParticles {
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        self.rng = if self.rng == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            self.rng
        };
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        lo + (hi - lo) * ((self.rng >> 40) as f32 / (1u32 << 24) as f32)
    }

    fn emit(&mut self, jet: &Jet, origin: Vec3, (forward, right, up): (Vec3, Vec3, Vec3)) -> Puff {
        let spread = jet.spread_speed;
        match jet.kind {
            Kind::Steam { .. } => Puff {
                position: origin,
                velocity: right * self.random(-spread, spread)
                    + up * self.random(-spread, spread)
                    + forward * jet.speed,
                age: 0.,
                roll: self.random(0., 360.),
                roll_rate: self.random(-jet.roll_speed, jet.roll_speed),
                life: jet.jet_length / jet.speed,
            },
            Kind::SmokeStack => {
                let angle = self.random(0., std::f32::consts::TAU);
                Puff {
                    position: origin
                        + right * (angle.cos() * jet.base_spread)
                        + forward * (angle.sin() * jet.base_spread),
                    velocity: right * self.random(-spread, spread)
                        + forward * self.random(-spread, spread)
                        + up * jet.speed,
                    age: 0.,
                    // The retail client is the episodic build, which randomizes the start angle.
                    roll: self.random(0., 360.),
                    roll_rate: self.random(-jet.roll_speed, jet.roll_speed),
                    life: 0.,
                }
            }
        }
    }

    /// Advances every jet to `view.time`, then appends their puffs back to front.
    pub fn frame(&mut self, jets: &SteamJets, view: &View, out: &mut Vec<Quad>) {
        let last = self.time.replace(view.time);
        if last.is_some_and(|t| view.time < t) {
            self.states.clear();
        }
        let dt = last.map_or(0., |t| (view.time - t).clamp(0., 0.1)) as f32;
        self.states.retain(|id, state| {
            jets.jets
                .get(id)
                .is_some_and(|jet| jet.spawn_origin == state.spawn_origin)
        });
        for (&id, jet) in &jets.jets {
            let Some((origin, rotation)) = (view.pose)(id) else {
                self.states.remove(&id);
                continue;
            };
            self.advance(id, jet, (origin, rotation), view, dt);
        }
        self.draw(jets, view, out);
    }

    fn advance(
        &mut self,
        id: usize,
        jet: &Jet,
        (origin, rotation): (Vec3, Quat),
        view: &View,
        dt: f32,
    ) {
        let axes = axes(jet, rotation);
        let (forward, _, up) = axes;
        let mut state = self.states.remove(&id).unwrap_or_else(|| State {
            spawn_origin: jet.spawn_origin,
            puffs: Vec::new(),
            next_event: 0.,
            interval: 1. / jet.rate,
            ramp: None,
            started: view.time,
        });
        let steam = matches!(jet.kind, Kind::Steam { .. });
        let axis = if steam { forward } else { up };
        let center = origin + axis * jet.jet_length * 0.5;
        let radius = jet.jet_length * 0.5 + jet.base_spread + jet.end_size.max(jet.start_size) * 2.;
        let drawn = (view.visible)(center, radius);
        let always = !steam && view.time - state.started < ALWAYS_SIMULATE;
        if jet.emit && (steam || drawn || always) {
            let count = events(&mut state.next_event, state.interval, dt);
            if drawn || always {
                for _ in 0..count.min(MAX_PER_JET.saturating_sub(state.puffs.len())) {
                    let puff = self.emit(jet, origin, axes);
                    state.puffs.push(puff);
                }
            }
        }
        if drawn || always || !jet.emit {
            let stack_life = jet.jet_length / jet.speed;
            let twist = (jet.twist.to_radians() * dt).sin_cos();
            state.puffs.retain_mut(|p| {
                p.age += dt;
                let life = if steam { p.life } else { stack_life };
                if p.age > life || life.is_nan() {
                    return false;
                }
                if !steam && jet.twist != 0. {
                    let (sin, cos) = twist;
                    let d = p.position - origin;
                    p.position.x = d.x * cos + d.y * sin + origin.x;
                    p.position.y = -d.x * sin + d.y * cos + origin.y;
                }
                // The episodic client drifts by the wind without accelerating.
                p.position += (p.velocity + jet.wind) * dt;
                p.roll += p.roll_rate * dt;
                true
            });
        }
        if steam && state.ramp.is_none() {
            state.ramp = Some(ramp(jet, origin, forward * jet.jet_length, view.light));
        }
        self.states.insert(id, state);
    }

    fn draw(&mut self, jets: &SteamJets, view: &View, out: &mut Vec<Quad>) {
        let depth = |p: Vec3| (p - view.eye).dot(view.direction);
        self.order.clear();
        for (&id, state) in &self.states {
            self.order.extend(
                (0u32..)
                    .zip(&state.puffs)
                    .map(|(i, p)| (depth(p.position), id, i)),
            );
        }
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let (right, up) = crate::projectile_visuals::basis(view.direction);
        for &(_, id, index) in &self.order {
            let (Some(state), Some(jet)) = (self.states.get(&id), jets.jets.get(&id)) else {
                continue;
            };
            let p = &state.puffs[index as usize];
            let Some((color, alpha, size)) = shade(jet, state, p) else {
                continue;
            };
            let roll = match jet.kind {
                Kind::Steam { .. } => p.roll,
                Kind::SmokeStack => p.roll.to_radians(),
            };
            let (sin, cos) = roll.sin_cos();
            let r = (right * cos + up * sin) * size;
            let u = (-right * sin + up * cos) * size;
            out.push(Quad {
                material: jet.material.clone(),
                positions: [
                    p.position - r - u,
                    p.position - r + u,
                    p.position + r + u,
                    p.position + r - u,
                ],
                color: [color.x, color.y, color.z, alpha]
                    .map(|v| (v.clamp(0., 1.) * 255.).round() as u8),
                uv: crate::explosion_particles::UV,
            });
        }
    }

    /// Live puffs, for tests and reports.
    pub fn live(&self) -> usize {
        self.states.values().map(|s| s.puffs.len()).sum()
    }
}

/// C_SteamJet::UpdateLightingRamp: world light at five points along the jet, times rendercolor
/// (or plus it when emissive), renormalized when brighter than 1.
fn ramp(jet: &Jet, origin: Vec3, length: Vec3, light: &dyn Fn(Vec3) -> Vec3) -> [Vec3; RAMPS] {
    let emissive = matches!(jet.kind, Kind::Steam { emissive: true, .. });
    std::array::from_fn(|i| {
        let t = i as f32 / (RAMPS - 1) as f32;
        let sample = light(origin + length * t);
        let color = if emissive {
            (sample + jet.color).clamp(Vec3::ZERO, Vec3::ONE)
        } else {
            sample * jet.color
        };
        let max = color.max_element();
        if max > 1. {
            color / max
        } else {
            color
        }
    })
}

/// Colour, alpha and half size of a puff (the clients' RenderParticles).
fn shade(jet: &Jet, state: &State, p: &Puff) -> Option<(Vec3, f32, f32)> {
    let (color, alpha, size) = match jet.kind {
        Kind::Steam { .. } => {
            let t = p.age / (p.life + 0.001);
            let ramp = state.ramp?;
            let f = t * (RAMPS - 1) as f32;
            let i = (f as usize).min(RAMPS - 2);
            let color = ramp[i] + (ramp[i + 1] - ramp[i]) * (f - i as f32);
            let alpha = (p.age * std::f32::consts::PI / p.life).sin() * jet.alpha;
            // The puff stores its sizes as bytes and the client lerps by its age in seconds.
            let bytes = |v: f32| v.clamp(0., 255.).trunc();
            let size = lerp(bytes(jet.start_size), bytes(jet.end_size), p.age);
            (color.min(Vec3::ONE), alpha, size)
        }
        Kind::SmokeStack => {
            let t = p.age * jet.speed / jet.jet_length;
            let mut alpha = (-std::f32::consts::PI + t * std::f32::consts::TAU).cos() * 0.5 + 0.5;
            if t > 0.5 {
                alpha *= alpha;
            }
            let size = lerp(jet.start_size, jet.end_size, t);
            (clamp_color(jet.color), alpha * jet.alpha, size)
        }
    };
    (alpha >= 0.001 && size > 0.).then_some((color, alpha, size))
}

#[cfg(test)]
mod tests;
