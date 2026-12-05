//! Source's `Refract` shader (Source SDK `materialsystem/stdshaders/refract.cpp`,
//! `refract_dx9_helper.cpp`, `refract_ps2x.fxc`): the frame behind the surface, read at an
//! offset from the `$normalmap` (scaled by its alpha and `$refractamount`), optionally blurred
//! (`$bluramount`), tinted by `$refracttint` (times twice the `$refracttinttexture` when one is
//! named: Combine shields, stasis fields); plus an `$envmap` reflection masked by the normal
//! map's alpha and bent by its normals. The normal map is the material's base texture, the
//! tint texture its second slot, and both scroll with a `TextureScroll` on `$bumptransform`.
use super::{Definition, EnvmapMask, MaterialData, scalar, vector3};

/// The per-material values the shader reads (`self_illum` of a Refract `SourceMaterial`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refract {
    /// `$refractamount` (retail default 2).
    pub amount: f32,
    /// `$bluramount` above 0: the 4-tap 3x3 box at 1/512 of the frame (retail clamps to 1).
    pub blur: bool,
    /// A `$refracttinttexture` is bound in the second slot.
    pub tinted: bool,
    /// `$bumptransform` scroll, texture units a second.
    pub scroll: [f32; 2],
}

/// The Refract parameters of a material, setting its tint, translucency and envmap fresnel the
/// way the shader expects. `None` without a `$normalmap` (drawn by its tint texture, flat).
pub(super) fn parse(def: &Definition, material: &mut MaterialData) -> Option<Refract> {
    let p = &def.properties;
    if !def.shader.eq_ignore_ascii_case("refract") || !p.contains_key("$normalmap") {
        return None;
    }
    // $refracttint is gamma space (the helper converts it to linear for the shader).
    let tint = p
        .get("$refracttint")
        .and_then(|v| vector3(v).ok())
        .unwrap_or([1.; 3]);
    material.tint = tint.map(|c| c.max(0.).powf(2.2));
    // Retail blends by the normal map's alpha only without an $envmap; with one the draw covers
    // what is behind it. The shader returns alpha 1 then, so blending is harmless either way.
    material.translucent = true;
    material.fresnel_reflection = 1.;
    Some(Refract {
        amount: scalar(p, "$refractamount", 2.).unwrap_or(2.),
        blur: scalar(p, "$bluramount", 0.).unwrap_or(0.) > 0.,
        tinted: p.contains_key("$refracttinttexture"),
        scroll: super::water::bump_scroll(def).to_array(),
    })
}

/// The VMT key of a material's second texture: an Eyes `$iris`, or a Refract material's
/// `$refracttinttexture`.
pub(super) fn second_key(def: &Definition, material: &MaterialData) -> Option<&'static str> {
    if def.shader.eq_ignore_ascii_case("eyes") || material.eye_fallback {
        Some("$iris")
    } else if material.refract.is_some_and(|r| r.tinted) {
        Some("$refracttinttexture")
    } else {
        None
    }
}

/// Sets `material.refract` and returns the VMT key of its base texture.
pub(super) fn base_for(def: &Definition, material: &mut MaterialData) -> &'static str {
    material.refract = parse(def, material);
    base_key(material.refract.is_some() || material.water.is_some())
}

/// The VMT key of the base texture: the normal map for Water and Refract, else `$basetexture`.
pub(super) fn base_key(normal_map: bool) -> &'static str {
    if normal_map {
        "$normalmap"
    } else {
        "$basetexture"
    }
}

/// A Refract material's envmap mask: the normal map, its alpha masking the reflection and its
/// normals bending it (`refract_ps2x.fxc` CUBEMAP: `texCUBE(reflect) * normal.a`).
pub(super) fn envmap_mask(def: &Definition) -> Option<(&str, EnvmapMask)> {
    let p = &def.properties;
    def.shader
        .eq_ignore_ascii_case("refract")
        .then(|| p.get("$normalmap"))
        .flatten()
        .map(|normal| {
            (
                normal.as_str(),
                EnvmapMask {
                    alpha: true,
                    bump: true,
                },
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(pairs: &[(&str, &str)]) -> Definition {
        Definition {
            shader: "Refract".into(),
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn frosted_door_glass_refracts_and_tinted_shields_keep_their_texture() {
        // models/props_c17/frostedglass_01a (hl2 VPK), the d1_trainstation_03 door glass.
        let frosted = definition(&[
            ("$normalmap", "Models/props_c17/frostedglass_01a_normal"),
            ("$refractamount", ".065"),
            ("$bluramount", "1"),
            ("$refracttint", "{214 225 193}"),
            ("$envmap", "env_cubemap"),
        ]);
        let mut material = MaterialData::default();
        let refract = parse(&frosted, &mut material).unwrap();
        assert_eq!(refract.amount, 0.065);
        assert!(refract.blur);
        assert!(material.translucent);
        assert!((material.tint[0] - (214f32 / 255.).powf(2.2)).abs() < 1e-5);
        assert_eq!(
            envmap_mask(&frosted),
            Some((
                "Models/props_c17/frostedglass_01a_normal",
                EnvmapMask {
                    alpha: true,
                    bump: true
                }
            ))
        );
        // A Combine shield (models/props_combine/com_shield001a): its tint texture is the
        // second texture, and a TextureScroll on $bumptransform scrolls both.
        let mut shield = definition(&[
            ("$normalmap", "models/effects/com_shield001a_normal"),
            ("$refracttinttexture", "models/effects/com_shield001a"),
            ("$refractamount", ".05"),
        ]);
        let proxies = source_assets::keyvalues::parse(
            r#""Proxies" { "TextureScroll" { "texturescrollvar" "$bumptransform"
                "texturescrollrate" ".2" "texturescrollangle" "90" } }"#,
        )
        .unwrap();
        shield.proxies = proxies[0].children().to_vec();
        let mut material = MaterialData::default();
        let refract = parse(&shield, &mut material).unwrap();
        assert!(refract.tinted && !refract.blur);
        assert!(refract.scroll[0].abs() < 1e-6 && (refract.scroll[1] - 0.2).abs() < 1e-6);
        material.refract = Some(refract);
        assert_eq!(second_key(&shield, &material), Some("$refracttinttexture"));
        assert!(envmap_mask(&shield).is_some());
        // Refract without a normal map keeps drawing its tint texture flat.
        let flat = definition(&[("$refracttinttexture", "t")]);
        assert!(parse(&flat, &mut MaterialData::default()).is_none());
        // Retail defaults: amount 2, no blur.
        let plain = definition(&[("$normalmap", "n")]);
        let refract = parse(&plain, &mut MaterialData::default()).unwrap();
        assert_eq!((refract.amount, refract.blur), (2., false));
    }
}
