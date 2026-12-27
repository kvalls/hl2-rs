//! Brush dust (SDK game/client/c_func_dust.cpp). Sample in model space before
//! transforming to world space. Emitted particles no longer follow their parent.
use crate::{
    entities::{number, State},
    fire::roll,
    projectile_visuals::Quad,
};
use glam::Vec3;
use modkit_core::{BrushModel, Entity, World};

pub const MATERIAL: &str = "particle/sparkles";
pub fn is_dust(e: &Entity) -> bool {
    matches!(e.class(), "func_dustmotes" | "func_dustcloud")
}

#[derive(Default)]
pub struct Dust(Vec<Volume>);
struct Volume {
    id: usize,
    model: usize,
    motes: bool,
    frozen: bool,
    rate: f32,
    credit: f32,
    seed: u64,
    color: [u8; 3],
    alpha: f32,
    distance: f32,
    speed: f32,
    fall: f32,
    life: (f32, f32),
    size: (f32, f32),
    particles: Vec<Particle>,
}
struct Particle {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

impl Dust {
    pub fn new(world: &World) -> Self {
        Self(
            world
                .entities
                .iter()
                .enumerate()
                .filter_map(|(id, e)| {
                    if !is_dust(e) {
                        return None;
                    }
                    let key = e.get("model")?.strip_prefix('*')?.parse::<usize>().ok()?;
                    let model = world.brush_models.iter().position(|m| m.id == key)?;
                    let n = |key| number(e, key, 0.).max(0.);
                    let life = (n("LifetimeMin").min(15.), n("LifetimeMax").min(15.));
                    let frozen = n("Frozen") != 0.;
                    let rate = n("SpawnRate").min(4095.).trunc();
                    Some(Volume {
                        id,
                        model,
                        motes: e.class() == "func_dustmotes",
                        frozen,
                        rate,
                        credit: if frozen { rate } else { 0. },
                        seed: 0,
                        color: modkit_core::parse_vec3(e.get("Color")?)?
                            .to_array()
                            .map(|c| c as u8),
                        alpha: n("Alpha").min(255.),
                        distance: n("DistMax"),
                        speed: n("SpeedMax").min(4095.),
                        fall: number(e, "FallSpeed", 0.),
                        life,
                        size: (n("SizeMin"), n("SizeMax")),
                        particles: Vec::new(),
                    })
                })
                .collect(),
        )
    }
    pub fn tick(&mut self, world: &World, states: &[State], dt: f32) {
        for volume in &mut self.0 {
            let state = &states[volume.id];
            if state.killed {
                volume.particles.clear();
                continue;
            }
            if !volume.frozen {
                volume.particles.retain_mut(|p| {
                    p.age += dt;
                    p.p += p.v * dt;
                    // Approach still air until the map wind simulation is available.
                    let drag = 50. * dt;
                    p.v.x -= p.v.x.clamp(-drag, drag);
                    p.v.y -= p.v.y.clamp(-drag, drag);
                    p.age < p.life
                });
                if state.enabled {
                    volume.credit += dt.min(0.1) * volume.rate;
                }
            }
            while volume.credit >= 1. {
                volume.credit -= 1.;
                volume.emit(&world.brush_models[volume.model], state);
            }
        }
    }
    pub fn quads(
        &self,
        eye: Vec3,
        right: Vec3,
        up: Vec3,
        out: &mut Vec<Quad>,
        materials: &mut Vec<String>,
    ) {
        let forward = up.cross(right);
        for volume in &self.0 {
            for p in &volume.particles {
                let depth = forward.dot(p.p - eye);
                if depth <= 0. || depth >= volume.distance {
                    continue;
                }
                let envelope = if volume.frozen {
                    1.
                } else {
                    (std::f32::consts::PI * p.age / p.life).sin().powi(2)
                };
                let alpha = (volume.alpha * envelope * (1. - depth / volume.distance)) as u8;
                if alpha == 0 {
                    continue;
                }
                let half = half_size(volume.motes, p.size, depth);
                let (r, u) = (right * half, up * half);
                let [red, g, b] = volume.color;
                let c = p.p;
                out.push(Quad {
                    material: materials.pop().unwrap_or_else(|| MATERIAL.to_owned()),
                    positions: [c - r - u, c - r + u, c + r + u, c + r - u],
                    color: [red, g, b, alpha],
                    uv: crate::explosion_particles::UV,
                });
            }
        }
    }
}
impl Volume {
    fn emit(&mut self, model: &BrushModel, state: &State) {
        let mut rand = || {
            self.seed += 1;
            roll(self.id, 0., self.seed)
        };
        for _ in 0..10 {
            let point = model.mins + (model.maxs - model.mins) * Vec3::new(rand(), rand(), rand());
            if !model.brushes.iter().any(|b| {
                !b.planes.is_empty() && b.planes.iter().all(|p| p.normal.dot(point) <= p.distance)
            }) {
                continue;
            }
            let v = (Vec3::new(rand(), rand(), rand()) * 2. - Vec3::ONE) * self.speed
                - Vec3::Z * self.fall;
            let mut sample = |(a, b): (f32, f32)| a + (b - a) * rand();
            self.particles.push(Particle {
                p: state.origin + state.rotation * point,
                v,
                age: 0.,
                life: sample(self.life),
                size: sample(self.size),
            });
            break;
        }
    }
}

fn half_size(motes: bool, size: f32, depth: f32) -> f32 {
    if motes {
        size * depth / 10000.
    } else {
        size
    }
}
#[test]
fn motes_hold_screen_size_clouds_hold_world_size() {
    for depth in [125., 500.] {
        assert_eq!(half_size(true, 10., depth), depth / 1000.);
        assert_eq!(half_size(false, 10., depth), 10.);
    }
}
