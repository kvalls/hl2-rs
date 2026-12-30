//! Sun depth from the same static batches as the main and miniature views.
mod moving;
use super::frame_quads::{Cover, sample_grid};
use crate::{assets::MaterialData, gameplay::Gameplay, rendering};
use bevy::prelude::AlphaMode;
use glam::{Vec2, Vec3};
use hl2_simulation::physics::Physics;
use modkit_core::World;
#[cfg(test)]
pub(super) use moving::test_triangle;
pub(super) use moving::{Beam, Cone};
use std::{collections::BTreeMap, sync::Arc};

/// How each map surface blocks the sun, the moving models, and each material's mode (for
/// surfaces a live edit appends to the map's).
#[derive(Default, Clone)]
pub(crate) struct Depth(
    Arc<[Mode]>,
    pub(super) moving::Scene,
    Arc<BTreeMap<String, Mode>>,
);

#[derive(Clone)]
enum Mode {
    Skip,
    Solid(bool),
    Mask(Arc<Mask>),
}

struct Mask {
    two_sided: bool,
    transform: [[f32; 3]; 2],
    scroll: Vec2,
    cutoff: f32,
    width: usize,
    height: usize,
    rate: f32,
    frames: Vec<Vec<u8>>,
}

impl Mask {
    fn covers(&self, uv: Vec2, time: f32) -> bool {
        let [u, v] = self.transform.map(|[a, b, c]| a * uv.x + b * uv.y + c);
        let st = Vec2::new(u, v) + self.scroll * time;
        // Bilinear sampling at texel centers with repeat addressing, including the seam.
        let axis = |s: f32, n: usize| {
            let p = s.rem_euclid(1.) * n as f32 - 0.5;
            let i = (p.floor() as isize).rem_euclid(n as isize) as usize;
            (i, (i + 1) % n, p - p.floor())
        };
        let (x, x1, tx) = axis(st.x, self.width);
        let (y, y1, ty) = axis(st.y, self.height);
        let alpha = &self.frames[source_assets::animated_texture::AnimatedTexture::frame(
            self.rate,
            time,
            self.frames.len(),
        )];
        let row = |j: usize| {
            let a = j * self.width;
            f32::from(alpha[a + x]) * (1. - tx) + f32::from(alpha[a + x1]) * tx
        };
        row(y) * (1. - ty) + row(y1) * ty >= self.cutoff
    }
}

impl Mode {
    fn new(m: &MaterialData) -> Self {
        let cutoff = match rendering::alpha_mode(m) {
            AlphaMode::Opaque => return Self::Solid(m.two_sided),
            AlphaMode::Mask(cutoff) => cutoff,
            AlphaMode::AlphaToCoverage => m.alpha_cutoff.unwrap_or(0.5),
            _ => return Self::Skip,
        };
        let Some(base) = &m.base else {
            return Self::Solid(m.two_sided);
        };
        let (width, height) = (usize::from(base.width), usize::from(base.height));
        if width == 0 || height == 0 || m.opacity <= 0. {
            return Self::Skip;
        }
        let rgba = base.to_rgba8();
        if rgba.len() / 4 < width * height {
            return Self::Skip;
        }
        let plane = |bytes: &[u8]| bytes.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        let mut frames = vec![plane(&rgba)];
        let mut rate = 0.;
        if let Some(f) = &m.flipbook
            && let Some(images) = &f.frames
        {
            rate = f.rate;
            for image in images.iter() {
                let bytes = image.to_rgba8();
                if image.width != base.width
                    || image.height != base.height
                    || bytes.len() / 4 < width * height
                {
                    frames.truncate(1);
                    break;
                }
                frames.push(plane(&bytes));
            }
        }
        Self::Mask(Arc::new(Mask {
            two_sided: m.two_sided,
            transform: m.uv_transform,
            scroll: Vec2::from_array(m.base_scroll),
            cutoff: cutoff * 255. / m.opacity,
            width,
            height,
            rate,
            frames,
        }))
    }
    fn covers(&self, uv: Vec2, front: bool, time: f32) -> bool {
        match self {
            Self::Skip => false,
            Self::Solid(two) => front || *two,
            Self::Mask(m) => (front || m.two_sided) && m.covers(uv, time),
        }
    }
}

impl Depth {
    pub(crate) fn load(world: &World, materials: &BTreeMap<String, MaterialData>) -> Self {
        let can_be_hidden = |e: &modkit_core::Entity| {
            matches!(
                e.class(),
                "env_sun" | "env_lightglow" | "npc_combine_camera" | "point_spotlight"
            ) || hl2_simulation::env_sprite::is_glow(e)
        };
        if !world.entities.iter().any(can_be_hidden) {
            return Self::default();
        }
        let mut modes = BTreeMap::<String, Mode>::new();
        let mut mode = |name: &str| {
            if let Some(m) = modes.get(name) {
                return m.clone();
            }
            let m = materials.get(name).map_or(Mode::Solid(false), Mode::new);
            modes.insert(name.to_owned(), m.clone());
            m
        };
        let surfaces = world.surfaces.iter().map(|s| mode(&s.material)).collect();
        let moving = moving::Scene::load(world, mode);
        Self(surfaces, moving, Arc::new(modes))
    }

    /// Whether the map was read for what hides a sun or a glow.
    pub(crate) fn is_ready(&self) -> bool {
        !self.0.is_empty()
    }

    /// Notes how a material loaded after the map blocks the sun; `material` still has its
    /// decoded textures.
    pub(crate) fn material_loaded(&mut self, name: &str, material: &MaterialData) {
        if !self.0.is_empty() && !self.2.contains_key(name) {
            Arc::make_mut(&mut self.2).insert(name.to_owned(), Mode::new(material));
        }
    }

    fn mode(&self, world: &World, surface: usize) -> Option<&Mode> {
        let appended = || self.2.get(&world.surfaces.get(surface)?.material);
        self.0.get(surface).or_else(appended)
    }

    /// The moving models that rays of `cone` can meet, of the world or of the miniature sky.
    pub(super) fn beam<'a>(&'a self, game: &'a Gameplay, sky: bool, cone: Cone) -> Beam<'a> {
        self.1.beam(game, sky, cone)
    }

    /// Whether something stops a ray of `beam`. Clip drawn geometry to the view.
    /// Entities without geometry retain their collision fallback from the eye.
    pub(super) fn obstructed(
        &self,
        game: &Gameplay,
        physics: &Physics,
        beam: &Beam<'_>,
        (eye, ray, distance): (Vec3, Vec3, f32),
        skip: f32,
    ) -> bool {
        self.blocked(game, false, beam, (eye, ray, distance), skip)
            || physics.view_blocked(eye, eye + ray * distance, &|id| {
                !self.1.mapped(id) && game.scene.states.get(id).is_some_and(|s| s.is_visible())
            })
    }

    fn blocked(
        &self,
        game: &Gameplay,
        sky: bool,
        beam: &Beam<'_>,
        (eye, dir, distance): (Vec3, Vec3, f32),
        skip: f32,
    ) -> bool {
        beam.blocked(dir, skip..distance, game.scene.time as f32)
            || game.impacts.static_depth_blocked(
                &game.world.surfaces,
                sky,
                eye + dir * skip,
                dir,
                distance - skip,
                |i, uv, front| {
                    self.mode(&game.world, i)
                        .is_some_and(|mode| mode.covers(uv, front, game.scene.time as f32))
                },
            )
    }
}

/// How far a sample of the unit square that is probed lies from its middle, at most.
pub(super) const SAMPLE_REACH: f32 = std::f32::consts::SQRT_2;

pub(super) struct Probe<'a> {
    pub game: &'a Gameplay,
    pub physics: &'a Physics,
    pub eye: Vec3,
    pub sky_eye: Option<Vec3>,
    pub axes: (Vec3, Vec3, Vec3),
    pub depth: &'a Depth,
}

impl Probe<'_> {
    pub fn coverage(&self, dir: Vec3, blocked: &mut usize, sky_blocked: &mut usize) -> f32 {
        let Some(lighting) = self.game.world.lighting.as_deref() else {
            return 0.;
        };
        let (forward, right, up) = self.axes;
        let span = 0.025 * std::f32::consts::FRAC_1_SQRT_2 * forward.dot(dir);
        let sample = |x: f32, y: f32| (dir + (right * x + up * y) * span).normalize();
        let cone = |eye| Cone {
            eye,
            dir,
            spread: SAMPLE_REACH * span.abs(),
            length: f32::INFINITY,
        };
        let beam = self.depth.beam(self.game, false, cone(self.eye));
        let main = sample_grid::<()>(|x, y| {
            let ray = sample(x, y);
            let Some(distance) = lighting.sky_distance(self.eye, ray) else {
                return Some(Cover::Shape);
            };
            let ray = (self.eye, ray, distance);
            let hit = (self.depth).obstructed(self.game, self.physics, &beam, ray, 0.);
            *blocked += usize::from(hit);
            hit.then_some(Cover::Shape)
        });
        let Some(eye) = self.sky_eye.filter(|_| main > 0.) else {
            return main;
        };
        let beam = self.depth.beam(self.game, true, cone(eye));
        main * sample_grid::<()>(|x, y| {
            let ray = (eye, sample(x, y), crate::sky::FACE_DISTANCE);
            let hit = self.depth.blocked(self.game, true, &beam, ray, 0.);
            *sky_blocked += usize::from(hit);
            hit.then_some(Cover::Shape)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Cone, Mask, Mode};
    use glam::{Vec2, Vec3};

    #[test]
    fn a_camera_alone_requires_glow_depth() {
        let mut world = modkit_core::World::default();
        world.surfaces.push(modkit_core::Surface {
            background: false,
            material: "wall".into(),
            vertices: Vec::new(),
            indices: Vec::new(),
            lightmap: None,
            flex_source: None,
        });
        assert!(!super::Depth::load(&world, &Default::default()).is_ready());
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "npc_combine_camera".into())],
        });
        assert!(super::Depth::load(&world, &Default::default()).is_ready());
    }

    #[test]
    fn mask_samples_repeat_transforms_and_backfaces() {
        let mode = Mode::Mask(std::sync::Arc::new(Mask {
            two_sided: false,
            transform: [[2., 0., 0.25], [0., 1., 0.]],
            scroll: Vec2::X * 0.5,
            cutoff: 127.5,
            width: 2,
            height: 1,
            rate: 1.,
            frames: vec![vec![0, 255], vec![255, 0]],
        }));
        assert!(!mode.covers(Vec2::ZERO, true, 0.));
        assert!(!mode.covers(Vec2::ZERO, true, 1.));
        assert!(mode.covers(Vec2::new(0.25, 0.), true, 1.));
        assert!(!mode.covers(Vec2::ZERO, false, 1.));
        assert!(mode.covers(Vec2::new(-0.75, 0.), true, 0.));
        assert!(mode.covers(Vec2::new(0.125, 0.), true, 0.));
        assert!(Mode::Solid(true).covers(Vec2::ZERO, false, 0.));
        assert!(!Mode::Skip.covers(Vec2::ZERO, true, 0.));
    }

    #[test]
    fn alpha_to_coverage_materials_use_alpha_cutoff_mask() {
        let mut material = crate::assets::MaterialData {
            alpha_cutoff: Some(0.5),
            alpha_to_coverage: true,
            two_sided: true,
            base: Some(std::sync::Arc::new(source_assets::vtf::GpuImage::from(
                source_assets::vtf::Image {
                    width: 2,
                    height: 1,
                    rgba: vec![0, 0, 0, 0, 255, 255, 255, 255],
                    format: 0,
                    translucent: true,
                    mips: Vec::new(),
                },
            ))),
            ..Default::default()
        };
        let mode = Mode::new(&material);
        assert!(matches!(mode, Mode::Mask(_)));
        assert!(!mode.covers(Vec2::new(0.25, 0.5), false, 0.));
        assert!(mode.covers(Vec2::new(0.75, 0.5), false, 0.));
        material.alpha_to_coverage = false;
        let masked = Mode::new(&material);
        assert!(matches!(masked, Mode::Mask(_)));
    }

    #[test]
    #[ignore = "requires installed Station 02"]
    fn owned_sun_depth() {
        let root = source_assets::install::discover().unwrap();
        let loaded = crate::assets::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let game = &loaded.gameplay;
        let world = &game.world;
        let depth = &loaded.effects.sun_depth;
        assert_eq!(depth.0.len(), world.surfaces.len());
        let dir = Vec3::new(0.8754261, -0.2345697, 0.4226183).normalize();
        let light = world.lighting.as_deref().unwrap();
        assert!(
            !loaded
                .bsp
                .sky_visibility(Vec3::new(-3100., -2850., 550.))
                .unwrap()
                .background_visible()
        );
        let leaf = |y: f32, expect: bool| {
            let eye = Vec3::new(-3100., y, 100.);
            let distance = light.sky_distance(eye, dir).unwrap();
            let matched = game.impacts.static_depth_blocked(
                &world.surfaces,
                false,
                eye,
                dir,
                distance,
                |i, uv, front| {
                    let Mode::Mask(mask) = &depth.0[i] else {
                        return false;
                    };
                    world.surfaces[i]
                        .material
                        .ends_with("tree_deciduous_01a_leaves")
                        && (front || mask.two_sided)
                        && mask.covers(uv, 0.) == expect
                },
            );
            assert!(matched, "missing leaf sample at {y}");
        };
        leaf(-2575., false);
        leaf(-2500., true);
        let prop = world
            .model_instances
            .iter()
            .find(|m| {
                m.origin.distance(Vec3::new(-2040., -2912., 768.)) < 1. && m.kind == "static_prop"
            })
            .unwrap();
        assert!(!prop.solid);
        let rotate = source_assets::models::rotation(prop.angles);
        let found = world.model_assets[&prop.asset_key()].iter().any(|s| {
            s.indices.as_chunks::<3>().0.iter().any(|ids| {
                let p = ids.map(|id| {
                    prop.origin + rotate * (s.vertices[id as usize].position * prop.scale)
                });
                let eye = (p[0] + p[1] + p[2]) / 3. - dir * 100.;
                let Some(distance) = light.sky_distance(eye, dir) else {
                    return false;
                };
                if distance < 100. || !loaded.bsp.sky_visibility(eye).unwrap().background_visible()
                {
                    return false;
                }
                let hit = game.impacts.static_depth_blocked(
                    &world.surfaces,
                    false,
                    eye,
                    dir,
                    100.1,
                    |i, uv, front| {
                        world.surfaces[i].material == s.material && depth.0[i].covers(uv, front, 0.)
                    },
                );
                if hit {
                    println!("non-solid {eye:?} {}", s.material);
                }
                hit
            })
        });
        assert!(found);
        let eye = Vec3::new(-1175., -900., 100.);
        assert!(loaded.bsp.sky_visibility(eye).unwrap().sky_3d);
        let camera = world.background_camera.as_ref().unwrap();
        let scaled = crate::sky::scaled_eye(camera, eye);
        let blocked = |sky, eye, distance| {
            let (spread, length) = (0., distance);
            let cone = Cone {
                eye,
                dir,
                spread,
                length,
            };
            let beam = depth.beam(game, sky, cone);
            depth.blocked(game, sky, &beam, (eye, dir, distance), 0.)
        };
        assert!(!blocked(false, eye, light.sky_distance(eye, dir).unwrap()));
        assert!(blocked(true, scaled, crate::sky::FACE_DISTANCE));
    }
}
