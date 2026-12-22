//! Directional env_sun overlays (SDK server/sun.cpp and client/c_sun.h).
use crate::{
    entities::{named, number, State},
    env_lightglow::{color, overlay, variant, Visibility, MATERIAL},
    env_sprite::{material_name, DrawVariant},
    projectile_visuals::Quad,
};
use glam::Vec3;
use modkit_core::{Entity, World};

#[derive(Debug)]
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
#[derive(Debug, Default)]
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
pub struct View<'a> {
    pub states: &'a [State],
    pub eye: Vec3,
    pub forward: Vec3,
    pub elapsed: f32,
    /// Only changes to the simulation tick require new collision queries.
    pub refresh: bool,
}

impl Sun {
    fn new(world: &World, id: usize, e: &Entity) -> Self {
        let size = number(e, "size", 16.).clamp(0., 255.);
        let outer = number(e, "overlaysize", -1.);
        Self {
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
    }
}

impl Suns {
    pub fn new(world: &World) -> Self {
        let mut suns = Self::default();
        (0..world.entities.len()).for_each(|id| suns.spawn_one(world, id));
        suns
    }
    /// Takes in entity `id` if it is a sun.
    pub fn spawn_one(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        if e.class() == "env_sun" {
            self.0.push(Sun::new(world, id, e));
        }
    }
    pub fn remove(&mut self, id: usize) {
        self.0.retain(|sun| sun.id != id);
    }
    /// Takes over what entity `id`, a sun, says otherwise than `before`. It stays on or off, and
    /// the colour an input gave it, if its own is the same.
    pub fn follow(&mut self, world: &World, id: usize, before: &Entity) {
        let Some(sun) = self.0.iter_mut().find(|sun| sun.id == id) else {
            return;
        };
        let (old, new) = (
            Sun::new(world, id, before),
            Sun::new(world, id, &world.entities[id]),
        );
        *sun = Sun {
            on: sun.on,
            disc: match old.disc == new.disc {
                true => sun.disc,
                false => new.disc,
            },
            ..new
        };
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
        visibility.prepare(self.0.len());
        for (i, sun) in self.0.iter().enumerate() {
            let d = sun.direction;
            let dot = view.forward.dot(d);
            if !sun.on || view.states[sun.id].killed || dot <= 0. {
                visibility.clear(i);
                continue;
            }
            let intensity = visibility.update(i, view.elapsed, view.refresh, || sky(d));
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
    let expected = DrawVariant::HdrGlow(3.5f32.to_bits()).material_key(MATERIAL);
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

#[test]
fn a_changed_sun_keeps_what_inputs_made_of_it() {
    let sun = |pairs: &[(&str, &str)]| Entity {
        properties: [("classname", "env_sun"), ("use_angles", "1")]
            .iter()
            .chain(pairs)
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    };
    let mut world = World {
        entities: vec![
            sun(&[("angles", "0 180 0"), ("rendercolor", "9 0 0")]),
            Entity {
                properties: vec![("classname".into(), "info_target".into())],
            },
        ],
        ..Default::default()
    };
    let mut suns = Suns::new(&world);
    suns.input(0, "turnoff", "");
    suns.input(0, "setcolor", "0 9 0");
    let moved = sun(&[("angles", "-90 180 0"), ("rendercolor", "9 0 0")]);
    let before = std::mem::replace(&mut world.entities[0], moved);
    suns.follow(&world, 0, &before);
    assert!(suns.0[0].direction.abs_diff_eq(Vec3::Z, 1e-5));
    assert!(!suns.0[0].on && suns.0[0].disc == Vec3::Y);
    let blue = sun(&[("angles", "-90 180 0"), ("rendercolor", "0 0 9")]);
    let before = std::mem::replace(&mut world.entities[0], blue);
    suns.follow(&world, 0, &before);
    assert!(!suns.0[0].on && suns.0[0].disc == Vec3::Z);
    world.entities.push(sun(&[]));
    suns.spawn_one(&world, 1);
    suns.spawn_one(&world, 2);
    suns.remove(0);
    let left: Vec<usize> = suns.0.iter().map(|sun| sun.id).collect();
    assert_eq!(left, [2]);
}
