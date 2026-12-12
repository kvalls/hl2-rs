//! `env_beam` (SDK EnvBeam.cpp CEnvBeam) and `env_sprite` (sprite.cpp CSprite): their state
//! in [`crate::env_beam::EnvBeams`] and [`crate::env_sprite::EnvSprites`].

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

/// ShowSprite, HideSprite, ToggleSprite.
pub(super) fn sprite(scene: &mut Scene, d: &Delivery) -> bool {
    scene.sprites.input(d.id, d.input)
}

/// env_steam, env_steamjet and env_smokestack: TurnOn, TurnOff, Toggle and the value inputs.
pub(super) fn steam_jet(scene: &mut Scene, d: &Delivery) -> bool {
    scene.steam_jets.input(d.id, d.input, &d.pending.parameter)
}
