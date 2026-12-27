//! The `TextureScroll` proxy (Source SDK `game/client/texturescrollmaterialproxy.cpp`): the
//! matrix [[s, 0, oₛ], [0, s, oₜ]] with o = fract(rate · curtime · (cos a, sin a)), replacing
//! the variable it drives. Shaders add the wrapped offset themselves from a per-second
//! velocity, so a scroll costs no per-frame CPU work.
use super::{Definition, MaterialData};
use bevy::math::Vec2;

/// A literal scroll: texture units a second, and the matrix's scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scroll {
    pub velocity: Vec2,
    pub scale: f32,
}

/// The TextureScroll on `var` with the SDK's defaults (rate 1, angle 0, scale 1); None without
/// one, or when an input is a material variable rather than a literal.
pub(super) fn texture_scroll(def: &Definition, var: &str) -> Option<Scroll> {
    let proxy = def.proxies.iter().find(|proxy| {
        proxy.key.eq_ignore_ascii_case("TextureScroll")
            && proxy
                .get("texturescrollvar")
                .and_then(|e| e.text())
                .is_some_and(|s| s.eq_ignore_ascii_case(var))
    })?;
    let value = |key, default| match proxy.get(key).and_then(|e| e.text()) {
        None => Some(default),
        Some(text) => text.trim().parse::<f32>().ok().filter(|v| v.is_finite()),
    };
    let rate = value("texturescrollrate", 1.)?;
    let angle = value("texturescrollangle", 0.)?.to_radians();
    Some(Scroll {
        velocity: rate * Vec2::from_angle(angle),
        scale: value("texturescale", 1.)?,
    })
}

/// A scroll on `$basetexturetransform`: the mesh keeps only its scale, and the shader adds
/// the offset (`MaterialData::base_scroll`).
pub(super) fn apply_base_scroll(def: &Definition, material: &mut MaterialData) {
    if let Some(scroll) = texture_scroll(def, "$basetexturetransform") {
        material.uv_transform = [[scroll.scale, 0., 0.], [0., scroll.scale, 0.]];
        material.base_scroll = scroll.velocity.to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn definition(proxies: &str) -> Definition {
        Definition {
            shader: "UnlitGeneric".into(),
            properties: BTreeMap::from([(
                "$basetexturetransform".into(),
                "center .5 .5 scale 2 2 rotate 0 translate .25 0".into(),
            )]),
            proxies: source_assets::keyvalues::parse(proxies)
                .expect("proxies")
                .into_iter()
                .flat_map(|entry| entry.children().to_vec())
                .collect(),
        }
    }

    #[test]
    fn a_literal_base_scroll_replaces_the_static_transform() {
        let def = definition(
            r#""Proxies" { "TextureScroll" { "texturescrollvar" "$basetexturetransform"
            "texturescrollrate" 2 "texturescrollangle" 90 } }"#,
        );
        let mut material = super::super::metadata(&def).expect("metadata");
        assert_eq!(material.uv_transform, [[1., 0., 0.], [0., 1., 0.]]);
        let velocity = Vec2::from_array(material.base_scroll);
        assert!(velocity.abs_diff_eq(Vec2::new(0., 2.), 1e-5), "{velocity}");
        material.base_scroll = [0.; 2];
        apply_base_scroll(&definition(r#""Proxies" { }"#), &mut material);
        assert_eq!(material.base_scroll, [0.; 2], "no proxy, no scroll");
    }

    #[test]
    fn defaults_scale_and_variables_follow_the_sdk() {
        let def = definition(
            r#""Proxies" { "TextureScroll" { "texturescrollvar" "$BaseTextureTransform"
            "texturescale" 3 } }"#,
        );
        let scroll = texture_scroll(&def, "$basetexturetransform").expect("scroll");
        assert_eq!(
            scroll,
            Scroll {
                velocity: Vec2::X,
                scale: 3.
            }
        );
        let def = definition(
            r#""Proxies" { "TextureScroll" { "texturescrollvar" "$basetexturetransform"
            "texturescrollrate" "$rate" } }"#,
        );
        assert_eq!(texture_scroll(&def, "$basetexturetransform"), None);
        let material = super::super::metadata(&def).expect("metadata");
        assert_eq!(
            material.base_scroll, [0.; 2],
            "a variable rate keeps the static look"
        );
        assert_ne!(material.uv_transform, [[1., 0., 0.], [0., 1., 0.]]);
    }
}
