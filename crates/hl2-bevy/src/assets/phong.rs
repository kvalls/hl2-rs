//! Phong specular on VertexLitGeneric (Source SDK `vertexlitgeneric_dx9_helper.cpp` routes
//! `$phong` to the skin shader; `skin_ps20b.fxc`, `common_vertexlitgeneric_dx9.h`): per local
//! light `pow(saturate(R·L), exponent) * saturate(N·L) * color * atten`, summed, then
//! `* specMask * fresnelRanges * phongBoost * tint`. The helper resolves the constants this
//! module mirrors: exponent from `$phongexponent` (> 0) else the exponent texture's red
//! channel (`1 + 149·r`, or `1 + factor·r` with `$phongexponentfactor`); tint from
//! `$phongtint`, where `[0 0 0]` is white unless `$phongalbedotint` and an exponent texture
//! make it the albedo lerped by the texture's green channel (sentinel −1); fresnel ranges
//! encoded `((mid−min)·2, mid, (max−mid)·2)` (default `[0 0.5 1]`); boost default 1. The
//! shader selects bump alpha, or base alpha on the fast path or with `$basemapalphaphongmask`.
use super::{Definition, MaterialData, asset_path, scalar, vector3};
use anyhow::{Context, Result};
use source_assets::vtf::GpuImage;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct PhongData {
    /// `$phongexponent` when > 0, else the −1 sentinel (exponent texture, or 0 fast path).
    pub exponent: f32,
    /// `$phongexponentfactor`: 0 when absent, else the shader reads `1 + factor·r`.
    pub exponent_factor: f32,
    /// Resolved `$phongtint`; a negative red channel is the albedo-tint sentinel.
    pub tint: [f32; 3],
    /// `$phongboost`, default 1.
    pub boost: f32,
    /// Encoded `$phongfresnelranges`: `((mid−min)·2, mid, (max−mid)·2)`.
    pub fresnel_ranges: [f32; 3],
    /// `$basemapalphaphongmask`: the spec mask is the base alpha.
    pub base_alpha_mask: bool,
    /// A feature that forces the skin shader's non-fast path even without a bump map or
    /// exponent texture (`$detail`, `$selfillum`, `$phongwarptexture`, `$rimlight`,
    /// `$blendtintbybasealpha`, or a translucent base with no base-alpha specular mask).
    pub fastpath_extras: bool,
    /// The `$phongexponenttexture` image (red exponent, green albedo-tint mask).
    pub exponent_texture: Option<Arc<GpuImage>>,
    pub exponent_texture_path: Option<String>,
}

/// The material's phong constants, or `None` without `$phong 1` on VertexLitGeneric.
pub(super) fn parse(definition: &Definition) -> Result<Option<PhongData>> {
    let p = &definition.properties;
    if !definition.shader.eq_ignore_ascii_case("vertexlitgeneric")
        || scalar(p, "$phong", 0.)?.trunc() == 0.
    {
        return Ok(None);
    }
    let defined = |key: &str| p.get(key).is_some_and(|v| !v.trim().is_empty());
    let exponent_texture_path = if defined("$phongexponenttexture") {
        Some(
            asset_path(p["$phongexponenttexture"].trim(), ".vtf")
                .context("invalid VMT $phongexponenttexture")?,
        )
    } else {
        None
    };
    let exponent_factor = scalar(p, "$phongexponentfactor", 0.)?;
    let exponent_value = scalar(p, "$phongexponent", 0.)?;
    let exponent = if exponent_factor != 0. {
        // The factor travels in its own uniform; the texture supplies the exponent.
        -1.
    } else if exponent_value > 0. {
        exponent_value
    } else {
        -1.
    };
    let has_tint_map =
        exponent_texture_path.is_some() && scalar(p, "$phongalbedotint", 0.)?.trunc() != 0.;
    let mut tint = p.get("$phongtint").map_or(Ok([1.; 3]), |tint| {
        vector3(tint).context("invalid VMT $phongtint")
    })?;
    if tint == [0.; 3] {
        // All-zero tint has no constant: white, or the albedo sentinel with a tint map.
        if has_tint_map {
            tint[0] = -1.;
        } else {
            tint = [1.; 3];
        }
    }
    let boost = if defined("$phongboost") {
        scalar(p, "$phongboost", 1.)?
    } else {
        1.
    };
    let fresnel_ranges = match p.get("$phongfresnelranges") {
        Some(ranges) => {
            let [min, mid, max] = vector3(ranges).context("invalid VMT $phongfresnelranges")?;
            [(mid - min) * 2., mid, (max - mid) * 2.]
        }
        None => [1., 0.5, 1.],
    };
    Ok(Some(PhongData {
        exponent,
        exponent_factor,
        tint,
        boost,
        fresnel_ranges,
        base_alpha_mask: scalar(p, "$basemapalphaphongmask", 0.)?.trunc() != 0.,
        fastpath_extras: defined("$phongwarptexture")
            || scalar(p, "$rimlight", 0.)?.trunc() != 0.
            || scalar(p, "$blendtintbybasealpha", 0.)?.trunc() != 0.,
        exponent_texture: None,
        exponent_texture_path,
    }))
}

/// Map planning and late precache both parse before resolving any exponent image.
pub(super) fn parse_into(
    name: &str,
    def: &Definition,
    material: &mut MaterialData,
) -> Option<String> {
    match parse(def) {
        Ok(phong) => {
            material.phong = phong;
            None
        }
        Err(error) => Some(format!("{name}: phong: {error:#}")),
    }
}

/// Resolve skin fast-path eligibility before uploads drop the decoded pixels.
/// A missing exponent map leaves the shader's white fallback and the other constants intact.
pub(super) fn finish(
    material: &mut MaterialData,
    name: &str,
    errors: &mut Vec<String>,
    load: impl FnOnce(&str) -> Result<Arc<GpuImage>, String>,
) {
    let Some(phong) = &mut material.phong else {
        return;
    };
    phong.fastpath_extras |= material.detail.is_some()
        || material.self_illum.is_some()
        || (!phong.base_alpha_mask && material.base.as_ref().is_some_and(|base| base.translucent));
    if let Some(path) = &phong.exponent_texture_path {
        match load(path) {
            Ok(image) => phong.exponent_texture = Some(image),
            Err(error) => errors.push(format!("{name}: phong exponent texture: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::assets::Definition;

    fn definition(pairs: &[(&str, &str)]) -> Definition {
        Definition {
            shader: "VertexLitGeneric".into(),
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn phong_off_or_wrong_shader_is_none() {
        assert!(parse(&definition(&[])).unwrap().is_none());
        assert!(parse(&definition(&[("$phong", "0")])).unwrap().is_none());
        let unlit = Definition {
            shader: "UnlitGeneric".into(),
            ..definition(&[("$phong", "1")])
        };
        assert!(parse(&unlit).unwrap().is_none());
    }

    #[test]
    fn defaults_follow_the_skin_helper() {
        // Bare $phong 1: texture exponent sentinel, white tint, boost 1, default ranges.
        let phong = parse(&definition(&[("$phong", "1")])).unwrap().unwrap();
        assert_eq!(phong.exponent, -1.);
        assert_eq!(phong.exponent_factor, 0.);
        assert_eq!(phong.tint, [1.; 3]);
        assert_eq!(phong.boost, 1.);
        assert_eq!(phong.fresnel_ranges, [1., 0.5, 1.]);
        assert!(!phong.base_alpha_mask);
        assert!(!phong.fastpath_extras);
        assert_eq!(phong.exponent_texture_path, None);
        let extras = parse(&definition(&[("$phong", "1"), ("$rimlight", "1")]))
            .unwrap()
            .unwrap();
        assert!(extras.fastpath_extras);
        // A zero exponent is the sentinel, not a constant (the helper requires > 0).
        let zero = parse(&definition(&[("$phong", "1"), ("$phongexponent", "0")]))
            .unwrap()
            .unwrap();
        assert_eq!(zero.exponent, -1.);
        let constant = parse(&definition(&[("$phong", "1"), ("$phongexponent", "15")]))
            .unwrap()
            .unwrap();
        assert_eq!(constant.exponent, 15.);
    }

    #[test]
    fn fast_path_depends_on_enabled_features_and_decoded_alpha() {
        use crate::assets::MaterialData;
        use source_assets::vtf::{GpuFormat, GpuImage};
        for (translucent, base_mask, slow) in
            [(false, "0", false), (true, "0", true), (true, "1", false)]
        {
            let mut mat = MaterialData {
                base: Some(std::sync::Arc::new(GpuImage {
                    width: 1,
                    height: 1,
                    pixel_format: GpuFormat::Rgba8,
                    vtf_format: 0,
                    data: vec![255; 4],
                    translucent,
                })),
                ..Default::default()
            };
            let def = definition(&[
                ("$phong", "1"),
                ("$basemapalphaphongmask", base_mask),
                ("$rimlight", "0"),
                ("$selfillum", "0"),
                ("$blendtintbybasealpha", "0"),
            ]);
            assert_eq!(super::parse_into("test", &def, &mut mat), None);
            super::finish(&mut mat, "test", &mut Vec::new(), |_| unreachable!());
            assert_eq!(mat.phong.unwrap().fastpath_extras, slow);
        }
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_late_phong_materials_parse() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        let mut errors = Vec::new();
        let mut textures = std::collections::BTreeMap::new();
        let material = crate::assets::load_material(
            &vfs,
            "models/combine_strider/striderdecalsheet",
            &mut textures,
            &mut Default::default(),
            &mut 0,
            &mut errors,
            (0, true, false),
        );
        let phong = material.phong.unwrap_or_else(|| panic!("{errors:?}"));
        assert_eq!(phong.boost, 5.);
        let path = phong.exponent_texture_path.unwrap();
        assert_eq!(path, "materials/models/combine_strider/striderphong.vtf");
        let tex = phong
            .exponent_texture
            .unwrap_or_else(|| panic!("{errors:?}"));
        assert!(std::sync::Arc::ptr_eq(&textures[&path], &tex));
    }

    #[test]
    fn tint_sentinels_and_ranges() {
        // [0 0 0] tint with an albedo tint map: the sentinel.
        let soldier = definition(&[
            ("$phong", "1"),
            ("$phongtint", "[0 0 0]"),
            ("$phongalbedotint", "1"),
            ("$phongexponenttexture", "models/combine_soldier/phong"),
            ("$phongboost", "5"),
            ("$phongfresnelranges", "[.1 .5 1.0]"),
        ]);
        let phong = parse(&soldier).unwrap().unwrap();
        assert_eq!(phong.tint, [-1., 0., 0.]);
        assert_eq!(phong.boost, 5.);
        assert_eq!(
            phong.fresnel_ranges,
            [(0.5 - 0.1) * 2., 0.5, (1.0 - 0.5) * 2.]
        );
        assert_eq!(
            phong.exponent_texture_path.as_deref(),
            Some("materials/models/combine_soldier/phong.vtf")
        );
        // The same zero tint without the map is plain white.
        let plain = parse(&definition(&[("$phong", "1"), ("$phongtint", "[0 0 0]")]))
            .unwrap()
            .unwrap();
        assert_eq!(plain.tint, [1.; 3]);
        // An explicit tint stands.
        let tinted = parse(&definition(&[
            ("$phong", "1"),
            ("$phongtint", "[.2 .3 .4]"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(tinted.tint, [0.2, 0.3, 0.4]);
        // $phongexponentfactor overrides the constant exponent.
        let factored = parse(&definition(&[
            ("$phong", "1"),
            ("$phongexponent", "15"),
            ("$phongexponentfactor", "20"),
            ("$basemapalphaphongmask", "1"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(factored.exponent, -1.);
        assert_eq!(factored.exponent_factor, 20.);
        assert!(factored.base_alpha_mask);
    }
}
