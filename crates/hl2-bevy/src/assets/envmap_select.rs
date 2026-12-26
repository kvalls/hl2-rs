//! Which cubemap a material reflects: its own `$envmap` (map compiles bake world faces into patch
//! VMTs naming a sample) or the sample near what it is on. `WindowImposter` (Source SDK
//! `materialsystem/stdshaders/windowimposter_dx90.cpp`) draws nothing but its cubemap, looked up
//! along the view ray: a fake room behind a window. From @OrbitalMan's PR #5.
use super::{Definition, asset_path};
use anyhow::Result;

/// Whether the material is a `WindowImposter`: no base texture, only its cubemap.
pub(super) fn window_imposter(definition: &Definition) -> bool {
    definition.shader.eq_ignore_ascii_case("windowimposter")
}

/// The plain and the HDR path of a material's own `$envmap` cube; `None` for `env_cubemap` and
/// shaders without a baked cube.
pub(super) fn named_cube(definition: &Definition) -> Result<Option<(String, String)>> {
    let shader = definition.shader.eq_ignore_ascii_case("lightmappedgeneric")
        || super::ground_blend::is_ground(definition);
    let name = definition.properties.get("$envmap");
    let Some(name) = name.filter(|_| shader || window_imposter(definition)) else {
        return Ok(None);
    };
    if name.eq_ignore_ascii_case("env_cubemap") {
        return Ok(None);
    }
    let plain = asset_path(name, ".vtf")?;
    let hdr = format!("{}.hdr.vtf", plain.trim_end_matches(".vtf"));
    Ok(Some((plain, hdr)))
}

/// The flags `source.wesl` reads from `envmap_saturation.w`: 1 base alpha masks the
/// reflection, 2 an RGB `$envmapmask`, 4 its alpha, 8 a bump map in its place, 16 a
/// `WindowImposter` (only the cubemap along the view ray is drawn), 32 `$nofog`, 64 a ground whose
/// second texture comes in by the vertex alpha.
pub(crate) fn shader_flags(material: &super::MaterialData) -> f32 {
    let mask = match (material.envmap_mask_alpha, material.envmap_bump) {
        _ if material.envmap_mask.is_none() => 0.,
        (true, true) => 12.,
        (true, false) => 4.,
        (false, true) => 8.,
        (false, false) => 2.,
    };
    let imposter = if material.window_imposter { 16. } else { 0. };
    let no_fog = if material.no_fog { 32. } else { 0. };
    let blended = if material.blended { 64. } else { 0. };
    f32::from(u8::from(material.base_alpha_envmap_mask)) + mask + imposter + no_fog + blended
}

/// Whether a material reflects the cubemap sample near its model.
pub(super) fn reflects_sample(definition: &Definition) -> bool {
    definition.shader.eq_ignore_ascii_case("vertexlitgeneric")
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
    fn a_window_imposter_loads_its_baked_cube_and_flags_the_shader() {
        // d1_trainstation_03's pakfile patch of dev/dev_windowportal names a baked sample.
        let imposter = material("WindowImposter", "maps/d1_trainstation_03/c-4560_-4996_328");
        assert!(window_imposter(&imposter));
        let (plain, hdr) = named_cube(&imposter).unwrap().unwrap();
        assert!(plain.ends_with("c-4560_-4996_328.vtf"), "{plain}");
        assert!(hdr.ends_with("c-4560_-4996_328.hdr.vtf"), "{hdr}");
        let data = super::super::MaterialData {
            window_imposter: true,
            ..Default::default()
        };
        assert_eq!(shader_flags(&data), 16.);
        let unpatched = material("WindowImposter", "env_cubemap");
        assert!(named_cube(&unpatched).unwrap().is_none());
        assert!(!window_imposter(&material("LightmappedGeneric", "x")));
        let model = material("VertexLitGeneric", "env_cubemap");
        assert!(reflects_sample(&model));
    }
}
