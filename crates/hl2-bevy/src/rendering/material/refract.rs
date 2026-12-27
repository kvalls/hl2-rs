//! A `Refract` material's uniforms (`assets::refract`): `parameters.z` marks it, which also puts
//! its draws in Bevy's transmissive phase (they read the frame copied behind them). Refract has
//! no self-illumination, so `self_illum` carries its values: x `$refractamount`, y flags (1 blur,
//! 2 a `$refracttinttexture` in the second slot, 4 depth, 8 vertex color, 16 `$masked`,
//! 32 Aftershock, 64 Core), zw the `$bumptransform` scroll a second.
use super::super::{MaterialData, SourceMaterial};
use bevy::math::{Vec3, Vec4};

/// `parameters.z` of a Refract material (0 normal, 1 additive and 2 DecalModulate output).
pub(crate) const REFRACT_OUTPUT: f32 = 3.;
const WRITE_DEPTH: u8 = 4;
const COLOR_MODULATE: u8 = 8;
const MASKED: u8 = 16;
const AFTERSHOCK: u8 = 32;
const CORE: u8 = 64;

/// Marks `material` as Refract when `definition` is one.
pub(super) fn apply(material: &mut SourceMaterial, definition: &MaterialData) {
    if let Some(refract) = definition.refract {
        let flags = u8::from(refract.blur)
            + 2 * u8::from(refract.tinted)
            + WRITE_DEPTH * u8::from(refract.write_depth)
            + COLOR_MODULATE * u8::from(refract.color_modulate)
            + MASKED * u8::from(refract.masked)
            + AFTERSHOCK * u8::from(refract.aftershock.is_some())
            + CORE * u8::from(refract.core.is_some());
        material.parameters.z = REFRACT_OUTPUT;
        // The second slot holds the tint texture, not an iris: no eye lighting.
        material.parameters.w = 0.;
        material.self_illum = Vec4::new(
            refract.amount,
            f32::from(flags),
            refract.scroll[0],
            refract.scroll[1],
        );
        // Refract has no $phong either.
        if let Some(shock) = refract.aftershock {
            material.phong_tint = Vec4::from_array(shock.silhouette);
            material.phong_fresnel = Vec3::from_array(shock.fade).extend(0.);
        }
        if let Some(row) = refract.core {
            material.phong_tint.x = row;
        }
    }
}

/// Whether `material` refracts the frame behind it.
pub(super) fn refracts(material: &SourceMaterial) -> bool {
    (material.parameters.z - REFRACT_OUTPUT).abs() < 0.5
}

pub(super) fn writes_depth(material: &SourceMaterial) -> bool {
    refracts(material) && material.self_illum.y as u8 & WRITE_DEPTH != 0
}

pub(super) fn masked(material: &SourceMaterial) -> bool {
    refracts(material) && material.self_illum.y as u8 & MASKED != 0
}

/// Masked Refract uses the sampled frame alpha as the destination weight.
pub(super) fn mask_blend() -> bevy::render::render_resource::BlendState {
    use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
    BlendState {
        color: BlendComponent {
            src_factor: BlendFactor::OneMinusSrcAlpha,
            dst_factor: BlendFactor::SrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    }
}

#[test]
fn masked_refract_preserves_target_alpha() {
    use bevy::render::render_resource::BlendFactor;
    let b = mask_blend();
    assert_eq!(b.color.src_factor, BlendFactor::OneMinusSrcAlpha);
    assert_eq!(b.color.dst_factor, BlendFactor::SrcAlpha);
    assert_eq!(b.alpha.src_factor, BlendFactor::Zero);
    assert_eq!(b.alpha.dst_factor, BlendFactor::One);
}
