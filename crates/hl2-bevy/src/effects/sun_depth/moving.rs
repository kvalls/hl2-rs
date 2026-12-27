//! Local-space depth tests for entity models. Keep only references into map-owned geometry.
use super::{Gameplay, Mode};
use crate::{
    rendering::{actor_poses::ActorPoses, draw_hidden},
    simulation::Simulation,
    tick_blend::{TickBlend, drawn_pose},
};
use glam::{Mat4, Quat, Vec3};
use modkit_core::{Surface, World, animation::skin, studio_decals::ray_triangle};
use std::sync::Arc;

#[derive(Default, Clone)]
pub(in crate::effects) struct Scene {
    models: Arc<[Model]>,
    mapped: Arc<[bool]>,
    active: Vec<Active>,
}
struct Model {
    id: usize,
    mesh: Mesh,
    sky: bool,
    scale: f32,
    radius: f32,
    modes: Vec<Mode>,
}
enum Mesh {
    Studio(String),
    Brush(usize),
}
impl Mesh {
    fn surfaces<'a>(&self, world: &'a World) -> Option<&'a [Surface]> {
        match self {
            Self::Studio(key) => world.model_assets.get(key).map(Vec::as_slice),
            Self::Brush(i) => Some(&world.brush_models.get(*i)?.surfaces),
        }
    }
}
#[derive(Clone)]
struct Active {
    index: usize,
    origin: Vec3,
    inverse: Quat,
    bones: Option<Arc<Vec<Mat4>>>,
}

impl Scene {
    pub(super) fn load(world: &World, mut mode: impl FnMut(&str) -> Mode) -> Self {
        let mut mapped = vec![false; world.entities.len()];
        let mut models = Vec::new();
        let mut add = |id: usize, mesh: Mesh, scale: f32, sky: bool| {
            let Some(surfaces) = mesh.surfaces(world) else {
                return;
            };
            if !crate::assets::visible_entity(world, id)
                || surfaces.is_empty()
                || scale <= 0.
                || id >= mapped.len()
            {
                return;
            }
            mapped[id] = true;
            let modes: Vec<_> = surfaces.iter().map(|s| mode(&s.material)).collect();
            if modes.iter().all(|m| matches!(m, Mode::Skip)) {
                return;
            }
            let radius = surfaces
                .iter()
                .flat_map(|s| &s.vertices)
                .map(|v| v.position.length_squared())
                .fold(0., f32::max)
                .sqrt()
                * scale;
            models.push(Model {
                id,
                mesh,
                scale,
                sky,
                radius,
                modes,
            });
        };
        for m in &world.model_instances {
            if let Some(id) = m.entity {
                add(id, Mesh::Studio(m.asset_key()), m.scale, m.background)
            }
        }
        for (id, e) in world.entities.iter().enumerate() {
            let Some(n) = e
                .get("model")
                .and_then(|s| s.strip_prefix('*'))
                .and_then(|s| s.parse::<usize>().ok())
            else {
                continue;
            };
            if let Some(i) = world.brush_models.iter().position(|b| b.id == n) {
                add(
                    id,
                    Mesh::Brush(i),
                    1.,
                    world.background_entities.contains(&id),
                );
            }
        }
        Self {
            models: models.into(),
            mapped: mapped.into(),
            active: Vec::new(),
        }
    }

    pub(in crate::effects) fn refresh(
        &mut self,
        game: &Gameplay,
        sim: &Simulation,
        blend: Option<&TickBlend>,
        poses: Option<&ActorPoses>,
    ) {
        self.active.clear();
        for (index, m) in self.models.iter().enumerate() {
            if draw_hidden(game, m.id, None) {
                continue;
            }
            let Some((origin, rotation)) = drawn_pose(game, sim, blend, m.id) else {
                continue;
            };
            let bones = match &m.mesh {
                Mesh::Studio(key) => poses.and_then(|p| p.held(&game.world.name, m.id, key)),
                Mesh::Brush(_) => None,
            };
            self.active.push(Active {
                index,
                origin,
                inverse: rotation.conjugate(),
                bones,
            });
        }
    }

    pub(super) fn mapped(&self, id: usize) -> bool {
        self.mapped.get(id) == Some(&true)
    }

    pub(super) fn blocked(
        &self,
        game: &Gameplay,
        sky: bool,
        eye: Vec3,
        dir: Vec3,
        distance: f32,
    ) -> bool {
        self.active.iter().any(|a| {
            let m = &self.models[a.index];
            if m.sky != sky {
                return false;
            }
            let delta = a.origin - eye;
            let nearest = dir * delta.dot(dir).clamp(0., distance);
            let radius = if a.bones.is_some() {
                2. * m.radius
            } else {
                m.radius
            };
            if delta.distance_squared(nearest) > radius * radius {
                return false;
            }
            let Some(surfaces) = m.mesh.surfaces(&game.world) else {
                return false;
            };
            let ray = (
                a.inverse * (-delta) / m.scale,
                a.inverse * dir,
                distance / m.scale,
            );
            surfaces.iter().zip(&m.modes).any(|(s, mode)| {
                intersects(
                    s,
                    mode,
                    ray,
                    a.bones.as_deref().map(Vec::as_slice),
                    game.scene.time as f32,
                )
            })
        })
    }
}

fn intersects(
    s: &Surface,
    mode: &Mode,
    (eye, dir, distance): (Vec3, Vec3, f32),
    bones: Option<&[Mat4]>,
    time: f32,
) -> bool {
    if matches!(mode, Mode::Skip) {
        return false;
    }
    s.indices.as_chunks::<3>().0.iter().any(|ids| {
        let v = ids.map(|i| &s.vertices[i as usize]);
        let points = v.map(|v| match (&v.skin, bones) {
            (Some(w), Some(b)) => skin(v.position, w, b),
            _ => v.position,
        });
        let Some((_, w, front)) = ray_triangle(points, eye, dir, distance) else {
            return false;
        };
        mode.covers(v[0].uv * w.x + v[1].uv * w.y + v[2].uv * w.z, front, time)
    })
}

#[test]
fn posed_triangle_moves_out_of_the_ray() {
    use modkit_core::{Vertex, animation::Weights};
    let s = Surface {
        material: String::new(),
        background: false,
        lightmap: None,
        flex_source: None,
        indices: vec![0, 1, 2],
        vertices: [-Vec3::Y - Vec3::Z, Vec3::Y - Vec3::Z, Vec3::Z]
            .map(|position| Vertex {
                position,
                uv: Default::default(),
                light_uv: Default::default(),
                normal: Vec3::X,
                color: [255; 4],
                skin: Some(Weights {
                    bones: [0; 3],
                    weights: [1., 0., 0.],
                }),
            })
            .to_vec(),
    };
    let test = |offset| {
        intersects(
            &s,
            &Mode::Solid(true),
            (-Vec3::X, Vec3::X, 2.),
            Some(&[Mat4::from_translation(offset)]),
            0.,
        )
    };
    assert!(test(Vec3::ZERO));
    assert!(!test(Vec3::Y));
}
