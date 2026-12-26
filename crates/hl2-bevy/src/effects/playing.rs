//! The particle systems the scene plays this frame: the flames of whatever burns, each env_fire
//! (C_FireSmoke: one system per ignition, at the dropped origin), and a vortigaunt's charges with
//! the glow of his hand.
use super::Effects;
use crate::{gameplay::Gameplay, simulation::Simulation};
use glam::Vec3;
use hl2_simulation::pcf_runtime::{BURNING_CHARACTER, ControlPoints, Playing, View};

/// env_fire owners in the shared runtime: a flag bit, the entity and its ignition, so a
/// relight starts a fresh system while the old one dies out.
const FIRE_OWNER: usize = 1 << 62;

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
    // PATTACH_ABSORIGIN: control point 0 is the fire's origin when it lit.
    let env_fires = scene.env_fires.effects().map(|fire| Playing {
        key: FIRE_OWNER | fire.id << 16 | (fire.ignition as usize & 0xffff),
        system: fire.system,
        points: ControlPoints {
            origin: fire.position,
            model_min: fire.position,
            model_max: fire.position,
        },
        stopped: false,
    });
    let playing: Vec<_> = bodies
        .chain(corpses)
        .chain(env_fires)
        .chain(scene.charging_looks())
        .collect();
    // The camera that draws: a point_viewcontrol's when one is active.
    let view = View {
        eye: Vec3::from_array(sim.view_origin().to_array()),
        direction,
    };
    (effects.source).play(&playing, &view, scene.time, sim.paused());
}
