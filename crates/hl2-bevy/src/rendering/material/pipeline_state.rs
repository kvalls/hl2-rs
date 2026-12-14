//! Pipeline state rules shared by Source material pipelines: which pipelines write depth,
//! the DecalModulate blend and back-face culling.
use bevy::pbr::MeshPipelineKey;
use bevy::render::render_resource::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, Face,
};

/// Source renders only opaque and alpha-tested surfaces into the flashlight's depth view
/// (translucent renderables are drawn after it), so a light shaft or a fading ragdoll casts
/// no flashlight shadow. Translucent materials reach a pipeline without a blend state only
/// as shadow casters: the camera prepasses take opaque and alpha-masked meshes alone.
pub(super) fn casts_depth(translucent: bool, mesh_key: MeshPipelineKey) -> bool {
    !translucent
        || mesh_key.intersection(MeshPipelineKey::BLEND_RESERVED_BITS)
            != MeshPipelineKey::BLEND_OPAQUE
}

/// 1x Modulate (SDK modulate_dx9.cpp, $mod2x 0): BlendFunc(DST_COLOR, ZERO), so the frame
/// becomes src x dst (preserving dest alpha).
pub(super) fn multiply_blend(current: Option<BlendState>) -> BlendState {
    BlendState {
        color: BlendComponent {
            src_factor: BlendFactor::Dst,
            dst_factor: BlendFactor::Zero,
            operation: BlendOperation::Add,
        },
        alpha: current.map_or(BlendComponent::OVER, |blend| blend.alpha),
    }
}

/// DecalModulate (SDK DecalModulate_dx9.cpp): BlendFunc(DST_COLOR, SRC_COLOR), so the frame
/// becomes src x dst + dst x src = 2 x src x dst. The scene renders into an 8-bit target, which
/// clamps the fragment output to 0..1 before blending: Bevy's Multiply (Dst x Src) could only
/// darken, and the train's glass cracks (grey with brighter lines) changed no pixel. With both
/// terms the shader returns half the multiplier and keeps brightening up to 2 (linear).
pub(super) fn mod2x_blend(current: Option<BlendState>) -> BlendState {
    BlendState {
        color: BlendComponent {
            src_factor: BlendFactor::Dst,
            dst_factor: BlendFactor::Src,
            operation: BlendOperation::Add,
        },
        alpha: current.map_or(BlendComponent::OVER, |blend| blend.alpha),
    }
}

/// Bevy's prepass culls nothing unless the material says so. A motion prepass must match the
/// colour pass: back-face depth it alone writes hides the colour behind it and exposes the sky
/// through one-sided cutouts. Shadow casters share that pipeline, depth-only, and keep both faces.
pub(super) fn faces_culled(
    current: Option<Face>,
    two_sided: bool,
    mesh_key: MeshPipelineKey,
) -> Option<Face> {
    if two_sided {
        None
    } else if mesh_key.contains(MeshPipelineKey::MOTION_VECTOR_PREPASS) {
        Some(Face::Back)
    } else {
        current
    }
}
