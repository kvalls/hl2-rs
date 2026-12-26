//! The materials that a map lays over the whole view (`env_screenoverlay`; Source SDK
//! CViewRender::PerformScreenOverlay): after the fade, before the HUD. Pictures of `UnlitGeneric`
//! with `$color`, `$additive` and AnimatedTexture; `Modulate` (the binoculars of d2_coast_03) is
//! not drawn yet.
use super::WeaponHud;
use anyhow::{bail, Context, Result};
use source_assets::{
    keyvalues::{self, Entry},
    vpk::Vfs,
    vtf,
};
use source_ui::canvas::{draw_texture_ex, Color, DrawTextureParams, Texture2D};
use std::collections::BTreeMap;

/// The teleporter's three have 61 frames of 128x128 each.
const MAX_BYTES: usize = 32 << 20;

pub(in crate::hud) type Pictures = BTreeMap<String, Picture>;

pub(in crate::hud) struct Picture {
    frames: Vec<Texture2D>,
    /// AnimatedTexture's frames in a second.
    rate: f64,
    color: [f32; 3],
    additive: bool,
}

impl Picture {
    fn load(vfs: &Vfs, name: &str) -> Result<Self> {
        let file = vfs.read(&format!("materials/{name}.vmt"))?;
        let text = keyvalues::decode_text(&file.context("material missing")?)?;
        let root = keyvalues::parse(&text)?;
        let material = root.first().context("material empty")?;
        if !material.key.eq_ignore_ascii_case("UnlitGeneric") {
            bail!("shader {} not drawn over the view", material.key);
        }
        let base = material.get("$basetexture").and_then(Entry::text);
        let base = base.context("$basetexture missing")?;
        let texture = vfs.read(&format!("materials/{base}.vtf"))?;
        let frames = vtf::decode_frames(&texture.context("texture missing")?, 512, MAX_BYTES)?;
        let look = look(material);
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
    Picture {
        frames: Vec::new(),
        rate,
        color,
        additive: text("$additive").is_some_and(|v| v.trim() != "0"),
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

    /// Draws `material` over the view. The 3D view's `exposure` scales it like all its materials.
    pub fn draw_screen_overlay(&self, material: Option<&str>, time: f64, exposure: f32) {
        let picture = material.and_then(|name| self.overlays.pictures.get(name));
        let Some((picture, frame)) = picture.and_then(|p| Some((p, p.frame(time)?))) else {
            return;
        };
        let light = exposure.powf(1. / 2.2);
        let [r, g, b] = picture.color.map(|c| c * light);
        let canvas = &self.canvas;
        canvas.additive(picture.additive);
        let whole = DrawTextureParams {
            dest_size: Some(glam::vec2(canvas.width(), canvas.height())),
            ..Default::default()
        };
        draw_texture_ex(canvas, frame, 0., 0., Color::new(r, g, b, 1.), whole);
        canvas.additive(false);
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
        assert!(picture.additive && picture.frame(1.).is_none());
        let shade = |value: u8| Texture2D::from_rgba8(1, 1, &[value; 4]);
        picture.frames = vec![shade(1), shade(2), shade(3)];
        let at = |time: f64| picture.frame(time).unwrap().0.rgba[0];
        assert_eq!([at(0.), at(0.05), at(3. / 23. + 0.001)], [1, 2, 1]);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_pictures_of_the_teleporter() {
        let root = source_assets::install::discover().expect("owned HL2");
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        for (name, rate, color) in [("", 30., 1.), ("2", 23., 0.2), ("3", 30., 0.2)] {
            let name = format!("effects/tp_eyefx/tpeye{name}");
            let picture = Picture::load(&vfs, &name).unwrap();
            assert_eq!((picture.rate, picture.color[0]), (rate, color));
            assert_eq!(picture.frames.len(), 61);
        }
    }
}
