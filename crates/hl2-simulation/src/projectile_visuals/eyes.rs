//! Eyes drawn as sprites: scanners' and cameras' kRenderGlow eyes, and manhacks' eye and light.
use super::{ProjectileVisuals, GLOW_SUFFIX};
use crate::ai::manhack::{
    GLOW_BRIGHTNESS, GLOW_COLOR, GLOW_SCALE, GLOW_SPRITE, STUNNED_COLOR, STUNNED_SCALE,
};
use crate::ai::scanner::flash::EyeFlare;
use crate::physics::Physics;
use glam::Vec3;

/// A sprite's color at `brightness` of 1: SRC_ALPHA scales the light it adds, not the color's
/// gamma value.
pub(crate) fn dimmed(color: [u8; 3], brightness: f32) -> [u8; 3] {
    let share = brightness.clamp(0., 1.).powf(1. / 2.2);
    color.map(|c| (f32::from(c) * share).round() as u8)
}

impl ProjectileVisuals {
    /// Scanners' and cameras' lit eyes: kRenderGlow sprites, drawn without a depth test once a line from the
    /// view shows them. The SDK asks the renderer how much of the sprite shows; here it is all or
    /// nothing, and a body seen from behind hides its eye.
    pub(super) fn eye_quads(&mut self, axes: (Vec3, Vec3), view: Vec3, physics: &Physics) {
        let flares = std::mem::take(&mut self.eye_flares);
        let shows = |f: &&EyeFlare| f.forward.is_none_or(|front| front.dot(view - f.at) > 0.);
        for flare in flares.iter().filter(shows) {
            if physics
                .projectile_ray(view, flare.at, &[flare.entity])
                .is_some()
            {
                continue;
            }
            let before = self.quads.len();
            let width = self.sprites.get(flare.sprite).map(|s| s.image.width as f32);
            let size = width.unwrap_or(0.) * 0.5 * flare.eye.scale;
            self.quad(flare.sprite, flare.at, axes, size, 0., 1.);
            if let Some(quad) = self.quads.get_mut(before) {
                quad.material.push_str(GLOW_SUFFIX);
                let [r, g, b] = flare.eye.color;
                quad.color = [r, g, b, 255];
            }
        }
        self.eye_flares = flares;
    }

    /// Manhacks' eye and light: kRenderTransAdd sprites, so the world hides them as it hides the
    /// body, at brightness 164 of 255; red, or orange and smaller while stunned.
    pub(super) fn manhack_glow_quads(&mut self, axes: (Vec3, Vec3)) {
        let glows = std::mem::take(&mut self.manhack_glows);
        let width = self
            .sprites
            .get(GLOW_SPRITE)
            .map_or(0., |s| s.image.width as f32);
        for &(at, stunned) in &glows {
            let (color, scale) = if stunned {
                (STUNNED_COLOR, STUNNED_SCALE)
            } else {
                (GLOW_COLOR, GLOW_SCALE)
            };
            let before = self.quads.len();
            self.quad(GLOW_SPRITE, at, axes, width * 0.5 * scale, 0., 1.);
            if let Some(quad) = self.quads.get_mut(before) {
                let [r, g, b] = dimmed(color, GLOW_BRIGHTNESS);
                quad.color = [r, g, b, 255];
            }
        }
        self.manhack_glows = glows;
    }
}
