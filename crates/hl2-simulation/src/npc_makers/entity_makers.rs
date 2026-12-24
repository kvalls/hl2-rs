//! `env_entity_maker` (Source SDK `env_entity_maker.cpp`): each ForceSpawn makes copies of what a
//! `point_template` holds, where the maker is. The simulation says which, the host creates them.
//! None of the campaign's makers throws its copies; five look for free room first, which is not
//! done here. The class with all its options is in @OrbitalMan's PR #5.

use crate::entities::Scene;
use glam::{Mat4, Quat, Vec3};
use modkit_core::World;

/// An entity to copy, and where the copy goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Copy {
    pub source: usize,
    pub origin: Vec3,
    pub rotation: Quat,
}

/// The entities a template names (Template01 to Template16).
pub fn held_by(world: &World, template: usize) -> Vec<usize> {
    let mut held = Vec::new();
    for slot in 1..=16 {
        let name = world.entities[template].get(&format!("Template{slot:02}"));
        let Some(name) = name.filter(|name| !name.is_empty()) else {
            continue;
        };
        let named = (world.entities.iter().enumerate())
            .filter(|(id, e)| *id != template && e.is_named(name))
            .map(|(id, _)| id);
        for id in named {
            if !held.contains(&id) {
                held.push(id);
            }
        }
    }
    held
}

/// CPointTemplate::CreateInstance: the entities keep their places around the template, which
/// is where the maker is now.
pub(crate) fn copy_template(world: &World, scene: &Scene, maker: usize) -> Vec<Copy> {
    let name = world.entities[maker].get("EntityTemplate").unwrap_or("");
    let template =
        (world.entities.iter()).position(|e| e.class() == "point_template" && e.is_named(name));
    let Some(template) = template else {
        return Vec::new();
    };
    let frame = |id: usize| {
        let entity = &world.entities[id];
        let turned = entity.get("angles").and_then(modkit_core::parse_vec3);
        let rotation = crate::physics::angles(turned.unwrap_or(Vec3::ZERO));
        Mat4::from_rotation_translation(rotation, entity.origin())
    };
    let state = &scene.states[maker];
    let here = Mat4::from_rotation_translation(state.rotation, state.origin);
    let moved = here * frame(template).inverse();
    (held_by(world, template).into_iter())
        .map(|source| {
            let (_, rotation, origin) = (moved * frame(source)).to_scale_rotation_translation();
            Copy {
                source,
                origin,
                rotation,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    #[test]
    fn copies_stand_around_the_maker_as_around_the_template() {
        let own = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let world = World {
            entities: vec![
                own(&[
                    ("classname", "point_template"),
                    ("targetname", "template"),
                    ("origin", "100 0 0"),
                    ("Template01", "crowbar"),
                    ("Template02", "crate"),
                ]),
                own(&[
                    ("classname", "weapon_crowbar"),
                    ("targetname", "crowbar"),
                    ("origin", "110 0 5"),
                ]),
                own(&[
                    ("classname", "prop_physics"),
                    ("targetname", "crate"),
                    ("origin", "100 0 0"),
                    ("angles", "0 90 0"),
                ]),
                own(&[
                    ("classname", "env_entity_maker"),
                    ("targetname", "maker"),
                    ("EntityTemplate", "template"),
                    ("origin", "0 0 50"),
                    ("angles", "0 90 0"),
                ]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.states[1].killed && scene.states[2].killed);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.tick(&world, Vec3::ZERO, 0.015);
        let copies = std::mem::take(&mut scene.makers.copies);
        assert_eq!(copies.len(), 4, "twice both");
        assert_eq!(copies[0].source, 1);
        assert!(copies[0].origin.distance(Vec3::new(0., 10., 55.)) < 1e-3);
        assert_eq!(copies[1].source, 2);
        assert!(copies[1].origin.distance(Vec3::new(0., 0., 50.)) < 1e-3);
        let half_turn = Quat::from_rotation_z(std::f32::consts::PI);
        assert!(copies[1].rotation.angle_between(half_turn) < 1e-3);
        // What the template holds stays out of the world itself.
        assert!(scene.states[1].killed);
    }
}
