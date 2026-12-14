//! Source's `Modulate` and `DecalModulate` shader modes
//! (Source SDK `materialsystem/stdshaders/modulate_dx9.cpp` and `decalmodulate_dx9.cpp`).
use super::{Definition, MaterialData, scalar};
use anyhow::Result;

/// Whether a missing `$basetexture` error is expected for `material` and should be ignored.
pub(super) fn ignore_base_error(material: &MaterialData, definition: &Definition) -> bool {
    material.water.is_some()
        || material.window_imposter
        || (material.modulate.is_shader() && !definition.properties.contains_key("$basetexture"))
}

/// How a modulating shader combines with the framebuffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Modulate {
    #[default]
    None,
    /// `DecalModulate`: alpha-tested (`> 0`) mod2x without alpha lerp (`Dst * Src + Src * Dst`).
    Decal,
    /// `Modulate` (`$mod2x 0`): 1x multiply (`Dst * Src`), alpha lerps toward white (1.0).
    Multiply,
    /// `Modulate` (`$mod2x 1`): mod2x (`2 * Dst * Src`), alpha lerps toward grey (0.5).
    Mod2x,
}

impl Modulate {
    /// Whether this material uses any modulating blend (`DecalModulate` or `Modulate`).
    pub fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Whether this material uses the `DecalModulate` shader.
    pub fn is_decal(self) -> bool {
        matches!(self, Self::Decal)
    }

    /// Whether this material uses the `Modulate` shader (`Multiply` or `Mod2x`).
    pub fn is_shader(self) -> bool {
        matches!(self, Self::Multiply | Self::Mod2x)
    }

    /// Whether this material outputs twice the frame multiplier (`DecalModulate` or `$mod2x 1`).
    pub fn is_mod2x(self) -> bool {
        matches!(self, Self::Decal | Self::Mod2x)
    }
}

/// Whether `shader` names Source's `Modulate` shader or one of its DX fallbacks.
pub(super) fn is_shader_name(shader: &str) -> bool {
    shader.eq_ignore_ascii_case("modulate")
        || shader.eq_ignore_ascii_case("modulate_dx9")
        || shader.eq_ignore_ascii_case("modulate_dx8")
        || shader.eq_ignore_ascii_case("modulate_dx6")
}

/// Parses `Modulate` / `DecalModulate` shader mode and `$writez` from `definition`.
pub(super) fn parse(definition: &Definition) -> Result<(Modulate, bool)> {
    if definition.shader.eq_ignore_ascii_case("decalmodulate") {
        return Ok((Modulate::Decal, false));
    }
    if is_shader_name(&definition.shader) {
        let mod2x = scalar(&definition.properties, "$mod2x", 0.)?.trunc() != 0.;
        let write_z = scalar(&definition.properties, "$writez", 0.)?.trunc() != 0.;
        let mode = if mod2x {
            Modulate::Mod2x
        } else {
            Modulate::Multiply
        };
        return Ok((mode, write_z));
    }
    Ok((Modulate::None, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn definition(shader: &str, pairs: &[(&str, &str)]) -> Definition {
        Definition {
            shader: shader.to_owned(),
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect::<BTreeMap<_, _>>(),
            proxies: Vec::new(),
        }
    }

    #[test]
    fn parses_decalmodulate_and_modulate_variants() {
        assert_eq!(
            parse(&definition("DecalModulate", &[("$mod2x", "0")])).unwrap(),
            (Modulate::Decal, false)
        );
        assert!(Modulate::Decal.is_active());
        assert!(Modulate::Decal.is_decal());
        assert!(!Modulate::Decal.is_shader());
        assert!(Modulate::Decal.is_mod2x());

        assert_eq!(
            parse(&definition("Modulate", &[])).unwrap(),
            (Modulate::Multiply, false)
        );
        assert!(Modulate::Multiply.is_active());
        assert!(!Modulate::Multiply.is_decal());
        assert!(Modulate::Multiply.is_shader());
        assert!(!Modulate::Multiply.is_mod2x());

        assert_eq!(
            parse(&definition(
                "Modulate",
                &[("$mod2x", "1"), ("$writez", "1")]
            ))
            .unwrap(),
            (Modulate::Mod2x, true)
        );
        assert!(Modulate::Mod2x.is_active());
        assert!(!Modulate::Mod2x.is_decal());
        assert!(Modulate::Mod2x.is_shader());
        assert!(Modulate::Mod2x.is_mod2x());

        assert_eq!(
            parse(&definition("Modulate_DX9", &[("$writez", "1")])).unwrap(),
            (Modulate::Multiply, true)
        );
        assert_eq!(
            parse(&definition("Modulate_DX8", &[("$mod2x", "1")])).unwrap(),
            (Modulate::Mod2x, false)
        );
        assert_eq!(
            parse(&definition("LightmappedGeneric", &[("$mod2x", "1")])).unwrap(),
            (Modulate::None, false)
        );
        assert!(!Modulate::None.is_active());
    }
}
