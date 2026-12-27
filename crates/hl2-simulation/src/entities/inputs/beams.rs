//! `env_beam` (SDK EnvBeam.cpp CEnvBeam), `env_sprite` (sprite.cpp CSprite) and the other
//! effect entities: their state in [`crate::env_beam::EnvBeams`], [`crate::env_sprite::EnvSprites`]
//! and the effect modules.

use super::{Delivery, Scene};

/// TurnOn, TurnOff, Toggle, StrikeOnce.
pub(super) fn beam(scene: &mut Scene, d: &Delivery) -> bool {
    let time = scene.time;
    scene.beams.input(d.id, d.input, time)
}

/// StartSpark, StopSpark, ToggleSpark, SparkOnce (EnvSpark.cpp).
pub(super) fn spark(scene: &mut Scene, d: &Delivery) -> bool {
    let time = scene.time;
    match scene.env_sparks.input(d.id, d.input, time) {
        Some(true) => scene.spark_now(d.id),
        Some(false) => {}
        None => return false,
    }
    true
}

/// env_splash's Splash (effects.cpp CEnvSplash), resolved with the world later in the tick.
pub(super) fn splash(scene: &mut Scene, d: &Delivery) -> bool {
    scene.env_splashes.input(d.id, d.input)
}

/// ShowSprite, HideSprite, ToggleSprite.
pub(super) fn sprite(scene: &mut Scene, d: &Delivery) -> bool {
    scene.sprites.input(d.id, d.input, &d.pending.parameter)
}

/// env_steam, env_steamjet and env_smokestack: TurnOn, TurnOff, Toggle and the value inputs.
pub(super) fn steam_jet(scene: &mut Scene, d: &Delivery) -> bool {
    scene.steam_jets.input(d.id, d.input, &d.pending.parameter)
}

/// env_fire (StartFire, Extinguish, ExtinguishTemporary, Enable, Disable), env_firesource and
/// env_firesensor (Enable, Disable).
pub(super) fn fire(scene: &mut Scene, d: &Delivery) -> bool {
    let time = scene.time;
    let handled = scene.env_fires.input(d.id, d.input, d.value, time);
    scene.apply_fire_events();
    handled
}

pub(super) fn dust(scene: &mut Scene, d: &Delivery) -> bool {
    scene.states[d.id].enabled = match d.input {
        "turnon" => true,
        "turnoff" => false,
        _ => return false,
    };
    true
}
