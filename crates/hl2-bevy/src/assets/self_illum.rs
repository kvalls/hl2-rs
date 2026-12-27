//! Self-illumination (Source SDK `vertexlitgeneric_dx9_helper.cpp`, `vertexlit_and_unlit_generic_ps2x.fxc`,
//! `vertexlit_and_unlit_generic_bump_ps2x.fxc`, `skin_ps20b.fxc`):
//! `diffuse = lerp(diffuse, tint * albedo, mask)`, before specular. The mask is the base alpha;
//! on VertexLitGeneric a `$selfillummask` texture replaces it, `$selfillumfresnel` scales it by
//! a ramp of the vertex normal facing the eye, and `$selfillum_envmapmask_alpha` (non-bumped,
//! no `$selfillum` needed) takes it from the envmap mask's alpha times 8, glowing past 1.
use super::{Definition, scalar, vector3};
use anyhow::{Context, Result};
use source_assets::vtf::GpuImage;

/// Where the self-illumination mask comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    BaseAlpha = 1,
    /// The `$selfillummask` texture's RGB.
    Mask = 2,
    /// The envmap mask's alpha × 8 (`$selfillum_envmapmask_alpha`).
    EnvmapMaskAlpha = 3,
    /// All of it, up to the tint of 1 (a look's `glow`).
    Whole = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelfIllum {
    pub tint: [f32; 3],
    pub mode: Mode,
    /// `$selfillumfresnel`: scale, bias, exponent and brightness from
    /// `$selfillumfresnelminmaxexp` (min, max, exp): `saturate(pow(N·V, exp) * scale + bias)`.
    pub fresnel: Option<[f32; 4]>,
}

/// The material's self-illumination, or `None`. Without a translucent base only the
/// VertexLitGeneric mask and Fresnel modes keep the flag, as in the SDK.
pub(super) fn parse(definition: &Definition, base: Option<&GpuImage>) -> Result<Option<SelfIllum>> {
    let p = &definition.properties;
    let shader = definition.shader.to_ascii_lowercase();
    let vertex_lit = shader == "vertexlitgeneric";
    if !vertex_lit && shader != "lightmappedgeneric" {
        return Ok(None);
    }
    let tint = p.get("$selfillumtint").map_or(Ok([1.; 3]), |tint| {
        vector3(tint).context("invalid VMT $selfillumtint")
    })?;
    let defined = |key: &str| p.get(key).is_some_and(|v| !v.trim().is_empty());
    if vertex_lit
        && scalar(p, "$selfillum_envmapmask_alpha", 0.)? != 0.
        && defined("$envmapmask")
        && defined("$envmap")
        && !defined("$bumpmap")
    {
        let mode = Mode::EnvmapMaskAlpha;
        return Ok(Some(SelfIllum {
            tint,
            mode,
            fresnel: None,
        }));
    }
    if scalar(p, "$selfillum", 0.)?.trunc() == 0. {
        return Ok(None);
    }
    let mask = vertex_lit && defined("$selfillummask");
    let fresnel =
        if vertex_lit && scalar(p, "$selfillumfresnel", 0.)?.trunc() != 0. && !defined("$detail") {
            Some(fresnel_ramp(p.get("$selfillumfresnelminmaxexp"))?)
        } else {
            None
        };
    if !base.is_some_and(|base| base.translucent) && !mask && fresnel.is_none() {
        return Ok(None);
    }
    // The Fresnel shader variant has no mask texture.
    let mode = if mask && fresnel.is_none() {
        Mode::Mask
    } else {
        Mode::BaseAlpha
    };
    Ok(Some(SelfIllum {
        tint,
        mode,
        fresnel,
    }))
}

/// Scale, bias, exponent and brightness of `$selfillumfresnelminmaxexp` (defaults 0, 1, 1).
fn fresnel_ramp(value: Option<&String>) -> Result<[f32; 4]> {
    let [min, max, exp] = value.map_or(Ok([0., 1., 1.]), |v| {
        vector3(v).context("invalid VMT $selfillumfresnelminmaxexp")
    })?;
    let bias = if max == 0. { 0. } else { min / max };
    Ok([1. - bias, bias, exp, max])
}

#[cfg(test)]
mod tests {
    use super::{Mode, SelfIllum, parse};
    use crate::assets::Definition;
    use source_assets::vtf::{GpuFormat, GpuImage};

    fn definition(shader: &str, pairs: &[(&str, &str)]) -> Definition {
        Definition {
            shader: shader.into(),
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    fn image(translucent: bool) -> GpuImage {
        GpuImage {
            width: 1,
            height: 1,
            data: vec![0; 4],
            pixel_format: GpuFormat::Rgba8,
            vtf_format: 15,
            translucent,
        }
    }

    fn illum(tint: [f32; 3], mode: Mode, fresnel: Option<[f32; 4]>) -> Option<SelfIllum> {
        Some(SelfIllum {
            tint,
            mode,
            fresnel,
        })
    }

    #[test]
    fn base_alpha_self_illum_needs_a_translucent_base() {
        let lit = definition("LightmappedGeneric", &[("$selfillum", "1")]);
        assert_eq!(
            parse(&lit, Some(&image(true))).unwrap(),
            illum([1.; 3], Mode::BaseAlpha, None)
        );
        assert_eq!(parse(&lit, Some(&image(false))).unwrap(), None);
        assert_eq!(parse(&lit, None).unwrap(), None);
        let tinted = definition(
            "VertexLitGeneric",
            &[("$selfillum", "1"), ("$selfillumtint", "[2 1 .5]")],
        );
        let tint = [2., 1., 0.5];
        assert_eq!(
            parse(&tinted, Some(&image(true))).unwrap(),
            illum(tint, Mode::BaseAlpha, None)
        );
        let unlit = definition("UnlitGeneric", &[("$selfillum", "1")]);
        assert_eq!(parse(&unlit, Some(&image(true))).unwrap(), None);
    }

    #[test]
    fn vertex_lit_masks_and_fresnel_light_an_opaque_base() {
        // The Combine soldier: an opaque base and a separate mask.
        let soldier = definition(
            "VertexLitGeneric",
            &[
                ("$selfillum", "1"),
                ("$selfillummask", "m"),
                ("$selfillumtint", "[4 4 .1]"),
            ],
        );
        let opaque = Some(image(false));
        assert_eq!(
            parse(&soldier, opaque.as_ref()).unwrap(),
            illum([4., 4., 0.1], Mode::Mask, None)
        );
        // The antlion: min .2, max 2.2, exp 3 -> bias .2/2.2, scale 1 - bias, brightness 2.2.
        let antlion = definition(
            "VertexLitGeneric",
            &[
                ("$selfillum", "1"),
                ("$selfillumfresnel", "1"),
                ("$selfillumfresnelminmaxexp", "[0.2 2.2 3]"),
            ],
        );
        let ramp = parse(&antlion, opaque.as_ref())
            .unwrap()
            .unwrap()
            .fresnel
            .unwrap();
        let bias = 0.2 / 2.2;
        assert!((ramp[0] - (1. - bias)).abs() < 1e-6 && (ramp[1] - bias).abs() < 1e-6);
        assert_eq!((ramp[2], ramp[3]), (3., 2.2));
        // A $detail turns the Fresnel mode off, so the opaque base no longer self-illuminates.
        let mut detailed = antlion;
        detailed.properties.insert("$detail".into(), "d".into());
        assert_eq!(parse(&detailed, opaque.as_ref()).unwrap(), None);
        // LightmappedGeneric has neither mode.
        let world = definition(
            "LightmappedGeneric",
            &[("$selfillum", "1"), ("$selfillummask", "m")],
        );
        assert_eq!(parse(&world, opaque.as_ref()).unwrap(), None);
    }

    #[test]
    fn envmap_mask_alpha_self_illum_needs_the_mask_and_no_bump() {
        let pairs = [
            ("$selfillum_envmapmask_alpha", "1"),
            ("$envmap", "env_cubemap"),
            ("$envmapmask", "m"),
        ];
        let panel = definition("VertexLitGeneric", &pairs);
        let opaque = Some(image(false));
        assert_eq!(
            parse(&panel, opaque.as_ref()).unwrap(),
            illum([1.; 3], Mode::EnvmapMaskAlpha, None)
        );
        let mut bumped = definition("VertexLitGeneric", &pairs);
        bumped.properties.insert("$bumpmap".into(), "n".into());
        assert_eq!(parse(&bumped, opaque.as_ref()).unwrap(), None);
        let unmasked = definition("VertexLitGeneric", &pairs[..2]);
        assert_eq!(parse(&unmasked, opaque.as_ref()).unwrap(), None);
    }
}
