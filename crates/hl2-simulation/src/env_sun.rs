//! Directional env_sun overlays (SDK server/sun.cpp and client/c_sun.h).
use crate::{
    entities::{named, number, State},
    env_lightglow::{color, overlay, MATERIAL},
    env_sprite::{material_name, DrawVariant},
    projectile_visuals::Quad,
};
use glam::Vec3;
use modkit_core::{Entity, World};

struct Sun {
    id: usize,
    on: bool,
    direction: Vec3,
    disc: Vec3,
    glare: Option<Vec3>,
    size: f32,
    outer: f32,
    materials: [String; 2],
}
#[derive(Default)]
pub struct Suns(Vec<Sun>);

fn direction(world: &World, e: &Entity) -> Vec3 {
    if number(e, "use_angles", 0.) == 0. {
        return e
            .get("target")
            .and_then(|name| named(world, name))
            .map_or(Vec3::Z, |id| {
                (e.origin() - world.entities[id].origin()).normalize_or(Vec3::Z)
            });
    }
    let angles = e
        .get("angles")
        .and_then(modkit_core::parse_vec3)
        .unwrap_or_default();
    let yaw = number(e, "angle", 0.);
    let pitch = number(e, "pitch", 0.);
    let yaw = if yaw == 0. { angles.y } else { yaw };
    let pitch = if pitch == 0. { angles.x } else { pitch };
    let (s, c) = pitch.to_radians().sin_cos();
    let (y, x) = yaw.to_radians().sin_cos();
    -Vec3::new(c * x, c * y, s)
}
fn variant(e: &Entity) -> DrawVariant {
    DrawVariant::Sun(number(e, "HDRColorScale", 1.).max(0.).to_bits())
}
fn materials(e: &Entity) -> [String; 2] {
    ["material", "overlaymaterial"]
        .map(|key| material_name(e.get(key).filter(|s| !s.is_empty()).unwrap_or(MATERIAL)))
}
pub fn map_materials(world: &World) -> impl Iterator<Item = (String, DrawVariant)> + '_ {
    world
        .entities
        .iter()
        .filter(|e| e.class() == "env_sun")
        .flat_map(|e| materials(e).map(|m| (m, variant(e))))
}
fn normalize(rgb: Vec3) -> Vec3 {
    let peak = rgb.max_element();
    if peak > 0. {
        rgb / peak
    } else {
        Vec3::ONE
    }
}
/// Map-local presentation state. The disc and glare share one visibility query.
#[derive(Default)]
pub struct Visibility {
    pub fractions: Vec<f32>,
    targets: Vec<f32>,
}

pub struct View<'a> {
    pub states: &'a [State],
    pub eye: Vec3,
    pub forward: Vec3,
    pub elapsed: f32,
    /// Only changes to the simulation tick require new collision queries.
    pub refresh: bool,
}

impl Suns {
    pub fn new(world: &World) -> Self {
        Self(
            world
                .entities
                .iter()
                .enumerate()
                .filter(|(_, e)| e.class() == "env_sun")
                .map(|(id, e)| {
                    let size = number(e, "size", 16.).clamp(0., 255.);
                    let outer = number(e, "overlaysize", -1.);
                    Sun {
                        id,
                        on: true,
                        direction: direction(world, e),
                        disc: normalize(e.get("rendercolor").and_then(color).unwrap_or_default()),
                        glare: e
                            .get("overlaycolor")
                            .and_then(color)
                            .filter(|c| *c != Vec3::ZERO),
                        size,
                        outer: if outer < 0. { size } else { outer.min(255.) },
                        materials: materials(e).map(|name| variant(e).material_key(&name)),
                    }
                })
                .collect(),
        )
    }
    pub fn input(&mut self, id: usize, input: &str, param: &str) -> bool {
        let Some(s) = self.0.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        match input {
            "turnon" => s.on = true,
            "turnoff" => s.on = false,
            "setcolor" => {
                if let Some(c) = color(param) {
                    s.disc = normalize(c)
                }
            }
            _ => return false,
        }
        true
    }
    pub fn quads(
        &self,
        view: View<'_>,
        visibility: &mut Visibility,
        mut sky: impl FnMut(Vec3) -> f32,
        out: &mut Vec<Quad>,
    ) {
        visibility.fractions.resize(self.0.len(), 0.);
        visibility.targets.resize(self.0.len(), 0.);
        for (i, sun) in self.0.iter().enumerate() {
            let intensity = &mut visibility.fractions[i];
            let target = &mut visibility.targets[i];
            let d = sun.direction;
            let dot = view.forward.dot(d);
            if !sun.on || view.states[sun.id].killed || dot <= 0. {
                *intensity = 0.;
                *target = 0.;
                continue;
            }
            // SDK c_pixel_visibility.h default query fade time, in seconds.
            if view.refresh {
                let coverage = sky(d);
                *target = if coverage >= 0.95 { 1. } else { coverage };
            }
            *intensity =
                crate::attention::approach(*target, *intensity, view.elapsed.max(0.) / 0.0625);
            let intensity = *intensity;
            let eye = view.eye;
            if intensity <= 0. {
                continue;
            }
            if sun.size > 0. {
                out.push(overlay(
                    eye,
                    d,
                    (sun.size, sun.size),
                    sun.disc * intensity,
                    sun.materials[0].clone(),
                ));
            }
            let fade = ((dot - 0.9) * 7.5).clamp(0., 0.75);
            if fade > 0. && sun.outer > 0. {
                let size = sun.outer * 6.;
                out.push(overlay(
                    eye,
                    d,
                    (size, size),
                    sun.glare.unwrap_or(sun.disc) * intensity * fade,
                    sun.materials[1].clone(),
                ));
            }
        }
    }
}

#[cfg(test)]
fn test_scene() -> crate::entities::Scene {
    let world = World {
        entities: vec![Entity {
            properties: [
                ("classname", "env_sun"),
                ("use_angles", "1"),
                ("angles", "0 180 0"),
                ("size", "8"),
                ("HDRColorScale", "3.5"),
                ("rendercolor", "100 50 0"),
            ]
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        }],
        ..Default::default()
    };
    crate::entities::Scene::new(&world)
}

#[test]
fn sun_fades_over_scene_time_and_shares_coverage_across_layers() {
    let scene = test_scene();
    let mut visibility = Visibility::default();
    let mut draw = |elapsed, coverage: Option<f32>| {
        let mut out = Vec::new();
        scene.suns.quads(
            View {
                states: &scene.states,
                eye: Vec3::ZERO,
                forward: Vec3::X,
                elapsed,
                refresh: coverage.is_some(),
            },
            &mut visibility,
            |_| coverage.expect("interpolated frames must reuse visibility"),
            &mut out,
        );
        out
    };
    draw(0.015625, Some(1.));
    let half = draw(0.015625, None);
    assert_eq!(half[0].color[0], 128);
    assert_eq!(half[1].color[0], 96);
    assert_eq!(draw(0., None)[0].color, half[0].color);
    assert_eq!(draw(0.03125, None)[0].color[0], 255);
    assert_eq!(draw(0.015625, Some(0.))[0].color[0], 191);
    assert_eq!(draw(0.0625, Some(0.25))[0].color[0], 64);
    assert!(draw(0.0625, Some(0.)).is_empty());
    let expected = DrawVariant::Sun(3.5f32.to_bits()).material_key(MATERIAL);
    assert!(half.iter().all(|quad| quad.material == expected));
}

#[test]
fn disc_and_glare_follow_sky_facing_and_inputs() {
    use crate::entities::Scene;
    let mut scene = test_scene();
    let draw = |scene: &Scene, forward, sky| {
        let mut out = vec![];
        scene.suns.quads(
            View {
                states: &scene.states,
                eye: Vec3::ZERO,
                forward,
                elapsed: 1.,
                refresh: true,
            },
            &mut Visibility::default(),
            |_| if sky { 1. } else { 0. },
            &mut out,
        );
        out
    };
    let q = draw(&scene, Vec3::X, true);
    assert_eq!(q.len(), 2);
    assert_eq!(q[0].color, [255, 128, 0, 255]);
    assert_eq!(q[1].color, [191, 96, 0, 255]);
    assert!((q[1].positions[2].z - 48.).abs() < 0.01);
    assert_eq!(draw(&scene, Vec3::new(0.8, 0.6, 0.), true).len(), 1);
    assert!(draw(&scene, Vec3::X, false).is_empty());
    assert!(scene.suns.input(0, "turnoff", ""));
    assert!(draw(&scene, Vec3::X, true).is_empty());
    scene.suns.input(0, "turnon", "");
    scene.suns.input(0, "setcolor", "0 60 0");
    assert_eq!(draw(&scene, Vec3::X, true)[1].color, [0, 191, 0, 255]);
}
