//! The effect entities of [`crate::map_effects`].

use super::{Delivery, Scene};
use glam::Vec3;

/// env_muzzleflash Fire, env_dustpuff SpawnDust and env_ar2explosion Explode.
pub(super) fn burst(scene: &mut Scene, d: &Delivery) -> bool {
    crate::map_effects::burst(scene, d.world, d.id, d.class, d.input)
}

/// env_flare Start, Die and Launch.
pub(super) fn flare(scene: &mut Scene, d: &Delivery) -> bool {
    let forward = scene.states[d.id].rotation * Vec3::X;
    let now = (scene.time, forward);
    let flares = &mut scene.map_effects.flares;
    flares.input((d.id, d.input, d.value), now, &mut scene.sounds)
}

/// prop_scalable and prop_coreball SetScaleX, SetScaleY and SetScaleZ.
pub(super) fn scale_prop(scene: &mut Scene, d: &Delivery) -> bool {
    scene.scalable_prop_input(d.id, d.input, &d.pending.parameter)
}

/// func_smokevolume's three settings.
pub(super) fn smoke_volume(scene: &mut Scene, d: &Delivery) -> bool {
    scene.map_effects.smoke.input(d.id, d.input, d.value)
}

/// env_particlescript and env_effectscript SetSequence.
pub(super) fn particle_script(scene: &mut Scene, d: &Delivery) -> bool {
    let set = d.input == "setsequence";
    if set {
        let paths = &mut scene.map_effects.paths;
        paths.set_sequence(d.world, d.id, &d.pending.parameter, scene.time);
    }
    set
}

/// env_citadel_energy_core and env_alyxemp StartCharge, StartDischarge and Stop, and the latter's
/// SetTargetEnt.
pub(super) fn energy_core(scene: &mut Scene, d: &Delivery) -> bool {
    let input = (d.id, d.input, d.pending.parameter.as_str());
    let fired = (scene.map_effects.cores).input(d.world, input, scene.time);
    fired.map(|fired| fired.happen(scene, d.id)).is_some()
}
