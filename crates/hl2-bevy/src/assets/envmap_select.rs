//! Which cubemap a material reflects: its own `$envmap` (map compiles bake world faces into
//! patch VMTs naming a sample) or, for models and water, the env_cubemap sample nearest the
//! drawn entity. `WindowImposter` (Source SDK `materialsystem/stdshaders/windowimposter_dx90.cpp`)
//! draws nothing but its cubemap, looked up along the view ray: a fake room behind a window.
use super::{Definition, asset_path};
use anyhow::Result;

/// Whether the material is a `WindowImposter`: no base texture, only its cubemap.
pub(super) fn window_imposter(definition: &Definition) -> bool {
    definition.shader.eq_ignore_ascii_case("windowimposter")
}

/// The plain, preferred and fallback paths of a material's own `$envmap` cube (HDR prefers
/// the `.hdr.vtf` variant); `None` for `env_cubemap` and shaders without a baked cube.
pub(super) fn envmap_candidates(
    definition: &Definition,
    hdr: bool,
) -> Result<Option<(String, String, String)>> {
    if !definition.shader.eq_ignore_ascii_case("lightmappedgeneric")
        && !definition.shader.eq_ignore_ascii_case("water")
        && !definition.shader.eq_ignore_ascii_case("refract")
        && !window_imposter(definition)
    {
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

/// The envmap flags `source.wesl` reads from `envmap_saturation.w`: 1 base alpha masks the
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
    (definition.shader.eq_ignore_ascii_case("vertexlitgeneric")
        || definition.shader.eq_ignore_ascii_case("lightmappedgeneric")
        || definition.shader.eq_ignore_ascii_case("water")
        || definition.shader.eq_ignore_ascii_case("refract"))
        && definition
            .properties
            .get("$envmap")
            .is_some_and(|name| name.eq_ignore_ascii_case("env_cubemap"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn material(shader: &str, envmap: &str) -> Definition {
        Definition {
            shader: shader.into(),
            properties: [("$envmap".to_owned(), envmap.to_owned())].into(),
            proxies: Vec::new(),
        }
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
