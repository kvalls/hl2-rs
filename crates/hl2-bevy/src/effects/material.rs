//! Material blending and opaque/masked effect prepass contract.
use super::{EffectKey, EffectMaterial};
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey, PreparedMaterial, RenderMaterialInstances},
    prelude::{AlphaMode, Material},
    render::{
        erased_render_asset::ErasedRenderAssets,
        render_resource::{
            BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction,
            RenderPipelineDescriptor, SpecializedMeshPipelineError,
        },
        sync_world::MainEntity,
    },
    shader::ShaderRef,
};
use std::any::TypeId;

/// Whether a mesh is drawn with a sprite of the gamma layer.
pub(crate) fn adds_in_gamma(
    mesh: MainEntity,
    instances: &RenderMaterialInstances,
    materials: &ErasedRenderAssets<PreparedMaterial>,
) -> bool {
    let Some(id) = instances.instances.get(&mesh).map(|drawn| drawn.asset_id) else {
        return false;
    };
    let key = |material: &PreparedMaterial| material.properties.material_key.to_key::<EffectKey>();
    id.type_id() == TypeId::of::<EffectMaterial>()
        && materials
            .get(id)
            .is_some_and(|material| key(material).gamma)
}

impl Material for EffectMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/effects.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/effects.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/effects_depth.wesl".into()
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
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if key.bind_group_data.ignore_z
            && let Some(depth) = descriptor.depth_stencil.as_mut()
        {
            depth.depth_compare = Some(CompareFunction::Always);
            depth.depth_write_enabled = Some(false);
        }
        if matches!(
            key.bind_group_data.kind,
            ADDITIVE | hl2_simulation::projectile_visuals::KIND_ALPHA_ADD
        ) && let Some(fragment) = descriptor.fragment.as_mut()
        {
            fragment.shader_defs.push("EFFECT_ADDITIVE".into());
        }
        let blend = effect_blend(key.bind_group_data.kind);
        for target in (descriptor.fragment.iter_mut())
            .flat_map(|f| &mut f.targets)
            .flatten()
        {
            if blend.is_some() {
                target.blend = blend;
            }
            if key.bind_group_data.gamma {
                target.format = crate::rendering::gamma_layer::FORMAT;
            }
        }
        crate::rendering::shader_variants::tag(descriptor);
        Ok(())
    }
}
/// The sprite kind that blends by pure addition (source alpha, one): its quads commute.
pub(super) const ADDITIVE: usize = 3;
fn effect_blend(kind: usize) -> Option<BlendState> {
    match kind {
        ADDITIVE => Some(BlendState {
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

    /// Marks on bodies (`studio_decals`) are drawn with this material on their model's joints:
    /// without skinning they lie in the model's bind pose at the map's origin.
    #[test]
    fn the_effects_vertex_shader_poses_skinned_marks() {
        let shader = include_str!("../../assets/shaders/effects.wesl");
        let vertex = &shader[..shader.find("@fragment").unwrap()];
        assert!(vertex.contains("return pose_model(vertex);"));
        let pose = include_str!("../../assets/shaders/model_pose.wesl");
        for part in [
            "@if(SKINNED)\n    let world_from_local = skinning::skin_model(",
            "@if(!SKINNED)\n    let world_from_local = mesh_world_from_local;",
        ] {
            assert!(pose.replace("\r\n", "\n").contains(part), "{part}");
        }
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
