//! The picture a material is drawn with.
use super::{Definition, asset_path};
use anyhow::{Context, Result};

/// The VTF under `key` (`refract::base_key`), else a refraction's tint. A model or unlit shader draws
/// without one: black under a reflection, so that only the reflection is seen
/// (models/gibs/glass/glass), and white otherwise (Source SDK `vertexlitgeneric_dx9_helper.cpp`).
pub(super) fn path(definition: &Definition, key: &str) -> Result<String> {
    let texture = |key: &str| definition.properties.get(key).map(String::as_str);
    let base = texture(key)
        .or_else(|| texture("$refracttinttexture"))
        .or_else(|| {
            let plain = ["vertexlitgeneric", "unlitgeneric"]
                .iter()
                .any(|shader| definition.shader.eq_ignore_ascii_case(shader));
            let reflects = definition.properties.contains_key("$envmap");
            plain.then_some(if reflects { "vgui/black" } else { "vgui/white" })
        });
    asset_path(base.context("VMT has no supported base texture")?, ".vtf")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(shader: &str, pairs: &[(&str, &str)]) -> Option<String> {
        let definition = Definition {
            shader: shader.into(),
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            proxies: Vec::new(),
        };
        path(&definition, "$basetexture").ok()
    }

    #[test]
    fn a_model_without_a_picture_is_black_under_a_reflection_and_white_without() {
        let glass = [("$envmap", "env_cubemap"), ("$model", "1")];
        let black = Some("materials/vgui/black.vtf".to_owned());
        assert_eq!(of("UnlitGeneric", &glass), black);
        let white = Some("materials/vgui/white.vtf".to_owned());
        assert_eq!(of("VertexLitGeneric", &[]), white);
        let own = Some("materials/a/b.vtf".to_owned());
        assert_eq!(of("UnlitGeneric", &[("$basetexture", "a/b")]), own);
        assert_eq!(of("Water", &[]), None);
    }
}
