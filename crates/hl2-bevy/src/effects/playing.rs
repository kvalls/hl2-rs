//! The particle systems the scene plays this frame: the flames of whatever burns, each env_fire
//! (C_FireSmoke: one system per ignition, at the dropped origin), and a vortigaunt's charges with
//! the glow of his hand, and the systems that the map places (`info_particle_system`).
use super::Effects;
use crate::{gameplay::Gameplay, simulation::Simulation};
use glam::Vec3;
use hl2_simulation::pcf_runtime::{BURNING_CHARACTER, ControlPoints, Playing, View, Views};

/// env_fire owners in the shared runtime: a flag bit, the entity and its ignition, so a
/// relight starts a fresh system while the old one dies out.
const FIRE_OWNER: usize = 1 << 62;

/// The placed systems of the map, what burns, and what a vortigaunt sends, drawn for the camera
/// that looks: a point_viewcontrol's when one is active. What stands in the miniature sky is seen
/// from the sky camera's place, while there is a sky to see.
pub(super) fn particle_systems(
    game: &Gameplay,
    sim: &Simulation,
    effects: &mut Effects,
    direction: Vec3,
    sky: Option<&crate::sky::Sky>,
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
    let env_fires = scene.env_fires.effects().map(|fire| {
        let key = FIRE_OWNER | fire.id << 16 | (fire.ignition as usize & 0xffff);
        Playing::at(key, fire.system, fire.position, false)
    });
    let playing = bodies
        .chain(corpses)
        .chain(env_fires)
        .chain(scene.charging_looks())
        .chain(scene.placed_systems());
    let eye = Vec3::from_array(sim.view_origin().to_array());
    let sky_eye = sky.and_then(|sky| sky.sun_layers(eye).1);
    let views = Views {
        world: View { eye, direction },
        sky: sky_eye.map(|eye| View { eye, direction }),
        alone: !scene.monitors.cameras.values().any(|camera| camera.on),
    };
    let light = |point: Vec3| super::frame_quads::point_light(game, point);
    // Behind the menu of a background level the game is paused and its world runs.
    let still = !sim.world_running();
    (effects.source).play(playing, (&views, &light), scene.time, still);
}

/// C_EntityFlame's burning_character on `id` (control points: the center and the world bounds).
fn flame(id: usize, (min, max): (Vec3, Vec3)) -> Playing<'static> {
    Playing::new(id, BURNING_CHARACTER, ControlPoints::around(min, max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Entity, World};
    use source_assets::pcf::{Operator, ParticleSystem};

    /// ep2_background01's lightning: the menu over a background level pauses the game, not its
    /// world; the pause menu over a gameplay map stops both.
    #[test]
    fn placed_systems_play_behind_the_menu_of_a_background_level() {
        let keys = [
            ("classname", "info_particle_system"),
            ("effect_name", "bolt"),
            ("start_active", "1"),
        ];
        let world = World {
            entities: vec![Entity {
                properties: keys.map(|(k, v)| (k.into(), v.into())).into(),
            }],
            ..Default::default()
        };
        let bolt = ParticleSystem {
            name: "bolt".into(),
            emitters: vec![Operator {
                function: "emit_instantaneously".into(),
                params: Vec::new(),
            }],
            ..Default::default()
        };
        for background in [true, false] {
            let mut game = Gameplay::synthetic(world.clone());
            game.scene.time = 1.;
            let mut sim = Simulation::new(&world, Vec3::ZERO, 0., 0., false, Vec::new());
            (sim.paused, sim.background_level) = (true, background);
            let mut effects = Effects::new(Default::default(), Default::default(), Vec::new());
            let library = &mut effects.source.pcf_library;
            (library.systems).insert("bolt".into(), std::sync::Arc::new(bolt.clone()));
            particle_systems(&game, &sim, &mut effects, Vec3::X, None);
            let live = effects.source.pcf.diagnostics.particles;
            assert_eq!(live > 0, background, "{live} particles");
        }
    }
}
