//! "Water" materials (Source SDK `materialsystem/stdshaders/water.cpp`): the look of a surface of
//! water, or of its underside.
use super::{Definition, TextureFrames, scalar, textures::Textures, vector3};
use anyhow::Result;
use bevy::math::{Vec2, Vec3};
use source_assets::keyvalues::Entry;

#[derive(Clone, Debug, Default)]
pub struct Water {
    /// `$normalmap`: its waves, frame by frame, and how many frames a second they run.
    pub waves: TextureFrames,
    pub rate: f32,
    /// Where the waves go, in textures a second (`TextureScroll` on `$bumptransform`).
    pub flow: Vec2,
    /// `$scroll1`, `$scroll2`: the same waves twice more, coarser, over them.
    pub layers: Option<[Vec2; 2]>,
    /// `$fogcolor`, linear: what deep water looks like, and `$fogstart` and `$fogend`.
    pub color: Vec3,
    pub range: [f32; 2],
    /// `$refractamount` and `$reflectamount`: how far waves bend what lies behind the surface and
    /// what it mirrors.
    pub bends: [f32; 2],
    /// The steepest wave: the most of those that a place is bent by.
    pub swing: f32,
    pub reflect_tint: Vec3,
    /// It can mirror the scene (`$reflecttexture`, no `$forcecheap`); does so at every setting
    /// (`$forceexpensive`); shows entities in it at every setting (`$reflectentities`).
    pub mirrors: bool,
    pub always: bool,
    pub entities: bool,
    /// `$abovewater 0`: seen from under the surface.
    pub beneath: bool,
}

/// A proxy's number under `key`.
fn number(proxy: &Entry, key: &str, default: f32) -> f32 {
    let text = proxy.get(key).and_then(Entry::text);
    text.and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// How far the normal of the steepest wave leans, by its height map's opacity.
fn swing(waves: &TextureFrames) -> f32 {
    let tops = waves.iter().filter_map(|mips| mips.first());
    let texels = tops.flat_map(|top| top.rgba.as_chunks::<4>().0);
    let lean = |texel: &[u8; 4]| {
        let away = texel[0].abs_diff(128).max(texel[1].abs_diff(128));
        u32::from(away) * u32::from(texel[3])
    };
    texels.map(lean).max().unwrap_or(0) as f32 / (127.5 * 255.)
}

pub(super) fn load(definition: &Definition, textures: &mut Textures) -> Result<Water> {
    let p = &definition.properties;
    let linear = |key: &str| -> Result<Vec3> {
        let color = p.get(key).map_or(Ok([1.; 3]), |v| vector3(v))?;
        Ok(Vec3::from_array(color.map(|c| c.max(0.).powf(2.2))))
    };
    let pair = |key: &str| -> Result<Vec2> {
        let [x, y, _] = p.get(key).map_or(Ok([0.; 3]), |v| vector3(v))?;
        Ok(Vec2::new(x, y))
    };
    let proxy = |name: &str, key: &str, variable: &str| {
        (definition.proxies.iter())
            .filter(|proxy| proxy.key.eq_ignore_ascii_case(name))
            .find(|proxy| {
                let of = proxy.get(key).and_then(Entry::text);
                of.is_some_and(|of| of.eq_ignore_ascii_case(variable))
            })
    };
    let flow =
        proxy("TextureScroll", "textureScrollVar", "$bumptransform").map_or(Vec2::ZERO, |scroll| {
            let angle = number(scroll, "textureScrollAngle", 0.).to_radians();
            Vec2::from_angle(angle) * number(scroll, "textureScrollRate", 1.)
        });
    let rate = proxy("AnimatedTexture", "animatedTextureVar", "$normalmap")
        .map_or(0., |frames| number(frames, "animatedTextureFrameRate", 15.));
    let set = |key: &str, default: f32| scalar(p, key, default).map(|v| v != 0.);
    let end = scalar(p, "$fogend", 0.)?;
    let waves = textures.frames(definition, "$normalmap", rate > 0.)?.1;
    Ok(Water {
        swing: swing(&waves),
        waves,
        rate,
        flow,
        layers: if p.contains_key("$scroll1") {
            Some([pair("$scroll1")?, pair("$scroll2")?])
        } else {
            None
        },
        color: linear("$fogcolor")?,
        range: [scalar(p, "$fogstart", 0.)?.min(end - 1.), end],
        bends: [
            scalar(p, "$refractamount", 0.)?,
            scalar(p, "$reflectamount", 0.8)?,
        ],
        reflect_tint: linear("$reflecttint")?,
        mirrors: p.contains_key("$reflecttexture") && !set("$forcecheap", 0.)?,
        always: set("$forceexpensive", 0.)?,
        entities: set("$reflectentities", 0.)?,
        beneath: !set("$abovewater", 1.)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_canal_water_mirrors_and_hides_what_is_deep() {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let name = "nature/water_canals_city";
        let definition = super::super::definition(&vfs, name, 0, true).unwrap();
        let mut textures = Textures {
            vfs: &vfs,
            cache: &mut Default::default(),
            frames: &mut Default::default(),
            decoded_bytes: &mut 0,
            picmip: 0,
        };
        let water = load(&definition, &mut textures).unwrap();
        assert!(water.mirrors && water.always && !water.beneath);
        assert_eq!(water.range, [0., 330.]);
        assert!(water.waves.len() > 1 && water.rate > 0., "its waves run");
        println!("the steepest wave {}, bends {:?}", water.swing, water.bends);
        assert!(water.swing > 0. && water.swing <= 1.01);
        assert!((water.color.x - (40f32 / 255.).powf(2.2)).abs() < 1e-5);
    }
}
