//! Whether anything a drone's picture can show has changed since the last one, without drawing
//! it. Changes of light alone (a switched lamp, the flashlight) are not told apart from
//! nothing in a low picture; `force` draws anyway. What moves behind a wall in the direction of
//! the view does count: a picture too many costs a millisecond, one too few misleads.
use crate::drone::{Pose, Quality, survey};
use glam::Vec3;
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Movement below this much of a unit is none.
const STEP: f32 = 1. / 8.;

/// A model reaches at most about this far from its origin.
const AROUND: f32 = 160.;

pub fn text(value: &serde_json::Value) -> u64 {
    let mut hash = DefaultHasher::new();
    value.to_string().hash(&mut hash);
    hash.finish()
}

pub fn picture((sim, game): (&Simulation, &Gameplay), pose: Pose, quality: Quality) -> u64 {
    let mut hash = DefaultHasher::new();
    let point = |hash: &mut DefaultHasher, v: Vec3| {
        v.to_array().map(|c| (c / STEP).round() as i64).hash(hash);
    };
    let world = &game.world;
    (&world.name, quality).hash(&mut hash);
    point(&mut hash, pose.origin);
    [pose.pitch, pose.yaw]
        .map(|a| (a * 20.).round() as i32)
        .hash(&mut hash);
    let counts = [
        world.surfaces.len(),
        world.overlays.len(),
        world.model_instances.len(),
        world.opened.len(),
    ];
    (counts, &world.brush_side_materials).hash(&mut hash);
    for plane in world.brushes.iter().flat_map(|b| &b.planes) {
        (
            plane.normal.to_array().map(f32::to_bits),
            plane.distance.to_bits(),
        )
            .hash(&mut hash);
    }
    game.impacts.marks.iter().for_each(|m| m.id.hash(&mut hash));
    let camera = survey::camera(pose, [16, 9]);
    let in_view = |id: usize, origin: Vec3| {
        // A brush entity's origin may be anywhere; without a collider so may the brush.
        let model = world.entities[id].get("model").unwrap_or_default();
        let around = (origin - AROUND, origin + AROUND);
        let bounds = sim.physics.entity_world_bounds(id);
        match (model.starts_with('*'), bounds) {
            (true, None) => true,
            (true, Some(bounds)) => camera.sees(bounds),
            // Of no model there is nothing to see.
            (false, _) => !model.is_empty() && camera.sees(around),
        }
    };
    for id in 0..world.entities.len() {
        let Some(state) = game.scene.states.get(id).filter(|s| s.is_visible()) else {
            continue;
        };
        if !in_view(id, state.origin) {
            continue;
        }
        id.hash(&mut hash);
        point(&mut hash, state.origin);
        // An eighth of a unit at an arm's length.
        point(&mut hash, state.rotation * Vec3::new(32., 0., 0.));
        point(&mut hash, state.rotation * Vec3::new(0., 32., 0.));
        state.animation.hash(&mut hash);
    }
    if quality == Quality::Full {
        // Light, textures and animation move with the clock.
        game.scene.time.to_bits().hash(&mut hash);
    }
    hash.finish()
}
