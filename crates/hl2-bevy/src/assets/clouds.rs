//! Source's `VolumeClouds` shader (Source SDK `materialsystem/stdshaders/volume_clouds_helper.cpp`,
//! `volume_clouds_ps2x.fxc`): the swirl of the portal over the Citadel. An inner, a middle and an
//! outer texture turn about their middle at different speeds and are stacked in ten layers that
//! part with the view angle. The inner texture is the material's base, the middle one its second
//! slot, which clamps as the shader does, and the outer one its extra texture.
use super::Definition;

pub(super) const MIDDLE: &str = "$basetexture2";
pub(super) const OUTER: &str = "$basetexture3";

pub(super) fn is(definition: &Definition) -> bool {
    definition.shader.eq_ignore_ascii_case("volumeclouds")
}
