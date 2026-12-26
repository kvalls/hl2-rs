//! How particular sprites are drawn, where that comes from the entity and not the material.
use bevy::image::{Image, ImageAddressMode, ImageSampler};
use hl2_simulation::ai::combine_camera;
use hl2_simulation::ai::scanner::{
    flash::EYE_SPRITE,
    spotlight::{BEAM_SPRITE, HALO_SPRITE},
};
use hl2_simulation::{projectile_visuals::Sprite, weapon_rpg::DOT_SPRITE};

/// The shader's mode for a sprite: below 0 a spotlight's, added in gamma space as Source's Sprite
/// shader does, -2 for its beam, which also fades out along its length.
pub(super) fn shading(name: &str) -> f32 {
    match name {
        BEAM_SPRITE => -2.,
        HALO_SPRITE => -1.,
        _ => 0.,
    }
}

/// The sprites drawn in kRenderGlow mode: the RPG laser dot, a scanner's eye and its halo, a
/// Combine camera's eye and flash, and
/// env_sprite's sprites (their kRenderGlow draws take the glow variant).
pub(super) fn glows(name: &str) -> bool {
    name == DOT_SPRITE
        || name == EYE_SPRITE
        || name == HALO_SPRITE
        || name == combine_camera::GLOW_SPRITE
        || name == combine_camera::FLASH_SPRITE
        || hl2_simulation::env_sprite::MATERIALS.contains(&name)
}

/// A sprite's picture, which tiles across, along, both or neither.
pub(super) fn sprite_image(sprite: &Sprite) -> Image {
    let picture = &sprite.image;
    let mut image =
        crate::rendering::image(picture.width, picture.height, picture.rgba.clone(), false);
    let [across, along] = sprite.look.repeats;
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        for (mode, tiles) in [
            (&mut sampler.address_mode_u, across),
            (&mut sampler.address_mode_v, along),
        ] {
            if tiles {
                *mode = ImageAddressMode::Repeat;
            }
        }
    }
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_spotlight_adds_in_gamma_space() {
        assert_eq!(shading(BEAM_SPRITE), -2.);
        assert_eq!(shading(HALO_SPRITE), -1.);
        assert_eq!(shading(EYE_SPRITE), 0.);
        assert_eq!(shading(DOT_SPRITE), 0.);
    }

    #[test]
    fn the_beam_itself_is_depth_tested_and_its_halo_is_not() {
        assert!(!glows(BEAM_SPRITE));
        assert!(glows(HALO_SPRITE));
        assert!(glows(EYE_SPRITE));
        assert!(glows(DOT_SPRITE));
    }
}
