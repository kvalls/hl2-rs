//! A `Refract` material's uniforms (`assets::refract`): `parameters.z` marks it, which also puts
//! its draws in Bevy's transmissive phase (they read the frame copied behind them), and
//! `self_illum.xy` carry `$refractamount` and the blur switch (Refract has no self-illumination).
use super::super::{MaterialData, SourceMaterial};
use bevy::math::Vec4;

/// `parameters.z` of a Refract material (0 normal, 1 additive and 2 DecalModulate output).
pub(crate) const REFRACT_OUTPUT: f32 = 3.;

/// Marks `material` as Refract when `definition` is one.
pub(super) fn apply(material: &mut SourceMaterial, definition: &MaterialData) {
    if let Some(refract) = definition.refract {
        material.parameters.z = REFRACT_OUTPUT;
        material.self_illum = Vec4::new(refract.amount, f32::from(u8::from(refract.blur)), 0., 0.);
    }
}

/// Whether `material` refracts the frame behind it.
pub(super) fn refracts(material: &SourceMaterial) -> bool {
    material.parameters.z > REFRACT_OUTPUT - 0.5
}
