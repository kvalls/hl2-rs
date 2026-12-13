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
    hdr: f32,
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
fn materials(e: &Entity) -> [String; 2] {
    ["material", "overlaymaterial"]
        .map(|key| material_name(e.get(key).filter(|s| !s.is_empty()).unwrap_or(MATERIAL)))
}
pub fn map_materials(world: &World) -> impl Iterator<Item = (String, DrawVariant)> + '_ {
    world
        .entities
        .iter()
        .filter(|e| e.class() == "env_sun")
        .flat_map(materials)
        .map(|m| (m, DrawVariant::Glow))
}
fn normalize(rgb: Vec3) -> Vec3 {
    let peak = rgb.max_element();
    if peak > 0. {
        rgb / peak
    } else {
        Vec3::ONE
    }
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
                        materials: materials(e),
                        hdr: number(e, "HDRColorScale", 1.).max(0.),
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
        states: &[State],
        eye: Vec3,
        forward: Vec3,
        sky: impl Fn(Vec3) -> bool,
        out: &mut Vec<Quad>,
    ) {
        for sun in &self.0 {
            let dot = forward.dot(sun.direction);
            if !sun.on || states[sun.id].killed || dot <= 0. {
                continue;
            }
            let d = sun.direction;
            let right = d.cross(Vec3::Z).normalize_or(-Vec3::Y);
            let up = right.cross(d);
            // Project a small cross across the core. Only sky-facing samples contribute.
            let radius = sun.size * 0.005;
            let coverage = [Vec3::ZERO, right, -right, up, -up]
                .into_iter()
                .filter(|offset| sky((d + *offset * radius).normalize()))
                .count() as f32
                / 5.;
            let intensity = coverage * sun.hdr;
            if intensity <= 0. {
                continue;
            }
            if sun.size > 0. {
                out.push(overlay(
                    eye,
                    d,
                    (sun.size, sun.size),
                    sun.disc * intensity,
                    &sun.materials[0],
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
                    &sun.materials[1],
                ));
            }
        }
    }
}

#[test]
fn disc_and_glare_follow_sky_facing_and_inputs() {
    use crate::entities::Scene;
    let world = World {
        entities: vec![Entity {
            properties: [
                ("classname", "env_sun"),
                ("use_angles", "1"),
                ("angles", "0 180 0"),
                ("size", "8"),
                ("rendercolor", "100 50 0"),
            ]
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        }],
        ..Default::default()
    };
    let mut scene = Scene::new(&world);
    let draw = |scene: &Scene, forward, sky| {
        let mut out = vec![];
        scene
            .suns
            .quads(&scene.states, Vec3::ZERO, forward, |_| sky, &mut out);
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
