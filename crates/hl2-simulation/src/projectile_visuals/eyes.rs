//! Eye sprites on scanners, Combine cameras and manhacks.
use super::{ProjectileVisuals, GLOW_SUFFIX};
use crate::ai::combine_camera;
use crate::ai::manhack::{
    GLOW_BRIGHTNESS, GLOW_COLOR, GLOW_SCALE, GLOW_SPRITE, STUNNED_COLOR, STUNNED_SCALE,
};
use crate::ai::scanner::flash::EyeFlare;
use crate::env_lightglow::Sight;
use crate::physics::Physics;
use glam::Vec3;

/// A sprite's color at `brightness` of 1: the Sprite shader's alpha scales the display value that
/// it adds.
pub(crate) fn dimmed(color: [u8; 3], brightness: f32) -> [u8; 3] {
    color.map(|c| (f32::from(c) * brightness.clamp(0., 1.)).round() as u8)
}

impl ProjectileVisuals {
    fn eye_quad(&mut self, axes: (Vec3, Vec3), flare: &EyeFlare, [r, g, b]: [u8; 3]) {
        let Some(sprite) = self.sprites.get(flare.sprite) else {
            return;
        };
        let size = f32::from(sprite.image.width) * 0.5 * flare.eye.scale;
        let before = self.quads.len();
        self.quad(flare.sprite, flare.at, axes, size, 0., 1.);
        if let Some(quad) = self.quads.get_mut(before) {
            quad.material.push_str(GLOW_SUFFIX);
            quad.color = [r, g, b, 255];
        }
    }

    /// Scanner eyes and camera photo flashes still use a single line of sight.
    pub(super) fn eye_quads(&mut self, axes: (Vec3, Vec3), view: Vec3, physics: &Physics) {
        let flares = std::mem::take(&mut self.eye_flares);
        let shows = |f: &&EyeFlare| f.forward.is_none_or(|front| front.dot(view - f.at) > 0.);
        for flare in flares.iter().filter(shows) {
            if flare.sprite == combine_camera::GLOW_SPRITE
                || physics
                    .projectile_ray(view, flare.at, &[flare.entity])
                    .is_some()
            {
                continue;
            }
            self.eye_quad(axes, flare, flare.eye.color);
        }
        self.eye_flares = flares;
    }

    /// A camera's kRenderWorldGlow uses the map sprites' depth query. Invisible collision
    /// brushes around its mount can stop a projectile while leaving the lens in view.
    pub fn camera_glows<T: Into<crate::env_lightglow::Coverage>>(
        &mut self,
        axes: (Vec3, Vec3),
        elapsed: f32,
        refresh: bool,
        open: impl Fn(Vec3, f32, f32) -> T,
    ) {
        let flares = std::mem::take(&mut self.eye_flares);
        for flare in flares
            .iter()
            .filter(|f| f.sprite == combine_camera::GLOW_SPRITE)
        {
            let (seen, active) = self.camera_visibility.entry(flare.entity).or_default();
            *active = true;
            seen.prepare(1);
            let mut sight = Sight {
                seen,
                elapsed,
                refresh,
                open: &open,
            };
            // CSprite's default proxy radius and the square lens sprite's aspect ratio.
            let fraction = sight.of(0, flare.at, 2., 1.);
            if fraction > 0. {
                self.eye_quad(axes, flare, dimmed(flare.eye.color, fraction));
            }
        }
        self.camera_visibility
            .retain(|_, (_, active)| std::mem::take(active));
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

#[cfg(test)]
mod tests {
    use super::{combine_camera, EyeFlare, Physics, ProjectileVisuals};
    use crate::ai::scanner::flash::{Eye, EYE_SPRITE};
    use crate::projectile_visuals::Sprite;
    use glam::Vec3;

    const AXES: (Vec3, Vec3) = (Vec3::Y, Vec3::Z);

    fn camera() -> (ProjectileVisuals, EyeFlare) {
        let mut visuals = ProjectileVisuals::empty();
        let sprite = Sprite {
            orientation: crate::env_sprite::Orientation::Parallel,
            image: std::sync::Arc::new(source_assets::vtf::Image {
                width: 64,
                height: 64,
                rgba: vec![255; 64 * 64 * 4],
                format: 0,
                translucent: false,
                mips: Vec::new(),
            }),
            kind: 3,
            look: Default::default(),
            ignore_z: false,
        };
        for name in [
            combine_camera::GLOW_SPRITE,
            combine_camera::FLASH_SPRITE,
            EYE_SPRITE,
        ] {
            visuals.sprites.insert(name.into(), sprite.clone());
        }
        let light = EyeFlare {
            entity: 7,
            at: Vec3::X * 100.,
            forward: None,
            sprite: combine_camera::GLOW_SPRITE,
            eye: Eye {
                color: [0, 164, 0],
                scale: 0.4,
            },
        };
        visuals.eye_flares.push(light);
        (visuals, light)
    }

    #[test]
    fn only_the_camera_world_glow_uses_the_depth_proxy() {
        let (mut visuals, light) = camera();
        visuals.eye_flares.push(EyeFlare {
            sprite: combine_camera::FLASH_SPRITE,
            ..light
        });
        visuals.eye_flares.push(EyeFlare {
            sprite: EYE_SPRITE,
            entity: 8,
            forward: Some(-Vec3::X),
            ..light
        });
        let physics = Physics::new(&modkit_core::World::default());
        visuals.eye_quads(AXES, Vec3::ZERO, &physics);
        assert_eq!(visuals.quads.len(), 2);
        assert_eq!(visuals.quads[0].material, "sprites/light_glow03#glow");
        assert_eq!(visuals.quads[1].material, "sprites/blueflare1#glow");
        visuals.quads.clear();
        visuals.camera_glows(AXES, 0.1, true, |at, radius, aspect| {
            assert_eq!((at, radius, aspect), (light.at, 2., 1.));
            0.5_f32
        });
        assert_eq!(visuals.quads.len(), 1);
        let quad = &visuals.quads[0];
        assert_eq!(quad.material, "sprites/glow1#glow");
        assert_eq!(quad.color, [0, 82, 0, 255]);
        assert!((quad.positions[2].distance(quad.positions[1]) - 25.6).abs() < 0.001);
        visuals.quads.clear();
        visuals.camera_glows(AXES, 0.1, true, |_, _, _| 0.0_f32);
        assert!(visuals.quads.is_empty());
    }

    #[test]
    fn a_missing_eye_forgets_its_fade_without_affecting_another_camera() {
        let (mut visuals, first) = camera();
        visuals.eye_flares.push(EyeFlare {
            entity: 9,
            at: first.at * 2.,
            ..first
        });
        visuals.camera_glows(AXES, 0.1, true, |at, _, _| {
            if at == first.at {
                0.5_f32
            } else {
                1.0_f32
            }
        });
        visuals.eye_flares.remove(0);
        visuals.quads.clear();
        visuals.camera_glows(AXES, 0., false, |_, _, _| -> f32 { panic!() });
        assert_eq!(visuals.quads.len(), 1);
        assert_eq!(visuals.quads[0].color, [0, 164, 0, 255]);
        visuals.eye_flares.push(first);
        visuals.quads.clear();
        visuals.camera_glows(AXES, 0.03125, true, |_, _, _| 1.0_f32);
        assert_eq!(visuals.quads.len(), 2);
        assert_eq!(visuals.quads[0].color, [0, 164, 0, 255]);
        assert_eq!(visuals.quads[1].color, [0, 82, 0, 255]);
    }
}
