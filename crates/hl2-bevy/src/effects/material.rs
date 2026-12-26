//! Material blending and opaque/masked effect prepass contract.
use super::{EffectKey, EffectMaterial};
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::{AlphaMode, Material},
    render::render_resource::{
        BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction,
        RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
impl Material for EffectMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/effects.wesl".into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        "shaders/effects_depth.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        match self.kind {
            0 => AlphaMode::Opaque,
            1 => AlphaMode::Mask(0.5),
            _ => AlphaMode::Blend,
        }
    }
    /// The gamma-space sprites (`sprite_modes::shading`) need the frame below them. Bevy copies it
    /// only in views that have one in sight.
    fn reads_view_transmission_texture(&self) -> bool {
        self.parameters.w < 0.
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let Some((fragment, fade)) =
            (descriptor.fragment.as_mut()).zip(fog_fade(key.bind_group_data))
        {
            fragment.shader_defs.push(fade.into());
        }
        if key.bind_group_data.ignore_z
            && let Some(depth) = descriptor.depth_stencil.as_mut()
        {
            depth.depth_compare = Some(CompareFunction::Always);
            depth.depth_write_enabled = Some(false);
        }
        if let Some(blend) = effect_blend(key.bind_group_data.kind) {
            for target in descriptor
                .fragment
                .as_mut()
                .into_iter()
                .flat_map(|f| &mut f.targets)
                .flatten()
            {
                target.blend = Some(blend);
            }
        }
        Ok(())
    }
}
/// What distance fog makes of a sprite (`sprite_dx9.cpp`): one that adds goes to black, others to
/// the fog's colour.
fn fog_fade(key: EffectKey) -> Option<&'static str> {
    let adds = matches!(
        key.kind,
        3 | hl2_simulation::projectile_visuals::KIND_ALPHA_ADD
    );
    let fade = if adds { "FOG_TO_BLACK" } else { "FOG_TO_COLOR" };
    key.fogged.then_some(fade)
}
fn effect_blend(kind: usize) -> Option<BlendState> {
    match kind {
        3 => Some(BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::OVER,
        }),
        hl2_simulation::projectile_visuals::KIND_ALPHA_ADD => Some(BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::OVER,
        }),
        // DecalModulate: BlendFunc(DST_COLOR, SRC_COLOR) (SDK DecalModulate_dx9.cpp), 2 x src x
        // dst. The 8-bit scene target clamps the fragment output to 1 before blending, so the
        // shader returns half the multiplier and both terms keep brightening up to 2 (linear).
        4 => Some(BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::Dst,
                dst_factor: BlendFactor::Src,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_takes_sprites_by_their_blending_and_leaves_particles() {
        let sprite = |kind, fogged| EffectKey {
            kind,
            ignore_z: false,
            fogged,
        };
        assert_eq!(fog_fade(sprite(2, true)), Some("FOG_TO_COLOR"));
        assert_eq!(fog_fade(sprite(3, true)), Some("FOG_TO_BLACK"));
        assert_eq!(fog_fade(sprite(3, false)), None);
    }

    #[test]
    fn decal_modulate_blends_both_terms_and_keeps_the_frame_alpha() {
        let blend = effect_blend(4).unwrap();
        assert_eq!(blend.color.src_factor, BlendFactor::Dst);
        assert_eq!(blend.color.dst_factor, BlendFactor::Src);
        assert_eq!(blend.alpha.src_factor, BlendFactor::Zero);
        assert_eq!(blend.alpha.dst_factor, BlendFactor::One);
    }
}
