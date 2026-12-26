//! Source's `Refract` shader (Source SDK `materialsystem/stdshaders/refract.cpp`,
//! `refract_dx9_helper.cpp`, `refract_ps2x.fxc`): the frame behind the surface, read at an
//! offset from the `$normalmap` (scaled by its alpha and `$refractamount`), optionally blurred
//! (`$bluramount`), tinted by `$refracttint` (times twice the `$refracttinttexture` when one is
//! named: Combine shields, stasis fields); plus an `$envmap` reflection masked by the normal
//! map's alpha and bent by its normals. The normal map is the material's base texture, the
//! tint texture its second slot, and both scroll with a `TextureScroll` on `$bumptransform`.
use super::{Definition, EnvmapMask, MaterialData, scalar, vector3};
use source_assets::vtf::GpuImage;
use std::sync::Arc;

pub(super) fn apply_base(material: &mut MaterialData, path: String, image: Arc<GpuImage>) {
    model_coverage(material, &path, &image);
    material.base_path = Some(path);
    material.base = Some(image);
}

/// Some model frames use translucent blending for a coverage mask. Draw the solid
/// part in the depth-writing phase so it occludes decals and enters the refraction copy.
fn model_coverage(material: &mut MaterialData, path: &str, image: &GpuImage) {
    if material.translucent
        && !material.additive
        && material.alpha_cutoff.is_none()
        && material.opacity == 1.
        && material.refract.is_none()
        && !material.clouds
        && image.translucent
        && path.starts_with("materials/models/")
    {
        let rgba = image.to_rgba8();
        let mut has_holes = false;
        let mut has_solid = false;
        // Lower mips can have a handful of filtered texels along a cutout edge.
        let mut intermediate = 0;
        let allowance = rgba.len() / (4 * 256);
        for pixel in rgba.as_chunks::<4>().0 {
            match pixel[3] {
                0..=15 => has_holes = true,
                240..=255 => has_solid = true,
                _ => {
                    intermediate += 1;
                    if intermediate > allowance {
                        return;
                    }
                }
            }
        }
        if has_holes && has_solid {
            material.alpha_cutoff = Some(0.5);
            material.translucent = false;
        }
    }
}

/// What `Aftershock` (Source SDK `aftershock_helper.cpp`, `aftershock_ps2x.fxc`), the shell of a
/// shock wave, has beside Refract's values: it fades at its silhouette and at the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aftershock {
    /// `$silhouettecolor`, then `$silhouettethickness`.
    pub silhouette: [f32; 4],
    /// `$groundmin` and `$groundmax`, heights of the shell's normal, then `$bluramount`.
    pub fade: [f32; 3],
}

fn parse_aftershock(def: &Definition, material: &mut MaterialData) -> Option<Refract> {
    let p = &def.properties;
    if !p.contains_key("$normalmap") {
        return None;
    }
    let number = |key, default| scalar(p, key, default).unwrap_or(default);
    let color = |key| p.get(key).and_then(|v| vector3(v).ok());
    material.tint = color("$colortint").unwrap_or([1.; 3]);
    material.translucent = true;
    material.no_fog = true;
    let [r, g, b] = color("$silhouettecolor").unwrap_or([0.3, 0.3, 0.5]);
    Some(Refract {
        masked: false,
        amount: number("$refractamount", 0.1),
        blur: false,
        tinted: false,
        write_depth: false,
        scroll: [0.; 2],
        color_modulate: false,
        core: None,
        aftershock: Some(Aftershock {
            silhouette: [r, g, b, number("$silhouettethickness", 0.2)],
            fade: [
                number("$groundmin", -0.3),
                number("$groundmax", -0.1),
                number("$bluramount", 0.01),
            ],
        }),
    })
}

/// The per-material values the shader reads (`self_illum` of a Refract `SourceMaterial`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refract {
    pub masked: bool,
    /// `$refractamount` (retail default 2).
    pub amount: f32,
    /// `$bluramount` above 0: the 4-tap 3x3 box at 1/512 of the frame (retail clamps to 1).
    pub blur: bool,
    /// A `$refracttinttexture` is bound in the second slot.
    pub tinted: bool,
    /// `$nowritez` disables depth writes for this material.
    pub write_depth: bool,
    /// `$bumptransform` scroll, texture units a second.
    pub scroll: [f32; 2],
    /// `$vertexcolormodulate`: the vertex color tints the refraction and its alpha
    /// scales both warp and blended opacity.
    pub color_modulate: bool,
    pub aftershock: Option<Aftershock>,
    /// `Core`: `$flowmaptexcoordoffset`, the row of the core's colors.
    pub core: Option<f32>,
}

/// Whether a material is `Core` (Source SDK `core_dx9.cpp`, `core_ps2x.fxc`), the ball of the
/// Citadel's core: a Refract with a cubemap whose bumps flow over it, deeper to its middle, where
/// it takes a color of its own.
fn is_core(def: &Definition) -> bool {
    def.shader.eq_ignore_ascii_case("core")
        && ["$normalmap", "$flowmap", CORE_COLOR]
            .iter()
            .all(|key| def.properties.contains_key(*key))
}

/// `Core`'s third texture.
pub(super) const CORE_COLOR: &str = "$corecolortexture";

/// The `aux` texture of a Core.
pub(super) fn core_color_key(def: &Definition) -> Option<&'static str> {
    is_core(def).then_some(CORE_COLOR)
}

/// Whether a shader reflects like Refract: it is, or it is a Core.
pub(super) fn is_refract(def: &Definition) -> bool {
    def.shader.eq_ignore_ascii_case("refract") || is_core(def)
}

/// The Refract parameters of a material, setting its tint, translucency and envmap fresnel the
/// way the shader expects. `None` without a `$normalmap` (drawn by its tint texture, flat).
pub(super) fn parse(def: &Definition, material: &mut MaterialData) -> Option<Refract> {
    let p = &def.properties;
    if def.shader.eq_ignore_ascii_case("aftershock") {
        return parse_aftershock(def, material);
    }
    if !is_refract(def) || !p.contains_key("$normalmap") {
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
    let core = is_core(def);
    let number = |key, default| scalar(p, key, default).unwrap_or(default);
    Some(Refract {
        masked: scalar(p, "$masked", 0.).unwrap_or(0.) != 0.,
        amount: scalar(p, "$refractamount", 2.).unwrap_or(2.),
        blur: scalar(p, "$bluramount", 0.).unwrap_or(0.) > 0.,
        tinted: p.contains_key("$refracttinttexture"),
        write_depth: scalar(p, "$nowritez", 0.).unwrap_or(0.) == 0.,
        scroll: if core {
            flow_rate(def)
        } else {
            super::water::bump_scroll(def).to_array()
        },
        color_modulate: scalar(p, "$vertexcolormodulate", 0.).unwrap_or(0.) != 0.,
        aftershock: None,
        core: core.then(|| number("$flowmaptexcoordoffset", 0.)),
    })
}

/// `$flowmapscrollrate`, texture units a second.
fn flow_rate(def: &Definition) -> [f32; 2] {
    let value = def.properties.get("$flowmapscrollrate");
    let mut parts = (value.map_or("", |v| v.trim_matches(['[', ']', ' ']))).split_whitespace();
    std::array::from_fn(|_| parts.next().and_then(|v| v.parse().ok()).unwrap_or(0.))
}

/// The VMT key of a material's second texture: an Eyes `$iris`, or a Refract material's
/// `$refracttinttexture`, or VolumeClouds' middle texture.
pub(super) fn second_key(def: &Definition, material: &MaterialData) -> Option<&'static str> {
    if def.shader.eq_ignore_ascii_case("eyes") || material.eye_fallback {
        Some("$iris")
    } else if material.refract.is_some_and(|r| r.tinted) {
        Some("$refracttinttexture")
    } else if material.refract.is_some_and(|r| r.core.is_some()) {
        Some("$flowmap")
    } else if material.clouds {
        Some(super::clouds::MIDDLE)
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
    is_refract(def)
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
    fn model_coverage_keeps_holes_but_preserves_real_translucency() {
        use source_assets::vtf::{GpuFormat, GpuImage};
        let image = |middle| GpuImage {
            width: 3,
            height: 1,
            data: vec![0, 0, 0, 0, 0, 0, 0, middle, 0, 0, 0, 255],
            pixel_format: GpuFormat::Rgba8,
            vtf_format: 0,
            translucent: true,
        };
        for (alpha, expected) in [(245, Some(0.5)), (128, None)] {
            let mut material = MaterialData {
                translucent: true,
                ..Default::default()
            };
            model_coverage(&mut material, "materials/models/frame.vtf", &image(alpha));
            assert_eq!(material.alpha_cutoff, expected);
        }
    }

    /// models/props_combine/core_sheet of Episode One.
    #[test]
    fn the_citadels_core_flows_and_takes_its_color_from_a_row() {
        let mut core = definition(&[
            ("$normalmap", "Models/props_combine/core_normal"),
            ("$corecolortexture", "models/props_combine/corewarpcolor"),
            ("$flowmap", "models/props_combine/core_flow"),
            ("$refractamount", "0.15"),
            ("$flowmapscrollrate", "[.0475 .133]"),
            ("$envmap", "env_cubemap"),
            ("$flowmaptexcoordoffset", "1.0"),
        ]);
        core.shader = "Core".into();
        let mut material = MaterialData::default();
        assert_eq!(base_for(&core, &mut material), "$normalmap");
        let refract = material.refract.unwrap();
        assert_eq!((refract.amount, refract.core), (0.15, Some(1.)));
        assert_eq!(refract.scroll, [0.0475, 0.133]);
        assert_eq!(second_key(&core, &material), Some("$flowmap"));
        assert_eq!(super::super::blend::aux_key(&core), Some(CORE_COLOR));
        assert!(envmap_mask(&core).is_some());
        assert!(super::super::envmap_select::reflects_sample(&core));
        core.properties.remove("$flowmap");
        assert!(parse(&core, &mut material).is_none(), "nothing to flow");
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
        assert!(refract.write_depth);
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
            ("$nowritez", "1"),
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
        assert!(!refract.write_depth);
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
        assert!(!refract.color_modulate);
        let tinted = definition(&[("$normalmap", "n"), ("$vertexcolormodulate", "1")]);
        assert!(
            parse(&tinted, &mut MaterialData::default())
                .unwrap()
                .color_modulate
        );
    }
}

#[test]
#[ignore = "requires installed Episode One"]
fn owned_masked_refract() {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount_game(&root, "episodic").unwrap();
    let def = super::definition(&vfs, "models/effects/intro_tearshape", 0, true).unwrap();
    let effect = parse(&def, &mut MaterialData::default()).unwrap();
    assert!(effect.masked);
    assert_eq!(effect.amount, 0.1);
}
