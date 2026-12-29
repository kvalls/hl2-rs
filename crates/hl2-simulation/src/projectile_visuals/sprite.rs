//! What the sprites' materials say: their picture, how it blends, and their look.
use anyhow::{Context, Result};
use source_assets::{keyvalues, vmt_vars, vpk::Vfs, vtf};

#[derive(Clone)]
pub struct Sprite {
    pub orientation: crate::env_sprite::Orientation,
    pub image: std::sync::Arc<vtf::Image>,
    pub kind: usize,
    pub look: Look,
    /// `$ignorez` of a particle system's material.
    pub ignore_z: bool,
}
/// What a sprite's material says beside its texture and blending.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// `$alpha`, and `$color2` (all in use are grey).
    pub opacity: f32,
    pub brightness: f32,
    /// Without `$nofog`.
    pub fogged: bool,
    /// The Sprite shader's, which adds to the picture's display values (`$nosrgb`, on by default).
    pub gamma: bool,
    /// `$spritesize`, half the width of an env_particlescript's sprite.
    pub size: f32,
    /// How many pictures are loaded, and AnimatedTexture's in a second.
    pub frames: usize,
    pub rate: f32,
    /// The texture tiles, across and along (a beam or a trail).
    pub repeats: [bool; 2],
}
impl Default for Look {
    fn default() -> Self {
        Self {
            opacity: 1.,
            brightness: 1.,
            fogged: true,
            gamma: false,
            size: 100.,
            frames: 1,
            rate: 0.,
            repeats: [false; 2],
        }
    }
}
impl Look {
    /// The name of the picture that `material` shows at a time; the first has the material's.
    pub fn frame(&self, material: &str, time: f64) -> String {
        match (time * f64::from(self.rate)) as usize % self.frames.max(1) {
            0 => material.to_lowercase(),
            frame => frame_name(&material.to_lowercase(), frame),
        }
    }
}
pub(super) fn frame_name(material: &str, frame: usize) -> String {
    format!("{material}#{frame}")
}
/// A material's [`Look`], with the conditions of its keys (`srgb?$alpha`).
fn look(vfs: &Vfs, material: &str) -> Option<Look> {
    let text = vfs.read(&format!("materials/{material}.vmt")).ok()??;
    let root = keyvalues::parse(&keyvalues::decode_text(&text).ok()?).ok()?;
    let material = root.first()?;
    let properties = vmt_vars::material_properties(material.children(), true);
    let first = |key: &str| {
        let value = properties.get(key)?.trim_start_matches(['[', '{', ' ']);
        value.split_whitespace().next()?.parse::<f32>().ok()
    };
    let animated = (material.get("Proxies")).and_then(|p| p.get("AnimatedTexture"));
    let rate = animated.and_then(|a| a.get("animatedtextureframerate")?.text());
    let usual = Look::default();
    Some(Look {
        opacity: first("$alpha").unwrap_or(usual.opacity),
        brightness: first("$color2").unwrap_or(usual.brightness),
        fogged: first("$nofog").unwrap_or(0.) == 0.,
        gamma: material.key.eq_ignore_ascii_case("sprite") && first("$nosrgb").unwrap_or(1.) != 0.,
        size: first("$spritesize").unwrap_or(usual.size),
        rate: rate.and_then(|r| r.parse().ok()).unwrap_or(0.),
        ..usual
    })
}
pub fn load_sprite(vfs: &Vfs, material: &str) -> Result<Sprite> {
    load_sprite_sized(vfs, material, 512)
}
/// `load_sprite` decoded at up to `max_dimension` (sheet textures pack many frames).
pub fn load_sprite_sized(vfs: &Vfs, material: &str, max_dimension: usize) -> Result<Sprite> {
    let base = vfs
        .base_texture(material)?
        .context("projectile sprite base texture missing")?;
    let data = vfs
        .read(&format!("materials/{}.vtf", base.trim_end_matches(".vtf")))?
        .context("projectile sprite texture missing")?;
    let image = vtf::decode(&data, max_dimension)?;
    Ok(Sprite {
        orientation: crate::env_sprite::Orientation::Parallel,
        ignore_z: false,
        image: std::sync::Arc::new(image),
        look: Look {
            repeats: vtf::repeats(&data),
            ..look(vfs, material).unwrap_or_default()
        },
        // Entity render modes, not the VMTs, make these additive: the frag's
        // redglow1 is kRenderGlow and its bluelaser1 trail kRenderTransAdd.
        kind: if matches!(
            material,
            "sprites/lgtning"
                | "sprites/glow_test02"
                | "sprites/light_glow03"
                | "sprites/glow1"
                | "sprites/redglow1"
                | "sprites/bluelaser1"
                // env_spark's glow and the teleporter's sprites (kRenderTransAdd).
                | "sprites/glow01"
                | "sprites/light_glow02_noz"
                | "sprites/blueflare1"
                // CBeam/CSprite kRenderTransAdd on the RPG and gravity gun.
                | "effects/laser1_noz"
                | "sprites/orangelight1"
                | "sprites/glow04_noz"
                | "sprites/orangeflare1"
                | "sprites/orangecore1"
                | "sprites/orangecore2"
                // env_beam (kRenderTransAdd).
                | "sprites/plasma"
                | "sprites/laserbeam"
        ) {
            3
        } else {
            sprite_kind(vfs, material)
        },
    })
}
/// Kind 5: src + dest * (1 - a), the sum of sprite_dx9.cpp's two kRenderTransAlphaAdd
/// passes (src*a + dest*(1-a), then src*(1-a) + dest).
pub const KIND_ALPHA_ADD: usize = 5;
/// "Sprite" shader materials blend by $spriterendermode (sprite_dx9.cpp): kRenderGlow,
/// kRenderTransAdd and kRenderWorldGlow add src*a; kRenderTransAlphaAdd (8:
/// effects/gunshiptracer) is premultiplied. Before this, the AR2 tracer drew opaque and
/// showed its texture's black background.
fn sprite_kind(vfs: &Vfs, name: &str) -> usize {
    let mode = vfs
        .material_value(name, "$spriterendermode")
        .ok()
        .flatten()
        .and_then(|value| value.trim().parse::<i32>().ok());
    match mode {
        Some(3 | 5 | 9) => 3,
        Some(8) => KIND_ALPHA_ADD,
        _ => material_kind(vfs, name),
    }
}
/// Preserves the retained host's exact legacy flag precedence.
pub fn material_kind(vfs: &Vfs, name: &str) -> usize {
    if vfs
        .material_value(name, "$additive")
        .ok()
        .flatten()
        .as_deref()
        == Some("1")
    {
        3
    } else if vfs
        .material_value(name, "$translucent")
        .ok()
        .flatten()
        .as_deref()
        == Some("1")
    {
        2
    } else if vfs
        .material_value(name, "$alphatest")
        .ok()
        .flatten()
        .as_deref()
        == Some("1")
    {
        1
    } else {
        0
    }
}
