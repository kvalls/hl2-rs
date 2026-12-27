//! `$detail` texture metadata, VMT parsing, and Source `TextureCombine` reference formulas
//! (`LightmappedGeneric`, `WorldVertexTransition`, `WorldTwoTextureBlend`,
//! `VertexLitGeneric`, `UnlitGeneric`).

use super::{Definition, MaterialData, asset_path, cached_texture, scalar, vector3};
use anyhow::{Result, bail};
use source_assets::{vpk::Vfs, vtf::GpuImage};
use std::{collections::BTreeMap, sync::Arc};

/// Source `WorldTwoTextureBlend` detail mode (lerp base toward detail by detail alpha).
pub(crate) const TWO_TEXTURE_OVER: u8 = 20;
/// Source `WorldTwoTextureBlend` `$detail_alpha_mask_base_texture 1` (2x grime mask).
pub(crate) const TWO_TEXTURE_MASK: u8 = 21;

/// Loaded `$detail` texture and shader parameters bound by a material.
#[derive(Clone, Debug)]
pub struct DetailData {
    pub texture: Option<Arc<GpuImage>>,
    pub path: String,
    pub scale: [f32; 2],
    pub blend_factor: f32,
    pub blend_mode: u8,
    pub tint: [f32; 3],
    pub srgb: bool,
    pub two_texture_blend: bool,
}

impl DetailData {
    /// Cache key distinguishing linear (`<path>`) and sRGB (`<path>#srgb`) uploads of the same VTF.
    pub fn gpu_key(&self) -> String {
        if self.srgb {
            format!("{}#srgb", self.path)
        } else {
            self.path.clone()
        }
    }

    /// Shader `detail_params.w` value: `1.0 + blend_mode` (`0.0` means disabled).
    pub fn shader_mode(&self) -> f32 {
        f32::from(self.blend_mode) + 1.0
    }
}

/// Parsed `$detail` specification before the VTF image is decoded or looked up.
#[derive(Clone, Debug)]
pub(super) struct DetailSpec {
    pub path: String,
    pub scale: [f32; 2],
    pub blend_factor: f32,
    pub blend_mode: u8,
    pub tint: [f32; 3],
    pub srgb: bool,
    pub two_texture_blend: bool,
}

impl DetailSpec {
    pub(super) fn with_texture(self, texture: Arc<GpuImage>) -> DetailData {
        DetailData {
            texture: Some(texture),
            path: self.path,
            scale: self.scale,
            blend_factor: self.blend_factor,
            blend_mode: self.blend_mode,
            tint: self.tint,
            srgb: self.srgb,
            two_texture_blend: self.two_texture_blend,
        }
    }
}

fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn parse_scale(value: Option<&str>, default: f32) -> Result<[f32; 2]> {
    let Some(raw) = value else {
        return Ok([default; 2]);
    };
    let nums: Vec<f32> = raw
        .trim()
        .trim_matches(['[', ']', '{', '}', '"'])
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok())
        .collect();
    if nums.iter().any(|v| !v.is_finite()) {
        bail!("nonfinite $detailscale");
    }
    Ok(match nums.as_slice() {
        [a] => [*a, *a],
        [a, b, ..] => [*a, *b],
        [] => [default; 2],
    })
}

/// Parses `$detail` and its parameters from a material definition, returning `Ok(None)` when
/// absent or when the shader/mode does not use Source `$detail` blending.
pub(super) fn parse(def: &Definition) -> Result<Option<DetailSpec>> {
    let two_texture_blend = def.shader.eq_ignore_ascii_case("worldtwotextureblend");
    let world = def.shader.eq_ignore_ascii_case("lightmappedgeneric")
        || def.shader.eq_ignore_ascii_case("worldvertextransition");
    let model = def.shader.eq_ignore_ascii_case("vertexlitgeneric")
        || def.shader.eq_ignore_ascii_case("unlitgeneric");
    if !two_texture_blend && !world && !model {
        return Ok(None);
    }
    let p = &def.properties;
    let Some(raw_name) = p.get("$detail").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let path = asset_path(raw_name, ".vtf")?;
    let default_scale = if two_texture_blend { 1.0 } else { 4.0 };
    let scale = parse_scale(p.get("$detailscale").map(String::as_str), default_scale)?;
    let blend_factor = scalar(p, "$detailblendfactor", 1.0)?;
    let blend_mode = if two_texture_blend {
        if scalar(p, "$detail_alpha_mask_base_texture", 0.0)?.trunc() != 0.0 {
            TWO_TEXTURE_MASK
        } else {
            TWO_TEXTURE_OVER
        }
    } else {
        match scalar(p, "$detailblendmode", 0.0)?.trunc() as i32 {
            m @ (0..=4 | 7..=9) => m as u8,
            m @ (5 | 6) if model => m as u8,
            _ => return Ok(None),
        }
    };
    // LightmappedGeneric enables sRGB reads only for mode 1; VertexLitGeneric/UnlitGeneric enable
    // sRGB reads for every mode except Mod2X (0); WorldTwoTextureBlend reads detail linear.
    let srgb = if two_texture_blend {
        false
    } else if model {
        blend_mode != 0
    } else {
        blend_mode == 1
    };
    let raw_tint = if two_texture_blend {
        [1.0; 3]
    } else if let Some(t) = p.get("$detailtint") {
        vector3(t)?
    } else {
        [1.0; 3]
    };
    // VertexLitGeneric uses SetPixelShaderConstantGammaToLinear for $detailtint.
    let tint = if !two_texture_blend && model {
        raw_tint.map(|c| srgb_to_linear(c.max(0.0)))
    } else {
        raw_tint
    };
    Ok(Some(DetailSpec {
        path,
        scale,
        blend_factor,
        blend_mode,
        tint,
        srgb,
        two_texture_blend,
    }))
}

/// Synchronously parses and loads `$detail` for a single `load_material` call.
pub(super) fn load_into(
    vfs: &Vfs,
    def: &Definition,
    name: &str,
    material: &mut MaterialData,
    (cache, decoded_bytes, errors): (
        &mut BTreeMap<String, Arc<GpuImage>>,
        &mut usize,
        &mut Vec<String>,
    ),
    quality: (i32, bool),
) {
    let spec = match parse(def) {
        Ok(Some(spec)) => spec,
        Ok(None) => return,
        Err(e) => {
            errors.push(format!("{name}: $detail: {e:#}"));
            return;
        }
    };
    let path = spec.path.clone();
    match cached_texture(cache, decoded_bytes, &path, quality, || {
        vfs.read(&path)?
            .ok_or_else(|| anyhow::anyhow!("VTF absent: {path}"))
    }) {
        Ok(image) => material.detail = Some(spec.with_texture(image)),
        Err(e) => errors.push(format!("{name}: $detail: {e:#}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec3, Vec4};

    /// CPU mirror of Source `TextureCombine` + `WorldTwoTextureBlend` detail combine in `source.wesl`.
    fn detail_combine(mode: u8, a: Vec4, d: Vec4, f: f32) -> Vec4 {
        let rgb = a.truncate();
        let drgb = d.truncate();
        match mode {
            0 => (rgb * Vec3::ONE.lerp(2.0 * drgb, f)).extend(a.w),
            1 => (rgb + f * drgb).extend(a.w),
            2 => rgb.lerp(drgb, f * d.w).extend(a.w),
            3 => a.lerp(d, f),
            4 => rgb.lerp(drgb, f * (1.0 - a.w)).extend(d.w),
            7 => {
                let c = d.x + (d.w - d.x) * a.w;
                (rgb * Vec3::splat(1.0 + (2.0 * c - 1.0) * f)).extend(a.w)
            }
            8 => a.lerp(a * d, f),
            9 => rgb.extend(a.w + (a.w * d.w - a.w) * f),
            TWO_TEXTURE_OVER => rgb.lerp(drgb, d.w).extend(a.w),
            TWO_TEXTURE_MASK => {
                let k = (2.0 * rgb).clamp(Vec3::ZERO, Vec3::ONE);
                let m = (k * d.w + Vec3::splat(1.0 - d.w)).clamp(Vec3::ZERO, Vec3::ONE);
                (m * drgb).extend(a.w)
            }
            _ => a,
        }
    }

    /// CPU mirror of Source `TextureCombinePostLighting` in `source.wesl` (model modes 5 and 6).
    fn detail_post_lighting(mode: u8, d: Vec3, f: f32) -> Vec3 {
        match mode {
            5 => f * d,
            6 => {
                let (m, a) = if f >= 0.5 {
                    (1.0 / f, 1.0 - 1.0 / f)
                } else {
                    (4.0 * f, -2.0 * f)
                };
                (m * d + Vec3::splat(a)).clamp(Vec3::ZERO, Vec3::ONE)
            }
            _ => Vec3::ZERO,
        }
    }

    fn def(shader: &str, pairs: &[(&str, &str)]) -> Definition {
        Definition {
            shader: shader.into(),
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_ascii_lowercase(), v.to_string()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn parses_world_and_model_detail_srgb_tint_and_mode_rules() {
        let world_mod2x = parse(&def(
            "LightmappedGeneric",
            &[
                ("$detail", "detail\\metal_detail_01"),
                ("$detailscale", "[6 3 9]"),
                ("$detailblendfactor", "0.75"),
                ("$detailtint", "[0.5 0.5 0.5]"),
            ],
        ))
        .unwrap()
        .unwrap();
        assert_eq!(world_mod2x.path, "materials/detail/metal_detail_01.vtf");
        assert_eq!(world_mod2x.scale, [6.0, 3.0]);
        assert_eq!(world_mod2x.blend_factor, 0.75);
        assert_eq!(world_mod2x.blend_mode, 0);
        assert!(!world_mod2x.srgb);
        assert_eq!(world_mod2x.tint, [0.5, 0.5, 0.5]);

        let world_add = parse(&def(
            "LightmappedGeneric",
            &[("$detail", "d/x"), ("$detailblendmode", "1")],
        ))
        .unwrap()
        .unwrap();
        assert_eq!(world_add.scale, [4.0, 4.0]);
        assert!(world_add.srgb);

        // Modes 5, 6 (post-lighting selfillum) and 10+ (ssbump) are unsupported on world shaders.
        for mode in ["5", "6", "10", "11"] {
            assert!(
                parse(&def(
                    "LightmappedGeneric",
                    &[("$detail", "d/x"), ("$detailblendmode", mode)],
                ))
                .unwrap()
                .is_none(),
                "world must ignore mode {mode}"
            );
        }

        // Model shaders enable modes 5/6, sRGB on any mode != 0, and gamma-to-linear $detailtint.
        let model_5 = parse(&def(
            "VertexLitGeneric",
            &[
                ("$detail", "d/x"),
                ("$detailblendmode", "5"),
                ("$detailtint", "[0.5 1 0]"),
            ],
        ))
        .unwrap()
        .unwrap();
        assert_eq!(model_5.blend_mode, 5);
        assert!(model_5.srgb);
        assert!((model_5.tint[0] - 0.21404114).abs() < 1e-4);
        assert!((model_5.tint[1] - 1.0).abs() < 1e-6);
        assert_eq!(model_5.tint[2], 0.0);

        let model_0 = parse(&def("VertexLitGeneric", &[("$detail", "d/x")]))
            .unwrap()
            .unwrap();
        assert!(!model_0.srgb);

        let wttb = parse(&def(
            "WorldTwoTextureBlend",
            &[
                ("$detail", "d/grime"),
                ("$detail_alpha_mask_base_texture", "1"),
            ],
        ))
        .unwrap()
        .unwrap();
        assert_eq!(wttb.scale, [1.0, 1.0]);
        assert_eq!(wttb.blend_mode, TWO_TEXTURE_MASK);
        assert!(!wttb.srgb);
        assert!(wttb.two_texture_blend);
    }

    #[test]
    fn detail_combine_and_post_lighting_match_source_formulas() {
        let a = Vec4::new(0.4, 0.5, 0.6, 0.25);
        let d = Vec4::new(0.8, 0.3, 0.5, 0.6);

        // Mode 0: Mod2X (0.5 neutral at factor 1, identity at factor 0)
        assert!((detail_combine(0, a, Vec4::splat(0.5), 1.0) - a).length() < 1e-6);
        assert!((detail_combine(0, a, d, 0.0) - a).length() < 1e-6);
        assert!(
            (detail_combine(0, a, d, 0.5).truncate()
                - a.truncate() * Vec3::ONE.lerp(2.0 * d.truncate(), 0.5))
            .length()
                < 1e-6
        );
        // Mode 1: RGB additive
        assert!((detail_combine(1, a, d, 0.5) - Vec4::new(0.8, 0.65, 0.85, 0.25)).length() < 1e-6);
        // Mode 2: Detail alpha over base
        assert!(
            (detail_combine(2, a, d, 0.5).truncate() - a.truncate().lerp(d.truncate(), 0.3))
                .length()
                < 1e-6
        );
        // Mode 3: Full RGBA lerp
        assert!((detail_combine(3, a, d, 0.4) - a.lerp(d, 0.4)).length() < 1e-6);
        // Mode 4: Base over detail alpha
        let m4 = detail_combine(4, a, d, 0.8);
        assert!((m4.truncate() - a.truncate().lerp(d.truncate(), 0.8 * 0.75)).length() < 1e-6);
        assert!((m4.w - d.w).abs() < 1e-6);
        // Mode 7: Mod2X selecting between detail R and A by base alpha
        let c7 = d.x + (d.w - d.x) * a.w;
        let expected7 = a.truncate() * Vec3::splat(1.0 + (2.0 * c7 - 1.0) * 0.5);
        assert!((detail_combine(7, a, d, 0.5).truncate() - expected7).length() < 1e-6);
        // Mode 8: Multiply fade
        assert!((detail_combine(8, a, d, 0.5) - a.lerp(a * d, 0.5)).length() < 1e-6);
        // Mode 9: Mask base alpha by detail alpha
        assert!((detail_combine(9, a, d, 0.5).w - (0.25 + (0.25 * 0.6 - 0.25) * 0.5)).abs() < 1e-6);
        // TwoTextureBlend over & grime mask
        assert!(
            (detail_combine(TWO_TEXTURE_OVER, a, d, 1.0)
                - a.truncate().lerp(d.truncate(), d.w).extend(a.w))
            .length()
                < 1e-6
        );
        let grime = detail_combine(TWO_TEXTURE_MASK, a, d, 1.0);
        assert!((grime.w - a.w).abs() < 1e-6);
        // Post-lighting modes 5 & 6
        assert!((detail_post_lighting(5, d.truncate(), 0.5) - 0.5 * d.truncate()).length() < 1e-6);
        assert!(
            (detail_post_lighting(6, Vec3::splat(0.75), 0.75)
                - Vec3::splat((1.0 / 0.75) * 0.75 + (1.0 - 1.0 / 0.75)))
            .length()
                < 1e-6
        );
        assert!(
            (detail_post_lighting(6, Vec3::splat(0.75), 0.25) - Vec3::splat(0.25)).length() < 1e-6
        );
    }
}
