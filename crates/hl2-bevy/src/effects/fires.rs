//! Particle fires: C_EntityFlame's burning_character on burning props and corpses, and
//! C_FireSmoke's env_fire systems (one per ignition, at the dropped origin).
use super::Effects;
use crate::gameplay::Gameplay;
use crate::simulation::Simulation;
use glam::Vec3;
use hl2_simulation::pcf_runtime::{BURNING_CHARACTER, ControlPoints, View};

/// env_fire owners in the shared runtime: a flag bit, the entity and its ignition, so a
/// relight starts a fresh system while the old one dies out.
const FIRE_OWNER: usize = 1 << 62;

/// Starts, stops, advances and draws every particle fire for this frame.
pub(super) fn present(game: &Gameplay, sim: &Simulation, effects: &mut Effects, direction: Vec3) {
    let points = |(min, max): (Vec3, Vec3)| ControlPoints {
        origin: (min + max) * 0.5,
        model_min: min,
        model_max: max,
    };
    let fires = &game.scene.fires;
    let bodies = fires.flames.keys().filter_map(|&id| {
        let state = game.scene.states.get(id).filter(|s| !s.killed)?;
        let bounds = sim.physics.entity_world_bounds(id).unwrap_or((
            state.origin - Vec3::splat(16.),
            state.origin + Vec3::splat(16.),
        ));
        Some((id, BURNING_CHARACTER, points(bounds)))
    });
    // The corpse keeps the NPC's id, so its flames carry on from the body.
    let corpses = fires.burning_corpses(game.scene.time).filter_map(|id| {
        let bounds = game.ragdolls.bounds(id, &sim.physics)?;
        Some((id, BURNING_CHARACTER, points(bounds)))
    });
    // PATTACH_ABSORIGIN: control point 0 is the fire's origin when it lit.
    let env_fires = game.scene.env_fires.effects().map(|fire| {
        let owner = FIRE_OWNER | fire.id << 16 | (fire.ignition as usize & 0xffff);
        (owner, fire.system, points((fire.position, fire.position)))
    });
    let flames: Vec<_> = bodies.chain(corpses).chain(env_fires).collect();
    // The camera that draws: a point_viewcontrol's when one is active.
    let view = View {
        eye: Vec3::from_array(sim.view_origin().to_array()),
        direction,
    };
    effects
        .source
        .burning(&flames, &view, game.scene.time, sim.paused());
}
