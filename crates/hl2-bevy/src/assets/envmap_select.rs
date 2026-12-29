//! Which cubemap a material reflects: its own `$envmap` (map compiles bake world faces into
//! patch VMTs naming a sample) or, for models and water, the env_cubemap sample nearest the
//! drawn entity. `WindowImposter` (Source SDK `materialsystem/stdshaders/windowimposter_dx90.cpp`)
//! draws nothing but its cubemap, looked up along the view ray: a fake room behind a window.
use super::{Definition, asset_path};
use anyhow::Result;
use std::collections::BTreeMap;

/// Unpatched world faces need a position to select a nearby sample. Keep
/// explicit probe positions and let brush entities use their own origins.
/// Run after model batching, which replaces surface indices and probe entries.
pub(crate) fn place_probes(world: &mut modkit_core::World) {
    for (i, face) in world.surfaces.iter().enumerate() {
        if !face.vertices.is_empty()
            && (strength_of(&world.reflections, &face.material))
                .or_else(|| modkit_core::look::of(&face.material)?.gloss)
                .is_some_and(|s| s > 0.)
        {
            world.surface_cubemap_probes.entry(i).or_insert_with(|| {
                face.vertices.iter().map(|v| v.position).sum::<glam::Vec3>()
                    / face.vertices.len() as f32
            });
        }
    }
}

/// The strength a map sets for a material. It names them in lower case; models keep the case
/// of their files.
pub(crate) fn strength_of(strengths: &BTreeMap<String, f32>, name: &str) -> Option<f32> {
    if strengths.is_empty() {
        return None;
    }
    strengths.get(&name.to_ascii_lowercase()).copied()
}

/// How a material reflects: what a strength changes of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reflection {
    tint: [f32; 3],
    sampled: bool,
}

impl Reflection {
    pub(crate) fn of(material: &super::MaterialData) -> Self {
        Self {
            tint: material.envmap_tint,
            sampled: material.model_envmap,
        }
    }

    pub(crate) fn apply(self, material: &mut super::MaterialData) {
        material.envmap_tint = self.tint;
        material.model_envmap = self.sampled;
    }
}

/// `$envmaptint` as the material's shader uses it. VertexLitGeneric and UnlitGeneric convert it
/// from gamma to linear (Source SDK `materialsystem/stdshaders/vertexlitgeneric_dx9_helper.cpp`,
/// `mathlib/color_conversion.cpp` GammaToLinear); their `$phong` path (`skin_dx9_helper.cpp`) and
/// the world's shaders take it as authored.
pub(super) fn shader_tint(definition: &Definition, tint: [f32; 3]) -> [f32; 3] {
    let shader = |name| definition.shader.eq_ignore_ascii_case(name);
    let phong = (definition.properties.get("$phong"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .is_some_and(|v| v.trunc() != 0.);
    if shader("UnlitGeneric") || shader("VertexLitGeneric") && !phong {
        tint.map(|c| if c >= 0.95 { 1. } else { c.max(0.).powf(2.2) })
    } else {
        tint
    }
}

/// Scale only the environment contribution. A positive setting also gives
/// ordinary surfaces without an authored cube a nearby map sample.
pub(crate) fn set_strength(material: &mut super::MaterialData, strength: f32) {
    material.envmap_tint = material.envmap_tint.map(|channel| channel * strength);
    if material.envmap.is_none() && material.envmap_path.is_none() {
        material.model_envmap = strength > 0.;
    }
}

/// Whether the material is a `WindowImposter`: no base texture, only its cubemap.
pub(super) fn window_imposter(definition: &Definition) -> bool {
    definition.shader.eq_ignore_ascii_case("windowimposter")
}

/// Brushes and ground (Source SDK `worldvertextransition.cpp` shares `lightmappedgeneric`'s code).
fn lit_by_maps(definition: &Definition) -> bool {
    ["lightmappedgeneric", "worldvertextransition"]
        .iter()
        .any(|shader| definition.shader.eq_ignore_ascii_case(shader))
}

/// Shaders that load the cube their material names, all in the same way (Source SDK
/// `materialsystem/stdshaders/*_dx9_helper.cpp`, LoadCubeMap): the world's, models' and those
/// of unlit surfaces, water, refracting glass and fake rooms.
fn loads_a_cube(definition: &Definition) -> bool {
    lit_by_maps(definition)
        || ["vertexlitgeneric", "unlitgeneric", "water"]
            .iter()
            .any(|shader| definition.shader.eq_ignore_ascii_case(shader))
        || super::refract::is_refract(definition)
        || window_imposter(definition)
}

/// The plain, preferred and fallback paths of a material's own `$envmap` cube (HDR prefers
/// the `.hdr.vtf` variant and takes the plain one without it, as MaterialSystem.dll
/// 0x10065a60 does); `None` for `env_cubemap` and shaders that load none.
pub(super) fn envmap_candidates(
    definition: &Definition,
    hdr: bool,
) -> Result<Option<(String, String, String)>> {
    if !loads_a_cube(definition) {
        return Ok(None);
    }
    let Some(name) = definition.properties.get("$envmap") else {
        return Ok(None);
    };
    if name.eq_ignore_ascii_case("env_cubemap") {
        return Ok(None);
    }
    let plain = asset_path(name, ".vtf")?;
    let hdr_path = format!("{}.hdr.vtf", plain.trim_end_matches(".vtf"));
    let (preferred, fallback) = if hdr {
        (hdr_path, plain.clone())
    } else {
        (plain.clone(), hdr_path)
    };
    Ok(Some((plain, preferred, fallback)))
}

/// The flags `source.wesl` reads from `envmap_saturation.w`: 1 base alpha masks the
/// reflection, 2 an RGB `$envmapmask`, 4 its alpha, 8 a bump map in its place, 16 a
/// `WindowImposter` (only the cubemap along the view ray is drawn), 32 `$nofog`.
pub(crate) fn shader_flags(material: &super::MaterialData) -> f32 {
    let mask = if material.envmap_mask.is_none() && material.envmap_mask_path.is_none() {
        0.
    } else {
        match (material.envmap_mask_alpha, material.envmap_bump) {
            (true, true) => 12.,
            (true, false) => 4.,
            (false, true) => 8.,
            (false, false) => 2.,
        }
    };
    f32::from(u8::from(material.base_alpha_envmap_mask))
        + mask
        + if material.window_imposter { 16. } else { 0. }
        + if material.no_fog { 32. } else { 0. }
}

/// Unpatched brush materials can request the same nearby sample as studio models.
pub(super) fn reflects_sample(definition: &Definition) -> bool {
    // Unlit model glass with no base draws only its reflection over black.
    let unlit_model = definition.shader.eq_ignore_ascii_case("unlitgeneric")
        && !definition.properties.contains_key("$basetexture")
        && super::scalar(&definition.properties, "$model", 0.).is_ok_and(|v| v != 0.);
    (unlit_model
        || definition.shader.eq_ignore_ascii_case("vertexlitgeneric")
        || lit_by_maps(definition)
        || definition.shader.eq_ignore_ascii_case("water")
        || super::refract::is_refract(definition))
        && definition
            .properties
            .get("$envmap")
            .is_some_and(|name| name.eq_ignore_ascii_case("env_cubemap"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strength_preserves_glass_opacity_mask_and_baked_cube() {
        let mut glass = crate::assets::MaterialData {
            opacity: 0.25,
            envmap_path: Some("test/cube".into()),
            envmap_mask_path: Some("test/mask".into()),
            envmap_tint: [0.25, 0.5, 1.],
            ..Default::default()
        };
        set_strength(&mut glass, 0.5);
        assert_eq!(glass.envmap_tint, [0.125, 0.25, 0.5]);
        assert_eq!(glass.opacity, 0.25);
        assert_eq!(glass.envmap_path.as_deref(), Some("test/cube"));
        assert_eq!(glass.envmap_mask_path.as_deref(), Some("test/mask"));
        assert!(!glass.model_envmap);
    }

    #[test]
    fn screen_can_gain_a_probe_and_glass_can_disable_it() {
        let mut screen = crate::assets::MaterialData::default();
        set_strength(&mut screen, 0.25);
        assert!(screen.model_envmap);
        assert_eq!(screen.envmap_tint, [0.25; 3]);
        set_strength(&mut screen, 0.);
        assert!(!screen.model_envmap);
        assert_eq!(screen.envmap_tint, [0.; 3]);
    }

    fn material(shader: &str, envmap: &str) -> Definition {
        Definition {
            shader: shader.into(),
            properties: [("$envmap".to_owned(), envmap.to_owned())].into(),
            proxies: Vec::new(),
        }
    }

    /// Barney's lenses (`models/police/metrocop_sheet`, tint 0.5) shone like skin with the
    /// authored tint, and the station's wooden doors were too glossy.
    #[test]
    fn a_models_reflection_tint_is_linear_unless_phong_or_the_world_draws_it() {
        let tint = |shader: &str, phong: &str| {
            let mut m = material(shader, "env_cubemap");
            m.properties.insert("$phong".into(), phong.into());
            shader_tint(&m, [0.5, 0.96, 0.]).map(|c| (c * 1000.).round() as i32)
        };
        assert_eq!(tint("VertexLitGeneric", "0"), [218, 1000, 0]);
        assert_eq!(tint("unlitgeneric", "0"), [218, 1000, 0]);
        assert_eq!(tint("VertexlitGeneric", "1"), [500, 960, 0]);
        assert_eq!(tint("LightmappedGeneric", "0"), [500, 960, 0]);
    }

    #[test]
    fn brush_materials_only_request_a_sample_without_a_baked_cube() {
        assert!(reflects_sample(&material(
            "LightmappedGeneric",
            "env_cubemap"
        )));
        assert!(!reflects_sample(&material(
            "LightmappedGeneric",
            "maps/test/c1_2_3"
        )));
    }

    #[test]
    fn reflection_only_unlit_models_request_the_map_sample() {
        let mut shard = material("UnlitGeneric", "env_cubemap");
        assert!(!reflects_sample(&shard));
        shard.properties.insert("$model".into(), "1".into());
        assert!(reflects_sample(&shard));
        shard.properties.insert("$basetexture".into(), "a/b".into());
        assert!(!reflects_sample(&shard));
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_glass_shards_request_a_sample_over_black() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        for i in 1..=6 {
            let path = format!("models/gibs/glass_shard{i:02}.mdl");
            let parts = crate::effects::read_effect_model_lod(&vfs, &path, 0, 0).unwrap();
            assert!(!parts.is_empty());
            for surface in parts {
                let def = super::super::definition(&vfs, &surface.material, 0, true).unwrap();
                assert!(reflects_sample(&def), "{}", surface.material);
                assert_eq!(
                    super::super::base_texture::path(&def, "$basetexture").unwrap(),
                    "materials/vgui/black.vtf"
                );
            }
        }
    }

    /// The hand rails, seats and racks of the first train, and the puddle in Kleiner's lab.
    #[test]
    fn models_and_unlit_surfaces_load_the_cube_they_name() {
        let cube = "materials/environment maps/train_01";
        for shader in ["VertexLitGeneric", "UnlitGeneric", "LightmappedGeneric"] {
            let rails = material(shader, "Environment Maps\\train_01");
            let (plain, preferred, fallback) = envmap_candidates(&rails, true).unwrap().unwrap();
            assert_eq!((&plain, &fallback), (&format!("{cube}.vtf"), &plain));
            assert_eq!(preferred, format!("{cube}.hdr.vtf"));
            assert!(!reflects_sample(&rails), "not the one nearby");
            let nearby = material(shader, "env_cubemap");
            assert!(envmap_candidates(&nearby, true).unwrap().is_none());
        }
        let sprite = material("Sprite", "environment maps/train_01");
        assert!(envmap_candidates(&sprite, true).unwrap().is_none());
    }

    #[test]
    fn a_window_imposter_loads_its_baked_cube_and_flags_the_shader() {
        // d1_trainstation_03's pakfile patch of dev/dev_windowportal names a baked sample.
        let imposter = material("WindowImposter", "maps/d1_trainstation_03/c-4560_-4996_328");
        assert!(window_imposter(&imposter));
        let (_, preferred, fallback) = envmap_candidates(&imposter, true).unwrap().unwrap();
        assert!(
            preferred.ends_with("c-4560_-4996_328.hdr.vtf"),
            "{preferred}"
        );
        assert!(fallback.ends_with("c-4560_-4996_328.vtf"), "{fallback}");
        let data = super::super::MaterialData {
            window_imposter: true,
            ..Default::default()
        };
        assert_eq!(shader_flags(&data), 16.);
        // Unpatched `env_cubemap` and other shaders keep their rules.
        assert!(
            envmap_candidates(&material("WindowImposter", "env_cubemap"), true)
                .unwrap()
                .is_none()
        );
        assert!(!window_imposter(&material("LightmappedGeneric", "x")));
        assert!(reflects_sample(&material(
            "VertexLitGeneric",
            "env_cubemap"
        )));
        let no_fog_data = super::super::MaterialData {
            no_fog: true,
            ..Default::default()
        };
        assert_eq!(shader_flags(&no_fog_data), 32.);
    }
}
