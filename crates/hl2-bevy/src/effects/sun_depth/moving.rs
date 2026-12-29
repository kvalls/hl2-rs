//! Local-space depth tests for entity models. Keep only references into map-owned geometry.
use super::{Gameplay, Mode};
use crate::{
    rendering::{actor_poses::ActorPoses, draw_hidden},
    simulation::Simulation,
    tick_blend::{TickBlend, drawn_pose},
    visibility::{BrushTest, SourceVisibility},
};
use glam::{Mat4, Quat, Vec3};
use modkit_core::{Surface, Vertex, World, animation::skin, studio_decals::ray_triangle};
use std::sync::Arc;

#[derive(Default, Clone)]
pub(in crate::effects) struct Scene {
    models: Arc<[Model]>,
    mapped: Arc<[bool]>,
    active: Vec<Active>,
    brush_tests: Vec<BrushTest>,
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
            if !crate::assets::visible_entity(world, id) || scale <= 0. || id >= mapped.len() {
                return;
            }
            // A resolved BSP brush with no draw faces writes no depth. Its collision
            // volume must not be used as a fallback, even when it stops projectiles.
            if surfaces.is_empty() && matches!(mesh, Mesh::Studio(_)) {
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
            brush_tests: vec![BrushTest::default(); world.brush_models.len()],
        }
    }

    pub(in crate::effects) fn refresh(
        &mut self,
        game: &Gameplay,
        sim: &Simulation,
        blend: Option<&TickBlend>,
        poses: Option<&ActorPoses>,
        (eye, visibility): (Vec3, Option<&mut SourceVisibility>),
    ) {
        self.active.clear();
        let mut view = visibility
            .filter(|_| !self.brush_tests.is_empty())
            .and_then(|v| v.brush_view(eye, &game.world.opened));
        for (index, m) in self.models.iter().enumerate() {
            if draw_hidden(game, m.id, None) {
                continue;
            }
            let Some((origin, rotation)) = drawn_pose(game, sim, blend, m.id) else {
                continue;
            };
            let bones = match &m.mesh {
                Mesh::Studio(key) => poses.and_then(|p| p.held(&game.world.name, m.id, key)),
                Mesh::Brush(i) => {
                    // Omit the triangles only. Keep the model mapped, or a solid
                    // collider would replace the panel the renderer didn't draw.
                    if !m.sky
                        && let Some(view) = &mut view
                        && let Some(brush) = game.world.brush_models.get(*i)
                        && let Some(last) = self.brush_tests.get_mut(*i)
                        && !view.visible(brush, (origin, rotation), last)
                    {
                        continue;
                    }
                    None
                }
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

    /// What of the moving models `cone` can meet.
    pub(super) fn beam<'a>(&'a self, game: &'a Gameplay, sky: bool, cone: Cone) -> Beam<'a> {
        let near = self.active.iter().filter_map(|a| {
            let m = &self.models[a.index];
            if m.sky != sky {
                return None;
            }
            let delta = a.origin - cone.eye;
            let radius = if a.bones.is_some() {
                2. * m.radius
            } else {
                m.radius
            };
            if !cone.reaches(delta, radius) {
                return None;
            }
            let local = Cone {
                eye: a.inverse * (-delta) / m.scale,
                dir: a.inverse * cone.dir,
                spread: cone.spread,
                length: cone.length / m.scale,
            };
            let bones = a.bones.as_deref().map(Vec::as_slice);
            let surfaces = m.mesh.surfaces(&game.world)?;
            let triangles: Vec<Triangle<'_>> = (surfaces.iter().zip(&m.modes))
                .flat_map(|(s, mode)| local.triangles(s, mode, bones))
                .collect();
            (!triangles.is_empty()).then_some(Near {
                eye: local.eye,
                inverse: a.inverse,
                scale: m.scale,
                triangles,
            })
        });
        Beam(near.collect())
    }
}

/// Rays from `eye`, at most `length` long, within `spread` (the tangent of the angle) of `dir`;
/// an infinite spread is every way there is.
#[derive(Clone, Copy)]
pub(in crate::effects) struct Cone {
    pub eye: Vec3,
    pub dir: Vec3,
    pub spread: f32,
    pub length: f32,
}

impl Cone {
    /// Whether a ray may enter the ball of `radius` at `delta` from the eye.
    fn reaches(&self, delta: Vec3, radius: f32) -> bool {
        let along = delta.dot(self.dir);
        let aside = (delta - self.dir * along).length();
        delta.length() <= self.length + radius
            && self
                .width(along + radius)
                .is_some_and(|width| aside <= radius + width)
    }

    /// How far from the middle a ray can be up to `along`, with room for rounding; None behind
    /// the eye.
    fn width(&self, along: f32) -> Option<f32> {
        if self.spread == f32::INFINITY {
            return Some(f32::INFINITY);
        }
        (along >= 0.).then_some(self.spread * along * 1.001 + 0.01)
    }

    /// The triangles of `s`, posed by `bones`, that a ray may meet.
    fn triangles<'a>(
        &self,
        s: &'a Surface,
        mode: &'a Mode,
        bones: Option<&[Mat4]>,
    ) -> Vec<Triangle<'a>> {
        if matches!(mode, Mode::Skip) {
            return Vec::new();
        }
        let (right, up) = self.dir.any_orthonormal_pair();
        let posed: Vec<(Vec3, Vec3)> = (s.vertices.iter())
            .map(|v| {
                let position = match (&v.skin, bones) {
                    (Some(w), Some(b)) => skin(v.position, w, b),
                    _ => v.position,
                };
                let to = position - self.eye;
                (
                    position,
                    Vec3::new(to.dot(right), to.dot(up), to.dot(self.dir)),
                )
            })
            .collect();
        let meets = |ids: &&[u32; 3]| {
            let [a, b, c] = ids.map(|i| posed[i as usize].1);
            let (min, max) = (a.min(b).min(c), a.max(b).max(c));
            min.z <= self.length
                && self.width(max.z).is_some_and(|width| {
                    (min.x <= width && max.x >= -width) && (min.y <= width && max.y >= -width)
                })
        };
        let triangles = s.indices.as_chunks::<3>().0.iter().filter(meets);
        triangles
            .map(|ids| Triangle {
                mode,
                corners: ids.map(|i| &s.vertices[i as usize]),
                points: ids.map(|i| posed[i as usize].0),
            })
            .collect()
    }
}

/// The triangles a cone of rays can meet, by model.
pub(in crate::effects) struct Beam<'a>(Vec<Near<'a>>);

/// A model's part of a beam, in the model's own space.
struct Near<'a> {
    eye: Vec3,
    inverse: Quat,
    scale: f32,
    triangles: Vec<Triangle<'a>>,
}

struct Triangle<'a> {
    mode: &'a Mode,
    corners: [&'a Vertex; 3],
    points: [Vec3; 3],
}

impl Triangle<'_> {
    fn stops(&self, (eye, dir, distance): (Vec3, Vec3, f32), time: f32) -> bool {
        let Some((_, w, front)) = ray_triangle(self.points, eye, dir, distance) else {
            return false;
        };
        let [a, b, c] = self.corners.map(|v| v.uv);
        self.mode.covers(a * w.x + b * w.y + c * w.z, front, time)
    }
}

impl Beam<'_> {
    /// Whether a model stops the ray along `dir` in the given world-space interval.
    pub(super) fn blocked(&self, dir: Vec3, span: std::ops::Range<f32>, time: f32) -> bool {
        self.0.iter().any(|near| {
            let local = near.inverse * dir;
            let start = near.eye + local * (span.start / near.scale);
            let ray = (start, local, (span.end - span.start) / near.scale);
            near.triangles.iter().any(|t| t.stops(ray, time))
        })
    }
}

#[cfg(test)]
pub(in crate::effects) fn test_triangle() -> Surface {
    use modkit_core::{Vertex, animation::Weights};
    Surface {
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
    }
}

#[test]
fn clipping_a_scaled_model_uses_world_distances() {
    let surface = test_triangle();
    let mode = Mode::Solid(true);
    let cone = Cone {
        eye: -Vec3::X * 3.,
        dir: Vec3::X,
        spread: 0.,
        length: 10.,
    };
    let beam = Beam(vec![Near {
        eye: cone.eye,
        inverse: Quat::IDENTITY,
        scale: 2.,
        triangles: cone.triangles(&surface, &mode, None),
    }]);
    // The local triangle lies three local units and six world units from the eye.
    assert!(beam.blocked(Vec3::X, 5.0..8., 0.));
    assert!(!beam.blocked(Vec3::X, 7.0..8., 0.));
    assert!(!beam.blocked(Vec3::X, 3.0..5., 0.));
}

#[test]
fn culled_brush_stays_mapped_and_returns_with_the_camera_or_the_brush() {
    let panel = modkit_core::Entity {
        properties: vec![
            ("classname".into(), "func_wall".into()),
            ("model".into(), "*1".into()),
        ],
    };
    let world = World {
        entities: vec![panel.clone(), panel],
        background_entities: vec![1],
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            surfaces: vec![test_triangle()],
            mins: -Vec3::ONE,
            maxs: Vec3::ONE,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut scene = Scene::load(&world, |_| Mode::Solid(true));
    let mut game = Gameplay::synthetic(world);
    let ahead = Vec3::X * 10.;
    let sim = Simulation::new(&game.world, ahead, 0., 0., true, Vec::new());
    let mut pvs = SourceVisibility::new(Ok(crate::visibility::test_index(0)), false);
    let mut check = |eye, origin, seen| {
        game.scene.states[0].origin = origin;
        game.scene.states[1].origin = origin;
        scene.refresh(&game, &sim, None, None, (eye, Some(&mut pvs)));
        assert!(scene.mapped(0));
        assert_eq!(scene.active.iter().any(|a| a.index == 0), seen);
        assert!(scene.active.iter().any(|a| a.index == 1), "separate sky");
    };
    check(ahead, -ahead, false);
    check(ahead, -ahead, false);
    check(-ahead, -ahead, true);
    check(ahead, -ahead, false);
    check(ahead, ahead, true);
    check(ahead, -Vec3::X * 1.01, true); // Coplanar padding reaches the visible leaf.
}

#[test]
fn only_resolved_drawable_brushes_skip_collision_fallback_without_faces() {
    use modkit_core::{BrushModel, Entity, ModelInstance};
    let entity = |class: &str, model: &str| Entity {
        properties: vec![
            ("classname".into(), class.into()),
            ("model".into(), model.into()),
        ],
    };
    let studio = ModelInstance {
        entity: Some(4),
        model: "empty.mdl".into(),
        scale: 1.,
        ..Default::default()
    };
    let world = World {
        entities: vec![
            entity("func_brush", "*1"),
            entity("func_brush", "*2"),
            entity("func_brush", "*3"),
            entity("trigger_multiple", "*1"),
            entity("prop_dynamic", &studio.model),
        ],
        brush_models: vec![
            BrushModel {
                id: 1,
                ..Default::default()
            },
            BrushModel {
                id: 3,
                surfaces: vec![test_triangle()],
                ..Default::default()
            },
        ],
        model_assets: [(studio.asset_key(), Vec::new())].into(),
        model_instances: vec![studio],
        ..Default::default()
    };
    let scene = Scene::load(&world, |_| Mode::Solid(true));
    assert!(scene.mapped(0));
    assert!(!scene.mapped(1));
    assert!(scene.mapped(2));
    assert!(!scene.mapped(3));
    assert!(!scene.mapped(4));
    assert_eq!(scene.models.len(), 1);
    assert_eq!(scene.models[0].id, 2);
}

#[cfg(test)]
fn station_one_geometry() -> (source_assets::bsp::Bsp, World) {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    let vfs = Vfs::mount(&install::discover().unwrap()).unwrap();
    let data = vfs.read("maps/d1_trainstation_01.bsp").unwrap().unwrap();
    let bsp = Bsp::parse(&data).unwrap();
    let world = bsp.world("d1_trainstation_01").unwrap();
    (bsp, world)
}

#[test]
#[ignore = "requires the owned Half-Life 2 installation"]
fn owned_reactor_panel_crosses_the_glow_ray_but_is_outside_the_view_pvs() {
    let (bsp, mut world) = station_one_geometry();
    let mut pvs = SourceVisibility::new(bsp.visibility_index(), false);
    let mut test = BrushTest::default();
    let pose = (Vec3::ZERO, Quat::IDENTITY);
    let eye = Vec3::new(-11870., -10850., -826.);
    let flare = Vec3::new(-12208., -11086., -846.);
    let panel = world.brush_models.iter_mut().find(|b| b.id == 136).unwrap();
    crate::assets::render_winding(panel.surfaces.iter_mut());
    let cone = Cone {
        eye,
        dir: (flare - eye).normalize(),
        length: eye.distance(flare) - 2.,
        spread: 0.,
    };
    let mode = Mode::Solid(false);
    assert!(panel.surfaces.iter().any(|s| {
        cone.triangles(s, &mode, None)
            .iter()
            .any(|t| t.stops((eye, cone.dir, cone.length), 0.))
    }));
    let mut visible = |at| {
        pvs.brush_view(at, &world.opened)
            .unwrap()
            .visible(panel, pose, &mut test)
    };
    assert!(!visible(eye));
    assert!(visible(flare));
}

#[test]
#[ignore = "requires the owned Half-Life 2 installation"]
fn owned_camera_grates_stop_collision_rays_but_write_no_depth() {
    use hl2_simulation::physics::Physics;
    let (_, world) = station_one_geometry();
    let scene = Scene::load(&world, |_| Mode::Solid(true));
    let physics = Physics::new(&world);
    for name in ["camera_clip_1", "camera_clip_2"] {
        let id = world
            .entities
            .iter()
            .position(|e| e.is_named(name))
            .unwrap();
        let center = world.entities[id].origin();
        let from = center - Vec3::X * 32.;
        let blocked = |keep: &dyn Fn(usize) -> bool| physics.view_blocked(from, center, keep);
        assert!(blocked(&|i| i == id), "{name} has no collision");
        assert!(!blocked(&|i| i == id && !scene.mapped(i)), "{name}");
        assert!(scene.models.iter().all(|model| model.id != id), "{name}");
    }
}

#[test]
fn posed_triangle_moves_out_of_the_ray() {
    let s = test_triangle();
    // A narrow and a wide cone leave out nothing that one of their rays meets.
    let test = |offset, spread, dir: Vec3| {
        let cone = Cone {
            eye: -Vec3::X,
            dir: Vec3::X,
            spread,
            length: 3.,
        };
        let bones = [Mat4::from_translation(offset)];
        let mode = Mode::Solid(true);
        let ray = (cone.eye, dir.normalize(), cone.length);
        let met = |cone: &Cone| {
            let triangles = cone.triangles(&s, &mode, Some(&bones));
            triangles.iter().any(|t| t.stops(ray, 0.))
        };
        let all = Cone {
            spread: f32::INFINITY,
            ..cone
        };
        assert_eq!(met(&cone), met(&all), "{offset} {spread} {dir}");
        met(&cone)
    };
    assert!(test(Vec3::ZERO, 0., Vec3::X));
    assert!(!test(Vec3::Y, 0., Vec3::X));
    for (y, met) in [(0.4, true), (0.9, false), (-0.4, true), (-1.4, false)] {
        assert_eq!(test(Vec3::ZERO, 1.5, Vec3::new(1., y, 0.)), met, "{y}");
    }
    // Behind the eye, and out of reach.
    assert!(!test(Vec3::X * -2., 0.2, Vec3::X));
    assert!(!test(Vec3::X * 2.5, 0.2, Vec3::X));
}

#[test]
fn a_cone_reaches_every_ball_one_of_its_rays_enters() {
    let cone = Cone {
        eye: Vec3::ZERO,
        dir: Vec3::X,
        spread: 0.1,
        length: 60.,
    };
    let mut entered = 0;
    for i in 0..4000 {
        let turn = i as f32;
        let ball = Vec3::new(turn % 97. - 20., turn % 23. - 11., turn % 29. - 14.);
        let radius = 1. + turn % 3.;
        let ray = Vec3::new(1., (turn * 1.7).cos() * 0.1, (turn * 1.7).sin() * 0.1).normalize();
        let nearest = ray * ball.dot(ray).clamp(0., cone.length);
        if ball.distance(nearest) <= radius {
            entered += 1;
            assert!(cone.reaches(ball, radius), "{ball} {radius} {ray}");
        }
    }
    assert!(entered > 40, "{entered}");
    assert!(!cone.reaches(Vec3::new(50., 20., 0.), 4.));
    assert!(!cone.reaches(Vec3::new(-50., 0., 0.), 4.));
    assert!(!cone.reaches(Vec3::new(70., 0., 0.), 4.));
}
