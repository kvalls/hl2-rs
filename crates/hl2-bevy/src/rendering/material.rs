//! Textures and Source materials for draws: fallback images, filtered samplers, VTF mip chains and the
//! `SourceMaterial` a material definition makes.
use super::{MaterialData, ModelLighting, SourceMaterial};
use crate::assets::{Modulate, self_illum::Mode as SelfIllumMode};
mod pipeline_state;
pub(crate) mod refract;
use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    material::AlphaMode,
    math::{Mat3, Vec3, Vec4},
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};
use pipeline_state::{casts_depth, faces_culled, mod2x_blend, multiply_blend};

/// Fallback for materials without an envmap (never sampled; envmap_tint.w is 0). Held by a
/// strong handle like the white fallback: a UUID handle does not keep the image alive, and
/// materials re-prepared later (per-frame model lighting) would then fail to bind.
pub(crate) fn black_cube() -> Image {
    let cube = source_assets::vtf::Cube {
        size: 1,
        hdr: false,
        faces: std::array::from_fn(|_| vec![0; 4]),
        mips: Vec::new(),
    };
    cube_image_filtered(&cube, hl2_ui::config::Filtering::Trilinear)
}

/// A six-layer cube texture: RGBA16F linear halves (HDR) or sRGB-encoded RGBA8 (LDR).
pub(super) fn cube_image_filtered(
    cube: &source_assets::vtf::Cube,
    filtering: hl2_ui::config::Filtering,
) -> Image {
    let mut image = Image::new_uninit(
        Extent3d {
            width: cube.size.into(),
            height: cube.size.into(),
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        if cube.hdr {
            TextureFormat::Rgba16Float
        } else {
            TextureFormat::Rgba8UnormSrgb
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(cube.layers());
    image.texture_descriptor.mip_level_count = cube.levels();
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..Default::default()
    });
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: if filtering.is_trilinear() {
            ImageFilterMode::Linear
        } else {
            ImageFilterMode::Nearest
        },
        anisotropy_clamp: filtering.aniso(),
        ..Default::default()
    });
    image
}

pub(crate) fn sampler_descriptor(
    repeat: bool,
    filtering: hl2_ui::config::Filtering,
) -> ImageSamplerDescriptor {
    let mode = if repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    let mipmap_filter = if filtering.is_trilinear() {
        ImageFilterMode::Linear
    } else {
        ImageFilterMode::Nearest
    };
    ImageSamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        address_mode_w: mode,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter,
        anisotropy_clamp: filtering.aniso(),
        ..Default::default()
    }
}

pub(crate) fn gpu_image_filtered(
    texture: source_assets::vtf::GpuImage,
    repeat: bool,
    srgb: bool,
    filtering: hl2_ui::config::Filtering,
) -> Image {
    use source_assets::vtf::GpuFormat;
    let format = match (texture.pixel_format, srgb) {
        (GpuFormat::Rgba8, false) => TextureFormat::Rgba8Unorm,
        (GpuFormat::Rgba8, true) => TextureFormat::Rgba8UnormSrgb,
        (GpuFormat::Bc1, false) => TextureFormat::Bc1RgbaUnorm,
        (GpuFormat::Bc1, true) => TextureFormat::Bc1RgbaUnormSrgb,
        (GpuFormat::Bc2, false) => TextureFormat::Bc2RgbaUnorm,
        (GpuFormat::Bc2, true) => TextureFormat::Bc2RgbaUnormSrgb,
        (GpuFormat::Bc3, false) => TextureFormat::Bc3RgbaUnorm,
        (GpuFormat::Bc3, true) => TextureFormat::Bc3RgbaUnormSrgb,
    };
    let mut image = Image::new(
        Extent3d {
            width: texture.width.into(),
            height: texture.height.into(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        texture.data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(sampler_descriptor(repeat, filtering));
    image
}

pub(super) fn image_filtered(
    width: u16,
    height: u16,
    rgba: Vec<u8>,
    repeat: bool,
    filtering: hl2_ui::config::Filtering,
) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: width.into(),
            height: height.into(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(sampler_descriptor(repeat, filtering));
    image
}

/// Samples these textures without filtering when a video policy's render budget asks.
pub(super) fn unfilter<'a>(
    images: &mut Assets<Image>,
    handles: impl Iterator<Item = &'a Handle<Image>>,
    nearest: bool,
) {
    for handle in handles.filter(|_| nearest) {
        let Some(mut image) = images.get_mut(handle) else {
            continue;
        };
        if let ImageSampler::Descriptor(descriptor) = &mut image.sampler {
            descriptor.mag_filter = ImageFilterMode::Nearest;
            descriptor.min_filter = ImageFilterMode::Nearest;
            descriptor.mipmap_filter = ImageFilterMode::Nearest;
            descriptor.anisotropy_clamp = 1;
        }
    }
}

/// A repeating texture with its authored VTF mip chain (largest first), sampled according to
/// `filtering`, in sRGB or linear color space.
pub(super) fn mip_image_with_format(
    chain: &[source_assets::vtf::Image],
    filtering: hl2_ui::config::Filtering,
    srgb: bool,
) -> Image {
    let top = &chain[0];
    let total_bytes: usize = chain.iter().map(|mip| mip.rgba.len()).sum();
    let mut data = Vec::with_capacity(total_bytes);
    for mip in chain {
        data.extend_from_slice(&mip.rgba);
    }
    let format = if srgb {
        TextureFormat::Rgba8UnormSrgb
    } else {
        TextureFormat::Rgba8Unorm
    };
    let mut result = Image::new_uninit(
        Extent3d {
            width: top.width.into(),
            height: top.height.into(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    result.data = Some(data);
    result.texture_descriptor.mip_level_count = chain.len() as u32;
    result.sampler = ImageSampler::Descriptor(sampler_descriptor(true, filtering));
    result
}

/// A repeating sRGB texture with its authored VTF mip chain (largest first), sampled
/// according to the configured filtering mode.
pub(super) fn mip_image_filtered(
    chain: &[source_assets::vtf::Image],
    filtering: hl2_ui::config::Filtering,
) -> Image {
    mip_image_with_format(chain, filtering, true)
}

#[allow(dead_code)]
pub(super) fn mip_image(chain: &[source_assets::vtf::Image]) -> Image {
    mip_image_filtered(chain, hl2_ui::config::Filtering::Trilinear)
}

pub(crate) fn image(width: u16, height: u16, rgba: Vec<u8>, repeat: bool) -> Image {
    image_filtered(
        width,
        height,
        rgba,
        repeat,
        hl2_ui::config::Filtering::Trilinear,
    )
}

/// The white, black cube and flashlight cookie textures every material binds.
pub(crate) type Fallbacks<'a> = (&'a Handle<Image>, &'a Handle<Image>, &'a Handle<Image>);

/// `parameters.w` of a WorldVertexTransition material: lerp the base toward the second texture
/// slot (`iris`) by vertex alpha.
pub(crate) const BLEND_SECOND_BASE: f32 = 2.;
/// `parameters.z` of a DecalModulate material: output twice the texture for the multiply blend.
pub(crate) const MODULATE_OUTPUT: f32 = 2.;
/// `parameters.z` of a `Modulate` (`$mod2x 0`) material: 1x multiply toward white by alpha.
pub(crate) const MODULATE_1X_OUTPUT: f32 = 4.;
/// `parameters.z` of a `Modulate` (`$mod2x 1`) material: 2x multiply toward grey by alpha.
pub(crate) const MODULATE_2X_OUTPUT: f32 = 5.;

fn source_parameters(definition: &MaterialData, alpha: AlphaMode, has_iris: bool) -> Vec4 {
    Vec4::new(
        definition.alpha_cutoff.unwrap_or(
            if matches!(alpha, AlphaMode::Opaque) || definition.modulate.is_shader() {
                0.
            } else {
                0.001
            },
        ),
        f32::from(matches!(alpha, AlphaMode::Opaque) || definition.solid_alpha),
        // z: 1 additive output, 2 DecalModulate, 3 Refract, 4 Modulate 1x, 5 Modulate mod2x.
        match definition.modulate {
            Modulate::Decal => MODULATE_OUTPUT,
            Modulate::Multiply => MODULATE_1X_OUTPUT,
            Modulate::Mod2x => MODULATE_2X_OUTPUT,
            Modulate::None => match alpha {
                AlphaMode::Add => 1.,
                AlphaMode::Multiply => MODULATE_OUTPUT,
                _ => 0.,
            },
        },
        if definition.camera {
            if definition.camera_vertex_color {
                -2.
            } else {
                -1.
            }
        } else if definition.two_texture.is_some() {
            -3.
        } else if definition.base2.is_some() {
            BLEND_SECOND_BASE
        } else {
            f32::from(has_iris)
        },
    )
}

pub(crate) fn make_material(
    definition: &MaterialData,
    base: Handle<Image>,
    lightmap: Handle<Image>,
    iris: Option<Handle<Image>>,
    (white, black_cube, flashlight): Fallbacks,
) -> SourceMaterial {
    let alpha = alpha_mode(definition);
    let unlit = definition.unlit
        || definition.camera
        || definition.two_texture.is_some()
        || matches!(alpha, AlphaMode::Add | AlphaMode::Multiply);
    let base = if definition.modulate.is_shader() && definition.base_path.is_none() {
        white.clone()
    } else {
        base
    };
    let mut material = SourceMaterial {
        tint: Vec4::new(
            definition.tint[0],
            definition.tint[1],
            definition.tint[2],
            definition.opacity,
        ),
        parameters: source_parameters(definition, alpha, iris.is_some()),
        iris: iris.unwrap_or_else(|| white.clone()),
        detail: white.clone(),
        secondary_uv: Mat3::IDENTITY,
        lighting: ModelLighting {
            params: Vec4::new(0., 0., 0., f32::from(unlit)),
            ..Default::default()
        },
        flashlight: flashlight.clone(),
        viewmodel_flashlight: Default::default(),
        eye_rows: crate::eyes::EYE_ROWS,
        material_rows: crate::material_slots::MATERIAL_ROWS,
        light_rows: crate::material_slots::LIGHT_ROWS,
        dynamic: bevy::math::Vec4::new(-1., 0., -1., 0.),
        detail_params: Vec4::ZERO,
        detail_tint: Vec4::ONE,
        base_scroll: bevy::math::Vec2::from_array(definition.base_scroll)
            .extend(0.)
            .extend(0.),
        phong_spec: definition.phong.as_ref().map_or(Vec4::ZERO, |p| {
            Vec4::new(
                p.exponent,
                p.exponent_factor,
                p.boost,
                f32::from(p.base_alpha_mask) * 2. + f32::from(p.fastpath_extras) * 4.,
            )
        }),
        phong_tint: definition
            .phong
            .as_ref()
            .map_or(Vec4::ZERO, |p| Vec3::from_array(p.tint).extend(0.)),
        phong_fresnel: definition.phong.as_ref().map_or(Vec4::ZERO, |p| {
            Vec3::from_array(p.fresnel_ranges).extend(0.)
        }),
        phong_exponent: white.clone(),
        phong: definition.phong.is_some(),
        envmap: black_cube.clone(),
        envmap_tint: Vec3::from_array(definition.envmap_tint).extend(0.),
        envmap_contrast: Vec3::from_array(definition.envmap_contrast)
            .extend(definition.fresnel_reflection),
        envmap_saturation: Vec3::from_array(definition.envmap_saturation)
            .extend(crate::assets::envmap_select::shader_flags(definition)),
        envmap_mask: white.clone(),
        self_illum: definition.self_illum.map_or(Vec4::ZERO, |s| {
            // The mask mode starts off and `bind_aux` turns it on with its texture.
            let mode = match s.mode {
                SelfIllumMode::Mask => 0.,
                mode => f32::from(mode as u8),
            };
            Vec3::from_array(s.tint).extend(mode)
        }),
        aux_params: definition
            .self_illum
            .and_then(|s| s.fresnel)
            .map_or(Vec4::ZERO, Vec4::from_array),
        aux: white.clone(),
        bump2: white.clone(),
        base,
        lightmap: if definition.unlit {
            white.clone()
        } else {
            lightmap
        },
        lightmap_bump: Handle::default(),
        alpha,
        decal_order: 0,
        two_sided: definition.two_sided,
        write_z: definition.write_z,
    };
    refract::apply(&mut material, definition);
    material
}

/// Bit 64 marks a bound studio diffuse normal. The auxiliary vector can
/// already hold a self-illumination Fresnel ramp on the same material.
pub(super) fn bind_studio_normal(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    mask: Option<&Handle<Image>>,
    plain: bool,
) {
    if let Some(normal) =
        mask.filter(|_| !plain && definition.diffuse_bump && definition.envmap_bump)
    {
        material.envmap_mask = normal.clone();
        material.envmap_saturation.w = (material.envmap_saturation.w as u32 | 64) as f32;
    }
}

/// Binds the extra texture and turns on what needs it: the `$selfillummask` mode, or
/// WorldVertexTransition's blend modulation. The envmap-mask-alpha self-illum needs its mask
/// bound (it is only with a reflection), else it would glow everywhere.
pub(crate) fn bind_aux(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    aux: Option<&Handle<Image>>,
    white: &Handle<Image>,
) {
    let mode = definition.self_illum.map(|s| s.mode);
    if let Some(aux) = aux {
        if material.parameters.w == BLEND_SECOND_BASE {
            material.aux = aux.clone();
            material.aux_params.x = 1.;
        } else if mode == Some(SelfIllumMode::Mask) {
            material.aux = aux.clone();
            material.self_illum.w = f32::from(SelfIllumMode::Mask as u8);
        }
    }
    if mode == Some(SelfIllumMode::EnvmapMaskAlpha) && material.envmap_mask == *white {
        material.self_illum.w = 0.;
    }
}

/// Binds the `$phongexponenttexture` and its bound flag, unless `plain_materials` (which leaves
/// the fast-path exponent and mask, as it does for studio normals).
pub(crate) fn bind_phong_exponent(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    handle: Option<&Handle<Image>>,
    plain: bool,
) {
    if definition.phong.is_none() || plain {
        return;
    }
    if let Some(handle) = handle {
        material.phong_exponent = handle.clone();
        if (material.phong_spec.w as i32 & 1) == 0 {
            material.phong_spec.w += 1.;
        }
    }
}

/// The studio normal and the phong exponent texture on a lit model material.
pub(crate) fn bind_lit_textures(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    normal: Option<&Handle<Image>>,
    phong_tex: Option<&Handle<Image>>,
    plain: bool,
) {
    bind_studio_normal(material, definition, normal, plain);
    bind_phong_exponent(material, definition, phong_tex, plain);
}

/// Binds `$detail` texture and shader parameters onto `material` unless skipped by `plain_materials`.
pub(crate) fn bind_detail(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    texture: Option<&Handle<Image>>,
    plain_materials: bool,
) {
    let Some(d) = definition.detail.as_ref() else {
        return;
    };
    if plain_materials && !d.two_texture_blend {
        return;
    }
    let Some(handle) = texture else {
        return;
    };
    material.detail = handle.clone();
    material.detail_params = Vec4::new(d.scale[0], d.scale[1], d.blend_factor, d.shader_mode());
    material.detail_tint = Vec3::from_array(d.tint).extend(0.0);
}

/// Promotes opaque or alpha-masked materials to alpha blending so dynamic entity
/// alpha modulation (`renderamt`, `renderfx`, portal windows) can fade smoothly.
pub(crate) fn promote_alpha_blend(material: &mut SourceMaterial, alpha_scale: f32) {
    if refract::refracts(material) {
        return;
    }
    match material.alpha {
        AlphaMode::Opaque => {
            material.alpha = AlphaMode::Blend;
            material.parameters.x = material.parameters.x.max(0.001);
        }
        AlphaMode::Mask(cutoff) => {
            material.alpha = AlphaMode::Blend;
            material.parameters.x = (cutoff * alpha_scale).max(0.001);
        }
        _ => {}
    }
}

/// Applies entity `rendercolor` / `renderamt` modulation, promoting opaque or
/// alpha-masked materials to alpha blending when entity opacity is below 1
/// (Source SDK `materialsystem/stdshaders/BaseVSShader.cpp` `EvaluateBlendRequirements`).
pub(crate) fn apply_entity_modulation(material: &mut SourceMaterial, modulation: Vec4) {
    material.tint *= modulation;
    if modulation.w < 1. {
        promote_alpha_blend(material, modulation.w);
    }
}

pub(crate) fn alpha_mode(material: &MaterialData) -> AlphaMode {
    if material.modulate.is_active() {
        // Bevy Multiply blends Dst x Src + Dst x (1 - SrcAlpha): opaque output is Dst x Src.
        AlphaMode::Multiply
    } else if material.additive {
        AlphaMode::Add
    } else if let Some(cutoff) = material.alpha_cutoff {
        // Without antialiasing Bevy draws AlphaToCoverage as a mask: the shader's alpha test.
        if material.alpha_to_coverage {
            AlphaMode::AlphaToCoverage
        } else {
            AlphaMode::Mask(cutoff)
        }
    } else if material.translucent || material.opacity < 1. || material.window_imposter {
        AlphaMode::Blend
    } else {
        AlphaMode::Opaque
    }
}

pub(crate) fn fallback_bump_array(images: &mut bevy::asset::Assets<Image>) -> Handle<Image> {
    let one = 0x3c00u16.to_le_bytes();
    let bytes: Vec<u8> = std::iter::repeat_n(one, 12).flatten().collect();
    images.add(Image::new(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 3,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    ))
}

/// The images every map's materials fall back to: white, a black cube, the flashlight cookie and the
/// magenta-and-grey missing texture.
pub(crate) fn fallback_images(
    images: &mut bevy::asset::Assets<Image>,
    cookie: Option<&source_assets::vtf::Image>,
    filtering: hl2_ui::config::Filtering,
) -> (Handle<Image>, Handle<Image>, Handle<Image>, Handle<Image>) {
    let missing = vec![
        255, 0, 255, 255, 30, 30, 30, 255, 30, 30, 30, 255, 255, 0, 255, 255,
    ];
    let mut checker = image_filtered(2, 2, missing, true, filtering);
    checker.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    (
        images.add(image_filtered(1, 1, vec![255; 4], false, filtering)),
        images.add(black_cube()),
        images.add(crate::flashlight::cookie_image(cookie)),
        images.add(checker),
    )
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum ModulateBlend {
    None,
    Multiply,
    Mod2x,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct MaterialKey {
    two_sided: bool,
    may_discard: bool,
    model_lit: bool,
    envmap: bool,
    translucent: bool,
    modulate: ModulateBlend,
    refract: bool,
    masked_refract: bool,
    writes_depth: bool,
    detail: bool,
    bump_lightmap: bool,
    phong: bool,
}
impl From<&SourceMaterial> for MaterialKey {
    fn from(material: &SourceMaterial) -> Self {
        let modulate = if matches!(material.alpha, AlphaMode::Multiply) {
            if (material.parameters.z - MODULATE_1X_OUTPUT).abs() < 0.5 {
                ModulateBlend::Multiply
            } else {
                ModulateBlend::Mod2x
            }
        } else {
            ModulateBlend::None
        };
        Self {
            two_sided: material.two_sided,
            may_discard: !matches!(material.alpha, AlphaMode::Opaque) || material.parameters.x > 0.,
            model_lit: material.lighting.params.x > 0.5
                || material.dynamic.z >= 0.
                || (material.parameters.w > 0.5 && material.parameters.w < 1.5),
            envmap: material.envmap_tint.w > 0.5,
            translucent: matches!(
                material.alpha,
                AlphaMode::Blend | AlphaMode::Premultiplied | AlphaMode::Add | AlphaMode::Multiply
            ),
            modulate,
            refract: refract::refracts(material),
            masked_refract: refract::masked(material),
            writes_depth: refract::writes_depth(material) || material.write_z,
            detail: material.detail_params.w > 0.5,
            bump_lightmap: material.lighting.params.y > 0.5,
            phong: material.phong,
        }
    }
}

impl bevy::pbr::Material for SourceMaterial {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/source.wesl".into()
    }
    fn prepass_fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/source_depth.wesl".into()
    }
    fn depth_bias(&self) -> f32 {
        self.decal_order as f32 * 0.125
    }
    fn reads_view_transmission_texture(&self) -> bool {
        refract::refracts(self)
    }
    fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // BSP render triangles are normalized before model append; vmdl already
        // supplies CCW model triangles. Both now use Bevy's CCW front face.
        descriptor.primitive.front_face = bevy::render::render_resource::FrontFace::Ccw;
        descriptor.primitive.cull_mode = faces_culled(
            descriptor.primitive.cull_mode,
            key.bind_group_data.two_sided,
            key.mesh_key,
        );
        if !casts_depth(key.bind_group_data.translucent, key.mesh_key) {
            // Bevy queues translucent meshes into light depth views too; the pipeline keeps
            // its vertex stage (the draw stays valid) but rasterizes no depth.
            descriptor.fragment = None;
            if let Some(depth) = &mut descriptor.depth_stencil {
                depth.depth_write_enabled = Some(false);
                depth.depth_compare = Some(bevy::render::render_resource::CompareFunction::Never);
            }
            return Ok(());
        }
        if key.bind_group_data.writes_depth
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.depth_write_enabled = Some(true);
        }
        if let Some(fragment) = &mut descriptor.fragment {
            if !key.bind_group_data.translucent {
                fragment.shader_defs.push("SOURCE_OPAQUE".into());
            }
            if key.bind_group_data.may_discard {
                fragment.shader_defs.push("SOURCE_MAY_DISCARD".into());
            }
            if key.bind_group_data.model_lit {
                fragment.shader_defs.push("SOURCE_MODEL_LIT".into());
            }
            if key.bind_group_data.envmap {
                fragment.shader_defs.push("SOURCE_ENVMAP".into());
            }
            if key.bind_group_data.phong {
                fragment.shader_defs.push("SOURCE_PHONG".into());
            }
            if key.bind_group_data.refract {
                fragment.shader_defs.push("SOURCE_REFRACT".into());
            }
            if key.bind_group_data.detail {
                fragment.shader_defs.push("SOURCE_DETAIL".into());
            }
            if key.bind_group_data.bump_lightmap {
                fragment.shader_defs.push("SOURCE_BUMP_LIGHTMAP".into());
            }
            if let Some(Some(target)) = fragment.targets.first_mut() {
                if key.bind_group_data.masked_refract {
                    target.blend = Some(refract::mask_blend());
                }
                match key.bind_group_data.modulate {
                    ModulateBlend::Multiply => target.blend = Some(multiply_blend(target.blend)),
                    ModulateBlend::Mod2x => target.blend = Some(mod2x_blend(target.blend)),
                    ModulateBlend::None => {}
                }
            }
        }
        Ok(())
    }
}

/// A texture's GPU image, uploaded once per texture path; bases repeat, the iris does not.
pub(super) fn texture_handle(
    handles: &mut std::collections::BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    (path, image, repeat): (&str, &source_assets::vtf::GpuImage, bool),
    filtering: hl2_ui::config::Filtering,
) -> Handle<Image> {
    handles
        .entry(path.to_owned())
        .or_insert_with(|| images.add(gpu_image_filtered(image.clone(), repeat, false, filtering)))
        .clone()
}

/// Owned variant of [`texture_handle`], moving `GpuImage` into Bevy without cloning.
pub(super) fn texture_handle_owned(
    handles: &mut std::collections::BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    (path, image, repeat, srgb): (&str, source_assets::vtf::GpuImage, bool, bool),
    filtering: hl2_ui::config::Filtering,
) -> Handle<Image> {
    if let Some(handle) = handles.get(path) {
        return handle.clone();
    }
    let handle = images.add(gpu_image_filtered(image, repeat, srgb, filtering));
    handles.insert(path.to_owned(), handle.clone());
    handle
}

#[derive(Default)]
pub(super) struct UploadedTextures {
    pub handles: std::collections::BTreeMap<String, Handle<Image>>,
    pub bases: std::collections::BTreeMap<String, Handle<Image>>,
    pub seconds: std::collections::BTreeMap<String, Handle<Image>>,
    pub irises: std::collections::BTreeMap<String, Handle<Image>>,
    pub overlays: std::collections::BTreeMap<String, Handle<Image>>,
    pub two_textures: super::map_draw::TwoTextures,
    pub envmaps: std::collections::BTreeMap<String, Handle<Image>>,
    pub envmap_masks: std::collections::BTreeMap<String, Handle<Image>>,
    pub auxes: std::collections::BTreeMap<String, Handle<Image>>,
    pub bumps2: std::collections::BTreeMap<String, Handle<Image>>,
    pub details: std::collections::BTreeMap<String, Handle<Image>>,
    pub phong_exponents: std::collections::BTreeMap<String, Handle<Image>>,
}

impl UploadedTextures {
    /// The maps from a material name to one of its textures, in a fixed order.
    pub(super) fn by_material(
        &mut self,
    ) -> [&mut std::collections::BTreeMap<String, Handle<Image>>; 10] {
        [
            &mut self.bases,
            &mut self.seconds,
            &mut self.irises,
            &mut self.overlays,
            &mut self.envmaps,
            &mut self.envmap_masks,
            &mut self.auxes,
            &mut self.bumps2,
            &mut self.details,
            &mut self.phong_exponents,
        ]
    }
}

type PendingGpuImages =
    std::collections::BTreeMap<String, (std::sync::Arc<source_assets::vtf::GpuImage>, bool, bool)>;

#[derive(Default)]
struct DrainedSlots {
    pending: PendingGpuImages,
    bases: std::collections::BTreeMap<String, Handle<Image>>,
    base_keys: Vec<(String, String)>,
    second_keys: Vec<(String, String)>,
    iris_keys: Vec<(String, String)>,
    overlay_keys: Vec<(String, String)>,
    mask_keys: Vec<(String, String)>,
    aux_keys: Vec<(String, String)>,
    bump_keys: Vec<(String, String)>,
    detail_keys: Vec<(String, String)>,
    phong_keys: Vec<(String, String)>,
}

fn drain_material_gpu_images(
    materials: &mut std::collections::BTreeMap<String, MaterialData>,
    camera_target: &Handle<Image>,
    missing: &Handle<Image>,
) -> DrainedSlots {
    let mut slots = DrainedSlots::default();
    let mut queue =
        |key: &str, arc: std::sync::Arc<source_assets::vtf::GpuImage>, repeat: bool, srgb: bool| {
            slots
                .pending
                .entry(key.to_owned())
                .and_modify(|(_, existing_repeat, existing_srgb)| {
                    *existing_repeat |= repeat;
                    *existing_srgb |= srgb;
                })
                .or_insert((arc, repeat, srgb));
        };

    for (name, material) in materials {
        if material.camera {
            slots.bases.insert(name.clone(), camera_target.clone());
            let _ = material.base.take();
        } else if let (Some(arc), Some(path)) = (material.base.take(), material.base_path.as_ref())
        {
            queue(path, arc, true, false);
            slots.base_keys.push((name.clone(), path.clone()));
            // Flipbook frames upload as the base does, beside it.
            for (key, frame) in crate::assets::flipbook::Flipbook::take_frames(material) {
                queue(&key, frame, true, false);
            }
        } else {
            slots.bases.insert(name.clone(), missing.clone());
        }
        if let Some((path, arc)) = material.base2.take() {
            queue(&path, arc, true, false);
            slots.second_keys.push((name.clone(), path));
        }
        if let (Some(arc), Some(path)) = (material.iris.take(), material.iris_path.as_ref()) {
            queue(path, arc, false, false);
            slots.iris_keys.push((name.clone(), path.clone()));
        }
        if let (Some(arc), Some(path)) = (
            material.camera_overlay.take(),
            material.camera_overlay_path.as_ref(),
        ) {
            let key = format!("{path}#srgb");
            queue(&key, arc, true, true);
            slots.overlay_keys.push((name.clone(), key));
        }
        if let (Some(arc), Some(path)) = (
            material.envmap_mask.take(),
            material.envmap_mask_path.as_ref(),
        ) {
            queue(path, arc, true, false);
            slots.mask_keys.push((name.clone(), path.clone()));
        }
        if let Some((path, arc)) = material.bump2.take() {
            queue(&path, arc, true, false);
            slots.bump_keys.push((name.clone(), path));
        }
        // Masks and blend modulation are data, read at the base UVs.
        if let (Some(arc), Some(path)) = (material.aux.take(), material.aux_path.as_ref()) {
            queue(path, arc, true, false);
            slots.aux_keys.push((name.clone(), path.clone()));
        }
        if let Some(detail) = &mut material.detail
            && let Some(arc) = detail.texture.take()
        {
            let key = detail.gpu_key();
            queue(&key, arc, true, detail.srgb);
            slots.detail_keys.push((name.clone(), key));
        }
        // The exponent texture is data (red exponent, green tint mask), read linearly.
        if let Some(phong) = &mut material.phong
            && let (Some(arc), Some(path)) = (
                phong.exponent_texture.take(),
                phong.exponent_texture_path.clone(),
            )
        {
            queue(&path, arc, true, false);
            slots.phong_keys.push((name.clone(), path));
        }
    }
    slots
}

pub(super) fn upload_map_textures(
    loaded: &mut crate::assets::LoadedMap,
    images: &mut Assets<Image>,
    camera_target: &Handle<Image>,
    (filtering, nearest): (hl2_ui::config::Filtering, bool),
    missing: &Handle<Image>,
) -> UploadedTextures {
    let fallbacks = (camera_target, missing);
    let materials = &mut loaded.materials;
    let uploaded = upload_textures(materials, Default::default(), images, fallbacks, filtering);
    unfilter(images, uploaded.handles.values(), nearest);
    uploaded
}

/// Uploads the decoded textures of `materials` that `handles` does not hold yet; returns
/// `handles` with them and each material's own.
pub(super) fn upload_textures(
    materials: &mut std::collections::BTreeMap<String, MaterialData>,
    mut handles: std::collections::BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    (camera_target, missing): (&Handle<Image>, &Handle<Image>),
    filtering: hl2_ui::config::Filtering,
) -> UploadedTextures {
    let mut drained = drain_material_gpu_images(materials, camera_target, missing);
    for (key, (arc, repeat, srgb)) in drained.pending {
        match std::sync::Arc::try_unwrap(arc) {
            Ok(owned) => {
                texture_handle_owned(&mut handles, images, (&key, owned, repeat, srgb), filtering);
            }
            Err(shared) if !srgb => {
                texture_handle(&mut handles, images, (&key, &shared, repeat), filtering);
            }
            Err(shared) => {
                texture_handle_owned(
                    &mut handles,
                    images,
                    (&key, (*shared).clone(), repeat, true),
                    filtering,
                );
            }
        }
    }
    for (name, key) in drained.base_keys {
        drained.bases.insert(name, handles[&key].clone());
    }
    let resolve =
        |keys: Vec<(String, String)>| -> std::collections::BTreeMap<String, Handle<Image>> {
            keys.into_iter()
                .map(|(name, key)| (name, handles[&key].clone()))
                .collect()
        };
    let seconds = resolve(drained.second_keys);
    let irises = resolve(drained.iris_keys);
    let overlays = resolve(drained.overlay_keys);
    let envmap_masks = resolve(drained.mask_keys);
    let auxes = resolve(drained.aux_keys);
    let bumps2 = resolve(drained.bump_keys);
    let details = resolve(drained.detail_keys);
    let phong_exponents = resolve(drained.phong_keys);
    let two_textures = upload_two_textures(materials, &mut handles, images, filtering);
    let envmaps = upload_envmaps(materials, &mut handles, images, filtering);
    UploadedTextures {
        handles,
        bases: drained.bases,
        seconds,
        irises,
        overlays,
        two_textures,
        envmaps,
        envmap_masks,
        auxes,
        bumps2,
        details,
        phong_exponents,
    }
}

fn upload_two_textures(
    materials: &std::collections::BTreeMap<String, MaterialData>,
    handles: &mut std::collections::BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    filtering: hl2_ui::config::Filtering,
) -> super::map_draw::TwoTextures {
    materials
        .iter()
        .filter_map(|(name, m)| {
            let textures = m.two_texture.as_ref()?;
            let mut upload = |path: &str, frames: &crate::assets::TextureFrames| {
                frames
                    .iter()
                    .enumerate()
                    .map(|(i, chain)| {
                        handles
                            .entry(format!("{path}#frame{i}#mips#srgb"))
                            .or_insert_with(|| images.add(mip_image_filtered(chain, filtering)))
                            .clone()
                    })
                    .collect::<Vec<_>>()
            };
            let base = upload(m.base_path.as_deref()?, &textures.base_frames);
            let second = upload(&textures.second_path, &textures.second_frames);
            Some((name.clone(), (base, second)))
        })
        .collect()
}

fn upload_envmaps(
    materials: &std::collections::BTreeMap<String, MaterialData>,
    handles: &mut std::collections::BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    filtering: hl2_ui::config::Filtering,
) -> std::collections::BTreeMap<String, Handle<Image>> {
    materials
        .iter()
        .filter_map(|(name, m)| {
            let (cube, path) = m.envmap.as_ref().zip(m.envmap_path.as_ref())?;
            let handle = handles
                .entry(format!("{path}#cube"))
                .or_insert_with(|| images.add(cube_image_filtered(cube, filtering)))
                .clone();
            Some((name.clone(), handle))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::pbr::MeshPipelineKey;
    use bevy::render::render_resource::{
        BlendComponent, BlendFactor, BlendOperation, BlendState, Face,
    };

    #[test]
    fn aux_features_turn_on_only_with_their_texture() {
        use crate::assets::self_illum::{Mode, SelfIllum};
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let aux = images.add(image(1, 1, vec![0; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let make = |definition: &MaterialData| {
            let fallbacks = (&white, &cube, &cookie);
            make_material(definition, white.clone(), white.clone(), None, fallbacks)
        };
        let illum = |mode| {
            Some(SelfIllum {
                tint: [1.; 3],
                mode,
                fresnel: None,
            })
        };
        let bumped = MaterialData {
            diffuse_bump: true,
            envmap_bump: true,
            ..Default::default()
        };
        let mut studio = make(&bumped);
        bind_studio_normal(&mut studio, &bumped, None, false);
        bind_studio_normal(&mut studio, &bumped, Some(&aux), true);
        assert_eq!(studio.envmap_mask, white);
        assert_eq!(studio.envmap_saturation.w, 0.);
        bind_studio_normal(&mut studio, &bumped, Some(&aux), false);
        assert_eq!(studio.envmap_mask, aux);
        assert_eq!(studio.envmap_saturation.w, 64.);
        let masked = MaterialData {
            self_illum: illum(Mode::Mask),
            ..Default::default()
        };
        let mut material = make(&masked);
        // Without its mask texture the white placeholder would light the whole model.
        bind_aux(&mut material, &masked, None, &white);
        assert_eq!(material.self_illum.w, 0.);
        bind_aux(&mut material, &masked, Some(&aux), &white);
        assert_eq!((material.self_illum.w, &material.aux), (2., &aux));
        let glowing = MaterialData {
            self_illum: illum(Mode::EnvmapMaskAlpha),
            ..Default::default()
        };
        let mut material = make(&glowing);
        assert_eq!(material.self_illum.w, 3.);
        bind_aux(&mut material, &glowing, None, &white);
        assert_eq!(material.self_illum.w, 0., "no envmap mask bound");
        let mut material = make(&glowing);
        material.envmap_mask = aux.clone();
        bind_aux(&mut material, &glowing, None, &white);
        assert_eq!(material.self_illum.w, 3.);
        let mut blended = make(&MaterialData::default());
        blended.parameters.w = BLEND_SECOND_BASE;
        bind_aux(&mut blended, &MaterialData::default(), Some(&aux), &white);
        assert_eq!((blended.aux_params.x, &blended.aux), (1., &aux));
    }

    #[test]
    fn decal_modulate_multiplies_the_frame_unlit() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let definition = MaterialData {
            modulate: Modulate::Decal,
            ..Default::default()
        };
        let decal = make_material(
            &definition,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert_eq!(decal.alpha, AlphaMode::Multiply);
        assert_eq!(decal.parameters.z, MODULATE_OUTPUT);
        // Alpha-tested above zero, and no flashlight on it.
        assert!(decal.parameters.x > 0. && decal.parameters.x < 0.01);
        assert_eq!(decal.lighting.params.w, 1.);
    }

    #[test]
    fn a_second_base_selects_the_vertex_alpha_blend_and_binds_the_second_slot() {
        let mut images = Assets::<Image>::default();
        let (white, cube, cookie) = (
            images.add(image(1, 1, vec![255; 4], false)),
            Handle::default(),
            Handle::default(),
        );
        let second = images.add(image(1, 1, vec![9; 4], true));
        let mut definition = MaterialData::default();
        let plain = make_material(
            &definition,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert_eq!(plain.parameters.w, 0.);
        definition.base2 = Some((
            "b.vtf".into(),
            std::sync::Arc::new(source_assets::vtf::GpuImage {
                width: 1,
                height: 1,
                data: vec![9; 4],
                pixel_format: source_assets::vtf::GpuFormat::Rgba8,
                vtf_format: 0,
                translucent: false,
            }),
        ));
        let blended = make_material(
            &definition,
            white.clone(),
            white.clone(),
            Some(second.clone()),
            (&white, &cube, &cookie),
        );
        assert_eq!(blended.parameters.w, BLEND_SECOND_BASE);
        assert_eq!(blended.iris, second);
        // Lightmapped like any world surface (the eye mode alone drops the lightmap).
        assert_eq!(blended.lighting.params.w, 0.);
    }

    #[test]
    fn motion_prepass_culls_like_the_colour_pass_and_shadows_keep_both_faces() {
        let motion = MeshPipelineKey::DEPTH_PREPASS | MeshPipelineKey::MOTION_VECTOR_PREPASS;
        assert_eq!(faces_culled(None, false, motion), Some(Face::Back));
        assert_eq!(faces_culled(None, true, motion), None);
        assert_eq!(
            faces_culled(None, false, MeshPipelineKey::DEPTH_PREPASS),
            None
        );
        let colour = MeshPipelineKey::NONE;
        assert_eq!(
            faces_culled(Some(Face::Back), false, colour),
            Some(Face::Back)
        );
        assert_eq!(faces_culled(Some(Face::Back), true, colour), None);
    }

    #[test]
    fn translucent_materials_draw_colour_but_cast_no_light_depth() {
        let shadow = MeshPipelineKey::DEPTH_PREPASS;
        assert!(casts_depth(false, shadow));
        assert!(!casts_depth(true, shadow));
        for blend in [
            MeshPipelineKey::BLEND_ALPHA,
            MeshPipelineKey::BLEND_PREMULTIPLIED_ALPHA,
            MeshPipelineKey::BLEND_MULTIPLY,
        ] {
            assert!(casts_depth(true, blend | shadow));
        }
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let key = |data: MaterialData| {
            MaterialKey::from(&make_material(
                &data,
                white.clone(),
                white.clone(),
                None,
                (&white, &cube, &cookie),
            ))
            .translucent
        };
        assert!(!key(MaterialData::default()));
        assert!(!key(MaterialData {
            alpha_cutoff: Some(0.5),
            ..Default::default()
        }));
        for (translucent, additive, modulate) in [
            (true, false, Modulate::None),
            (false, true, Modulate::None),
            (false, false, Modulate::Decal),
            (false, false, Modulate::Multiply),
            (false, false, Modulate::Mod2x),
        ] {
            assert!(key(MaterialData {
                translucent,
                additive,
                modulate,
                ..Default::default()
            }));
        }
    }

    #[test]
    fn material_key_only_enables_discard_for_non_opaque_or_alpha_tested_materials() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let opaque = make_material(
            &MaterialData::default(),
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert!(!MaterialKey::from(&opaque).may_discard);

        let mut custom_cutoff = opaque.clone();
        custom_cutoff.parameters.x = 0.25;
        assert!(MaterialKey::from(&custom_cutoff).may_discard);

        for (alpha_cutoff, translucent, additive, modulate) in [
            (Some(0.5), false, false, Modulate::None),
            (None, true, false, Modulate::None),
            (None, false, true, Modulate::None),
            (None, false, false, Modulate::Decal),
            (None, false, false, Modulate::Multiply),
            (None, false, false, Modulate::Mod2x),
        ] {
            let mat = make_material(
                &MaterialData {
                    alpha_cutoff,
                    translucent,
                    additive,
                    modulate,
                    ..Default::default()
                },
                white.clone(),
                white.clone(),
                None,
                (&white, &cube, &cookie),
            );
            assert!(MaterialKey::from(&mat).may_discard);
        }
    }

    #[test]
    fn gpu_image_filtered_maps_compressed_and_rgba_formats() {
        use source_assets::vtf::{GpuFormat, GpuImage};
        let cases = [
            (GpuFormat::Rgba8, 4, 4, 64, false, TextureFormat::Rgba8Unorm),
            (
                GpuFormat::Rgba8,
                4,
                4,
                64,
                true,
                TextureFormat::Rgba8UnormSrgb,
            ),
            (GpuFormat::Bc1, 4, 4, 8, false, TextureFormat::Bc1RgbaUnorm),
            (
                GpuFormat::Bc1,
                4,
                4,
                8,
                true,
                TextureFormat::Bc1RgbaUnormSrgb,
            ),
            (GpuFormat::Bc2, 4, 4, 16, false, TextureFormat::Bc2RgbaUnorm),
            (
                GpuFormat::Bc2,
                4,
                4,
                16,
                true,
                TextureFormat::Bc2RgbaUnormSrgb,
            ),
            (GpuFormat::Bc3, 4, 4, 16, false, TextureFormat::Bc3RgbaUnorm),
            (
                GpuFormat::Bc3,
                4,
                4,
                16,
                true,
                TextureFormat::Bc3RgbaUnormSrgb,
            ),
        ];
        for (pixel_format, width, height, bytes, srgb, expected) in cases {
            let img = gpu_image_filtered(
                GpuImage {
                    width,
                    height,
                    data: vec![0; bytes],
                    pixel_format,
                    vtf_format: 0,
                    translucent: false,
                },
                true,
                srgb,
                hl2_ui::config::Filtering::Trilinear,
            );
            assert_eq!(img.texture_descriptor.format, expected);
            assert_eq!(img.data.as_ref().map(Vec::len), Some(bytes));
        }
    }

    #[test]
    fn mip_and_cube_images_preserve_mip_levels_and_byte_layout() {
        let chain = [
            source_assets::vtf::Image {
                width: 2,
                height: 2,
                rgba: vec![1; 16],
                format: 0,
                translucent: false,
                mips: Vec::new(),
            },
            source_assets::vtf::Image {
                width: 1,
                height: 1,
                rgba: vec![2; 4],
                format: 0,
                translucent: false,
                mips: Vec::new(),
            },
        ];
        let mip = mip_image_filtered(&chain, hl2_ui::config::Filtering::Trilinear);
        assert_eq!(mip.texture_descriptor.mip_level_count, 2);
        assert_eq!(mip.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb);
        assert_eq!(mip.data.as_ref().map(Vec::len), Some(20));

        let cube = source_assets::vtf::Cube {
            size: 2,
            hdr: false,
            faces: std::array::from_fn(|_| vec![3; 16]),
            mips: vec![std::array::from_fn(|_| vec![4; 4])],
        };
        let cube_img = cube_image_filtered(&cube, hl2_ui::config::Filtering::Trilinear);
        assert_eq!(cube_img.texture_descriptor.mip_level_count, 2);
        assert_eq!(cube_img.data, Some(cube.layers()));
    }

    #[test]
    fn material_key_specializes_model_lit_and_envmap_independently() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());

        let world = make_material(
            &MaterialData::default(),
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        let world_key = MaterialKey::from(&world);
        assert!(!world_key.model_lit);
        assert!(!world_key.envmap);

        let mut world_refl = world.clone();
        world_refl.envmap_tint.w = 1.;
        let world_refl_key = MaterialKey::from(&world_refl);
        assert!(!world_refl_key.model_lit);
        assert!(world_refl_key.envmap);

        let mut model = world.clone();
        model.lighting = ModelLighting::fallback(false);
        let model_key = MaterialKey::from(&model);
        assert!(model_key.model_lit);
        assert!(!model_key.envmap);

        let eye = make_material(
            &MaterialData::default(),
            white.clone(),
            white.clone(),
            Some(white.clone()),
            (&white, &cube, &cookie),
        );
        assert!(MaterialKey::from(&eye).model_lit);

        let mut sky = world;
        sky.parameters.w = -2.;
        sky.lighting.params = Vec4::W;
        let sky_key = MaterialKey::from(&sky);
        assert!(!sky_key.model_lit);
        assert!(!sky_key.envmap);
    }

    #[test]
    fn decal_modulate_blends_both_terms_and_keeps_the_alpha_blend() {
        let blend = mod2x_blend(Some(BlendState::ALPHA_BLENDING));
        assert_eq!(blend.color.src_factor, BlendFactor::Dst);
        assert_eq!(blend.color.dst_factor, BlendFactor::Src);
        assert_eq!(blend.color.operation, BlendOperation::Add);
        assert_eq!(blend.alpha, BlendState::ALPHA_BLENDING.alpha);
        assert_eq!(mod2x_blend(None).alpha, BlendComponent::OVER);
    }

    #[test]
    fn entity_modulation_promotes_opaque_and_masked_materials_to_blend() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let make = |def: &MaterialData| {
            make_material(
                def,
                white.clone(),
                white.clone(),
                None,
                (&white, &cube, &cookie),
            )
        };

        let mut opaque_faded = make(&MaterialData::default());
        apply_entity_modulation(&mut opaque_faded, Vec4::new(1., 1., 1., 0.5));
        assert_eq!(opaque_faded.alpha, AlphaMode::Blend);
        assert!(opaque_faded.parameters.x >= 0.001);
        assert_eq!(opaque_faded.parameters.y, 1.);
        let faded_key = MaterialKey::from(&opaque_faded);
        assert!(faded_key.translucent);
        assert!(faded_key.may_discard);

        let mut masked_faded = make(&MaterialData {
            alpha_cutoff: Some(0.5),
            ..Default::default()
        });
        apply_entity_modulation(&mut masked_faded, Vec4::new(1., 1., 1., 0.4));
        assert_eq!(masked_faded.alpha, AlphaMode::Blend);
        assert!((masked_faded.parameters.x - 0.2).abs() < 1e-6);

        let mut opaque_full = make(&MaterialData::default());
        apply_entity_modulation(&mut opaque_full, Vec4::ONE);
        assert_eq!(opaque_full.alpha, AlphaMode::Opaque);

        let mut additive_faded = make(&MaterialData {
            additive: true,
            ..Default::default()
        });
        apply_entity_modulation(&mut additive_faded, Vec4::new(1., 1., 1., 0.5));
        assert_eq!(additive_faded.alpha, AlphaMode::Add);
        assert_eq!(additive_faded.tint.w, 0.5);

        let mut refract_faded = make(&MaterialData {
            refract: Some(crate::assets::refract::Refract {
                amount: 2.,
                blur: false,
                tinted: false,
                write_depth: true,
                scroll: [0., 0.],
                masked: false,
                color_modulate: false,
            }),
            ..Default::default()
        });
        apply_entity_modulation(&mut refract_faded, Vec4::new(1., 1., 1., 0.5));
        assert_eq!(refract_faded.alpha, AlphaMode::Opaque);

        let imposter = make(&MaterialData {
            window_imposter: true,
            ..Default::default()
        });
        assert_eq!(imposter.alpha, AlphaMode::Blend);
        assert!(MaterialKey::from(&imposter).may_discard);
    }

    #[test]
    fn bind_detail_sets_params_key_and_respects_plain_materials() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let detail = images.add(image(2, 2, vec![128; 16], true));
        let (cube, cookie) = (Handle::default(), Handle::default());

        let mut def = MaterialData {
            detail: Some(crate::assets::detail::DetailData {
                texture: None,
                path: "materials/detail/test.vtf".into(),
                scale: [4.0, 2.0],
                blend_factor: 0.75,
                blend_mode: 0,
                tint: [0.5, 0.5, 0.5],
                srgb: false,
                two_texture_blend: false,
            }),
            ..Default::default()
        };
        let mut mat = make_material(
            &def,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert!(!MaterialKey::from(&mat).detail);

        bind_detail(&mut mat, &def, Some(&detail), true);
        assert!(!MaterialKey::from(&mat).detail);

        bind_detail(&mut mat, &def, Some(&detail), false);
        assert!(MaterialKey::from(&mat).detail);
        assert_eq!(mat.detail, detail);
        assert_eq!(mat.detail_params, Vec4::new(4.0, 2.0, 0.75, 1.0));
        assert_eq!(mat.detail_tint, Vec4::new(0.5, 0.5, 0.5, 0.0));

        // WorldTwoTextureBlend keeps its detail layer even in plain-materials mode.
        def.detail.as_mut().unwrap().two_texture_blend = true;
        def.detail.as_mut().unwrap().blend_mode = crate::assets::detail::TWO_TEXTURE_OVER;
        let mut wttb = make_material(
            &def,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        bind_detail(&mut wttb, &def, Some(&detail), true);
        assert!(MaterialKey::from(&wttb).detail);
        assert_eq!(wttb.detail_params.w, 21.0);
    }

    #[test]
    fn phong_uniforms_and_exponent_binding_follow_the_definition() {
        use crate::assets::phong::PhongData;
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let tex = images.add(image(1, 1, vec![128; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());
        let def = MaterialData {
            phong: Some(PhongData {
                exponent: 15.,
                exponent_factor: 0.,
                tint: [-1., 0., 0.],
                boost: 5.,
                fresnel_ranges: [0.8, 0.5, 1.],
                base_alpha_mask: true,
                fastpath_extras: true,
                exponent_texture: None,
                exponent_texture_path: Some("materials/models/phong.vtf".into()),
            }),
            ..Default::default()
        };
        let mut mat = make_material(
            &def,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert!(MaterialKey::from(&mat).phong);
        assert_eq!(mat.phong_spec, Vec4::new(15., 0., 5., 6.));
        assert_eq!(mat.phong_tint, Vec4::new(-1., 0., 0., 0.));
        assert_eq!(mat.phong_fresnel, Vec4::new(0.8, 0.5, 1., 0.));
        // Plain materials leave the texture unbound; a bind sets it once (flag bit 0).
        bind_phong_exponent(&mut mat, &def, Some(&tex), true);
        assert_eq!(mat.phong_exponent, white);
        assert_eq!(mat.phong_spec.w, 6.);
        bind_phong_exponent(&mut mat, &def, Some(&tex), false);
        bind_phong_exponent(&mut mat, &def, Some(&tex), false);
        assert_eq!(mat.phong_exponent, tex);
        assert_eq!(mat.phong_spec.w, 7.);
        // Without $phong the uniforms stay zero and the key stays off.
        let plain = make_material(
            &MaterialData::default(),
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert!(!MaterialKey::from(&plain).phong);
        assert_eq!(plain.phong_spec, Vec4::ZERO);
    }

    #[test]
    fn bump_lightmap_key_tracks_lighting_param_y() {
        let mut mat = SourceMaterial::default();
        assert!(!MaterialKey::from(&mat).bump_lightmap);
        mat.lighting.params.y = 1.;
        assert!(MaterialKey::from(&mat).bump_lightmap);
    }

    #[test]
    fn refract_flags_carry_blur_tint_vertex_color_and_depth() {
        let mut material = SourceMaterial::default();
        refract::apply(
            &mut material,
            &MaterialData {
                refract: Some(crate::assets::refract::Refract {
                    amount: 2.,
                    blur: true,
                    tinted: true,
                    write_depth: false,
                    scroll: [0.25, -0.5],
                    masked: false,
                    color_modulate: true,
                }),
                ..Default::default()
            },
        );
        assert_eq!(material.parameters.z, refract::REFRACT_OUTPUT);
        // blur 1 + $refracttinttexture 2 + $vertexcolormodulate 8; `$nowritez 1` leaves 4 clear.
        assert_eq!(material.self_illum, Vec4::new(2., 11., 0.25, -0.5));
    }

    #[test]
    fn modulate_shader_1x_and_2x_select_blend_depth_and_no_refract() {
        let mut images = Assets::<Image>::default();
        let white = images.add(image(1, 1, vec![255; 4], false));
        let other = images.add(image(1, 1, vec![128; 4], false));
        let (cube, cookie) = (Handle::default(), Handle::default());

        let single = make_material(
            &MaterialData {
                modulate: Modulate::Multiply,
                write_z: true,
                unlit: true,
                ..Default::default()
            },
            other.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert_eq!(single.alpha, AlphaMode::Multiply);
        assert_eq!(single.base, white);
        assert_eq!(single.parameters.z, MODULATE_1X_OUTPUT);
        assert_eq!(single.parameters.x, 0.);
        assert_eq!(single.lighting.params.w, 1.);
        assert!(!refract::refracts(&single));
        let single_key = MaterialKey::from(&single);
        assert_eq!(single_key.modulate, ModulateBlend::Multiply);
        assert!(single_key.writes_depth);
        assert!(!single_key.refract);
        let single_blend = multiply_blend(None);
        assert_eq!(single_blend.color.src_factor, BlendFactor::Dst);
        assert_eq!(single_blend.color.dst_factor, BlendFactor::Zero);

        let mod2x = make_material(
            &MaterialData {
                modulate: Modulate::Mod2x,
                base_path: Some("materials/cit_cloud003.vtf".into()),
                unlit: true,
                ..Default::default()
            },
            other.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        assert_eq!(mod2x.alpha, AlphaMode::Multiply);
        assert_eq!(mod2x.base, other);
        assert_eq!(mod2x.parameters.z, MODULATE_2X_OUTPUT);
        assert_eq!(mod2x.parameters.x, 0.);
        assert!(!refract::refracts(&mod2x));
        let mod2x_key = MaterialKey::from(&mod2x);
        assert_eq!(mod2x_key.modulate, ModulateBlend::Mod2x);
        assert!(!mod2x_key.writes_depth);
        assert!(!mod2x_key.refract);
    }
}
