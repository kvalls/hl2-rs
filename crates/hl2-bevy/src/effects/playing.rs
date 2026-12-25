//! The particle systems the scene plays this frame: the flames of whatever burns, and a
//! vortigaunt's charges with the glow of his hand.
use super::Effects;
use crate::{gameplay::Gameplay, simulation::Simulation};
use glam::Vec3;
use hl2_simulation::pcf_runtime::{BURNING_CHARACTER, ControlPoints, Playing};

/// C_EntityFlame's burning_character on `id` (control points: the center and the world bounds).
fn flame(id: usize, (min, max): (Vec3, Vec3)) -> Playing {
    Playing {
        key: id,
        system: BURNING_CHARACTER,
        points: ControlPoints {
            origin: (min + max) * 0.5,
            model_min: min,
            model_max: max,
        },
        stopped: false,
    }
}

pub(super) fn particle_systems(
    game: &Gameplay,
    sim: &Simulation,
    effects: &mut Effects,
    direction: Vec3,
) {
    let scene = &game.scene;
    let bodies = scene.fires.flames.keys().filter_map(|&id| {
        let state = scene.states.get(id).filter(|s| !s.killed)?;
        let around = || {
            (
                state.origin - Vec3::splat(16.),
                state.origin + Vec3::splat(16.),
            )
        };
        let bounds = sim.physics.entity_world_bounds(id);
        Some(flame(id, bounds.unwrap_or_else(around)))
    });
    // The corpse keeps the NPC's id, so its flames carry on from the body.
    let corpses = (scene.fires.burning_corpses(scene.time))
        .filter_map(|id| Some(flame(id, game.ragdolls.bounds(id, &sim.physics)?)));
    let playing: Vec<_> = bodies
        .chain(corpses)
        .chain(scene.charging_looks())
        .collect();
    let eye = Vec3::from_array(sim.eye().to_array());
    (effects.source).play(&playing, eye, direction, scene.time, sim.paused());
}
