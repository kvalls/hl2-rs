//! Landmark-relative player and entity transfer between campaign maps.
use glam::Vec3;
use modkit_core::World;

mod transfer;
pub use transfer::{Arrivals, Transfer};

pub fn landmark(world: &World, name: &str) -> Option<Vec3> {
    world
        .entities
        .iter()
        .find(|e| {
            e.class() == "info_landmark"
                && e.get("targetname")
                    .is_some_and(|n| !name.is_empty() && n.eq_ignore_ascii_case(name))
        })
        .map(|e| e.origin())
}

pub fn arrival(old: &World, new: &World, eye: Vec3, name: &str) -> Vec3 {
    landmark(old, name)
        .zip(landmark(new, name))
        .map_or_else(|| new.spawn().0, |(a, b)| eye - a + b)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn world(origin: &str) -> World {
        World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "info_landmark".into()),
                    ("targetname".into(), "station".into()),
                    ("origin".into(), origin.into()),
                ],
            }],
            ..Default::default()
        }
    }
    #[test]
    fn arrival_preserves_landmark_relative_eye_and_falls_back_to_spawn() {
        let old = world("10 20 30");
        let new = world("100 200 300");
        let eye = Vec3::new(17., 28., 39.);
        assert_eq!(
            arrival(&old, &new, eye, "station"),
            Vec3::new(107., 208., 309.)
        );
        assert_eq!(arrival(&old, &new, eye, "missing"), new.spawn().0);
    }
}

#[cfg(test)]
mod transfer_tests;
