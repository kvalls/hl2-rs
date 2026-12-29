//! The materials that a map lays over the whole view (`env_screenoverlay`; Source SDK
//! CViewRender::PerformScreenOverlay) after the fade and before the HUD. The map worker prepares
//! `UnlitGeneric` pictures and the RGB multipliers of `Modulate`.
use super::WeaponHud;
use anyhow::{bail, Context, Result};
use source_assets::{
    keyvalues::{self, Entry},
    vpk::Vfs,
    vtf,
};
use source_ui::canvas::{draw_texture_ex, Canvas, Color, DrawTextureParams, Texture2D};
use std::collections::BTreeMap;

/// The teleporter's three have 61 frames of 128x128 each.
const MAX_BYTES: usize = 32 << 20;

pub(in crate::hud) type Pictures = BTreeMap<String, Picture>;

pub(in crate::hud) struct Picture {
    frames: Vec<Texture2D>,
    /// AnimatedTexture's frames in a second.
    rate: f64,
    color: [f32; 3],
    blend: Blend,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Blend {
    Alpha,
    Additive,
    Modulate { double: bool, alpha: f32 },
}

impl Picture {
    fn load(vfs: &Vfs, name: &str) -> Result<Self> {
        let file = vfs.read(&format!("materials/{name}.vmt"))?;
        let text = keyvalues::decode_text(&file.context("material missing")?)?;
        let root = keyvalues::parse(&text)?;
        let material = root.first().context("material empty")?;
        let look = look(material);
        if !material.key.eq_ignore_ascii_case("UnlitGeneric")
            && !matches!(look.blend, Blend::Modulate { .. })
        {
            bail!("shader {} not drawn over the view", material.key);
        }
        let base = material.get("$basetexture").and_then(Entry::text);
        let base = base.context("$basetexture missing")?;
        let texture = vfs.read(&format!("materials/{base}.vtf"))?;
        let mut frames = vtf::decode_frames(&texture.context("texture missing")?, 512, MAX_BYTES)?;
        if let Blend::Modulate { double, alpha } = look.blend {
            let gains = gain_table();
            for frame in &mut frames {
                prepare_multiplier(&mut frame.rgba, look.color, alpha, double, &gains);
            }
        }
        Ok(Self {
            frames: (frames.iter())
                .map(|f| Texture2D::from_rgba8(f.width, f.height, &f.rgba))
                .collect(),
            ..look
        })
    }

    fn frame(&self, time: f64) -> Option<&Texture2D> {
        let count = self.frames.len().max(1);
        self.frames.get((time * self.rate) as usize % count)
    }

    fn draw(&self, canvas: &Canvas, time: f64, exposure: f32) {
        let Some(frame) = self.frame(time) else {
            return;
        };
        if matches!(self.blend, Blend::Modulate { .. }) {
            canvas.modulate_texture_2x(frame);
            return;
        }
        let light = exposure.powf(1. / 2.2);
        let [r, g, b] = self.color.map(|c| c * light);
        canvas.additive(self.blend == Blend::Additive);
        let whole = DrawTextureParams {
            dest_size: Some(glam::vec2(canvas.width(), canvas.height())),
            ..Default::default()
        };
        draw_texture_ex(canvas, frame, 0., 0., Color::new(r, g, b, 1.), whole);
        canvas.additive(false);
    }
}

/// Like source.wesl's mod2x_factor, approximate a display multiplier at display level 0.3.
/// The HUD shader decodes display RGB before blending. Store half the linear gain so the
/// two blend terms can brighten up to 2x. Compute the transfer curves once per picture.
fn gain_table() -> [u8; 511] {
    fn linear(x: f32) -> f32 {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    }
    let scale = 0.5 / linear(0.3);
    std::array::from_fn(|i| {
        let x = linear(0.3 * i as f32 / 255.) * scale;
        let display = if x <= 0.0031308 {
            x * 12.92
        } else {
            1.055 * x.powf(1. / 2.4) - 0.055
        };
        (display * 255.).round() as u8
    })
}

/// Modulate uses its own blend even when the material also sets $additive. The DX9 shader
/// setup supplies half grey for the transparent end of both modes.
fn prepare_multiplier(
    rgba: &mut [u8],
    tint: [f32; 3],
    alpha: f32,
    double: bool,
    gains: &[u8; 511],
) {
    let scale = if double { 2. } else { 1. };
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let opacity = (f32::from(pixel[3]) / 255. * alpha).clamp(0., 1.);
        for (byte, color) in pixel[..3].iter_mut().zip(tint) {
            let value = (f32::from(*byte) * color).clamp(0., 255.);
            let mixed = 127.5 + (value - 127.5) * opacity;
            *byte = gains[(mixed * scale).round() as usize];
        }
        pixel[3] = 255;
    }
}

/// How a material draws its picture, without the picture.
fn look(material: &Entry) -> Picture {
    let text = |key: &str| material.get(key).and_then(Entry::text);
    let numbers = |value: &str| -> Vec<f32> {
        let value = value.replace(['[', ']', '{', '}'], " ");
        value
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    let color = text("$color").map(numbers).unwrap_or_default();
    let color = match color[..] {
        [r, g, b] => [r, g, b],
        [all] => [all; 3],
        _ => [1.; 3],
    };
    let proxies = material.get("Proxies").map_or(&[][..], Entry::children);
    let animated = proxies
        .iter()
        .find(|p| p.key.eq_ignore_ascii_case("AnimatedTexture"));
    let rate = animated.map_or(0., |p| {
        let rate = p.get("animatedtextureframerate").and_then(Entry::text);
        rate.and_then(|r| r.parse().ok()).unwrap_or(15.)
    });
    let blend = if material.key.eq_ignore_ascii_case("Modulate") {
        let scalar = |key| {
            text(key)
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
        };
        Blend::Modulate {
            double: scalar("$mod2x").is_some_and(|v| v.trunc() != 0.),
            alpha: scalar("$alpha").unwrap_or(1.),
        }
    } else if text("$additive").is_some_and(|v| v.trim() != "0") {
        Blend::Additive
    } else {
        Blend::Alpha
    };
    Picture {
        frames: Vec::new(),
        rate,
        color,
        blend,
    }
}

impl WeaponHud {
    /// Loads the pictures that the map can lay over the view; what is wrong with them.
    pub fn load_screen_overlays<'a>(
        &mut self,
        vfs: &Vfs,
        names: impl Iterator<Item = &'a str>,
    ) -> Vec<String> {
        let mut errors = Vec::new();
        for name in names {
            match Picture::load(vfs, name) {
                Ok(picture) => {
                    self.overlays.pictures.insert(name.to_owned(), picture);
                }
                Err(error) => errors.push(format!("{name}: over the view: {error:#}")),
            }
        }
        errors
    }

    /// Only the unlit pictures use the 3D view's exposure.
    pub fn draw_screen_overlay(&self, material: Option<&str>, time: f64, exposure: f32) {
        if let Some(picture) = material.and_then(|name| self.overlays.pictures.get(name)) {
            picture.draw(&self.canvas, time, exposure);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_material_says_how_its_picture_is_drawn() {
        let text = r#"
"UnlitGeneric"
{
	"$translucent" "1"
	"$color" ".2"
	"$additive" "1"
	"$basetexture" "effects/a"
	"Proxies"
	{
		"AnimatedTexture"
		{
			"animatedtexturevar" "$basetexture"
			"animatedtextureframenumvar" "$frame"
			"animatedtextureframerate" 23
		}
	}
}"#;
        let mut picture = look(&keyvalues::parse(text).unwrap()[0]);
        assert_eq!((picture.color, picture.rate), ([0.2; 3], 23.));
        assert!(picture.blend == Blend::Additive && picture.frame(1.).is_none());
        let shade = |value: u8| Texture2D::from_rgba8(1, 1, &[value; 4]);
        picture.frames = vec![shade(1), shade(2), shade(3)];
        let at = |time: f64| picture.frame(time).unwrap().0.rgba[0];
        assert_eq!([at(0.), at(0.05), at(3. / 23. + 0.001)], [1, 2, 1]);
        let canvas = Canvas::default();
        picture.draw(&canvas, 0.05, 1.);
        let quads = canvas.drain();
        assert!(quads[0].additive && !quads[0].modulate);
        assert_eq!(quads[0].color, Color::new(0.2, 0.2, 0.2, 1.));
        assert_eq!(
            quads[0].texture.as_ref().unwrap().id(),
            picture.frames[1].id()
        );
    }

    #[test]
    fn modulation_keeps_rgb_contrast_and_accounts_for_both_alphas() {
        let gains = gain_table();
        let mut pixels = [0, 128, 160, 255, 255, 0, 20, 0, 0, 0, 0, 128];
        prepare_multiplier(&mut pixels, [1.; 3], 1., true, &gains);
        // The HUD decodes 188 to about 0.5. Both blend terms together give unit gain.
        assert_eq!(pixels[..4], [0, 188, 231, 255]);
        assert_eq!(pixels[4..8], [188, 188, 188, 255]);
        assert_eq!(pixels[8..], [102, 102, 102, 255]);
        let mut tinted = [128, 128, 128, 255];
        prepare_multiplier(&mut tinted, [0.5, 1., 2.], 0.5, true, &gains);
        assert_eq!(tinted, [145, 188, 255, 255]);
        let mut single = [0, 128, 255, 255];
        prepare_multiplier(&mut single, [1.; 3], 1., false, &gains);
        assert_eq!(single, [0, 103, 188, 255]);
    }

    #[test]
    fn modulation_takes_precedence_over_additive_and_ignores_exposure() {
        let text = r#"Modulate { "$mod2x" 1 "$additive" 1 "$alpha" 0.75 }"#;
        let mut picture = look(&keyvalues::parse(text).unwrap()[0]);
        assert_eq!(
            picture.blend,
            Blend::Modulate {
                double: true,
                alpha: 0.75
            }
        );
        picture
            .frames
            .push(Texture2D::from_rgba8(1, 1, &[120, 188, 211, 255]));
        let canvas = Canvas::default();
        for exposure in [0., 4.] {
            picture.draw(&canvas, 0., exposure);
            let quads = canvas.drain();
            assert_eq!(quads.len(), 1);
            let quad = &quads[0];
            assert!(quad.modulate && !quad.additive);
            assert_eq!(quad.color, source_ui::canvas::WHITE);
            assert_eq!(quad.texture.as_ref().unwrap().id(), picture.frames[0].id());
        }
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_binocular_overlay_modulates_individual_channels() {
        let root = source_assets::install::discover().expect("owned HL2");
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        let picture = Picture::load(&vfs, "effects/combine_binocoverlay").unwrap();
        assert_eq!(
            picture.blend,
            Blend::Modulate {
                double: true,
                alpha: 1.
            }
        );
        assert_eq!(picture.frames.len(), 1);
        let frame = &picture.frames[0].0;
        assert_eq!((frame.width, frame.height), (512, 512));
        let (pixels, remainder) = frame.rgba.as_chunks::<4>();
        assert!(remainder.is_empty());
        assert!(pixels.iter().any(|p| p[0] < 188 && p[1] > 188));
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_pictures_of_the_teleporter() {
        let root = source_assets::install::discover().expect("owned HL2");
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        for (name, rate, color) in [("", 30., 1.), ("2", 23., 0.2), ("3", 30., 0.2)] {
            let name = format!("effects/tp_eyefx/tpeye{name}");
            let picture = Picture::load(&vfs, &name).unwrap();
            assert!(!matches!(picture.blend, Blend::Modulate { .. }));
            assert_eq!((picture.rate, picture.color[0]), (rate, color));
            assert_eq!(picture.frames.len(), 61);
        }
    }
}
