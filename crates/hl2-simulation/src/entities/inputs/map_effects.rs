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

/// env_citadel_energy_core StartCharge, StartDischarge and Stop.
pub(super) fn energy_core(scene: &mut Scene, d: &Delivery) -> bool {
    let cores = &mut scene.map_effects.energy_cores;
    cores.input((d.id, d.input, d.value), scene.time)
}

/// prop_scalable and prop_coreball SetScaleX, SetScaleY and SetScaleZ.
pub(super) fn scale_prop(scene: &mut Scene, d: &Delivery) -> bool {
    scene.scalable_prop_input(d.id, d.input, &d.pending.parameter)
}
