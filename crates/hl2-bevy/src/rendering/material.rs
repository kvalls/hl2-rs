//! Textures and Source materials for draws: fallback images, filtered samplers, VTF mip chains and the
//! `SourceMaterial` a material definition makes.
use super::{MaterialData, ModelLighting, SourceMaterial};
use bevy::pbr::MeshPipelineKey;
use bevy::render::render_resource::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, Face,
};
use bevy::{
    asset::{Assets, Handle, RenderAssetUsages},
    image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    material::AlphaMode,
    math::{Mat3, Vec3, Vec4},
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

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
    let mut image = Image::new(
        Extent3d {
            width: cube.size.into(),
            height: cube.size.into(),
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        cube.faces.concat(),
        if cube.hdr {
            TextureFormat::Rgba16Float
        } else {
            TextureFormat::Rgba8UnormSrgb
        },
        RenderAssetUsages::RENDER_WORLD,
    );
    // Image::new checks one level; each face's lower levels follow it in the same buffer.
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

/// A sprite's picture, which tiles across, along, both or neither.
pub(crate) fn sprite_image(sprite: &hl2_simulation::projectile_visuals::Sprite) -> Image {
    let picture = &sprite.image;
    let mut image = image(picture.width, picture.height, picture.rgba.clone(), false);
    let [across, along] = sprite.look.repeats;
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        for (mode, tiles) in [
            (&mut sampler.address_mode_u, across),
            (&mut sampler.address_mode_v, along),
        ] {
            if tiles {
                *mode = ImageAddressMode::Repeat;
            }
        }
    }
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

/// A decoded texture with its authored lower levels. `linear_light` is Source's EnableSRGBRead:
/// the sampler decodes each texel first, so texels blend in linear light. Blended in gamma, a
/// contrasty texture (gratings, gravel, foliage) comes out up to a quarter too dark.
pub(crate) fn texture_image(
    texture: &source_assets::vtf::Image,
    repeat: bool,
    linear_light: bool,
    filtering: hl2_ui::config::Filtering,
) -> Image {
    // One allocation for the whole chain; Image::new checks the first level only, and the lower
    // levels follow it in the same buffer.
    let mut pixels = Vec::with_capacity(texture.bytes());
    pixels.extend_from_slice(&texture.rgba);
    let mut image = image_filtered(texture.width, texture.height, pixels, repeat, filtering);
    if linear_light {
        image.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    }
    if let Some(data) = &mut image.data {
        for level in &texture.mips {
            data.extend_from_slice(level);
        }
    }
    image.texture_descriptor.mip_level_count = texture.mips.len() as u32 + 1;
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

/// A repeating sRGB texture with its authored VTF mip chain (largest first), sampled
/// according to the configured filtering mode.
pub(super) fn mip_image_filtered(
    chain: &[source_assets::vtf::Image],
    filtering: hl2_ui::config::Filtering,
) -> Image {
    let top = &chain[0];
    let mut result = image_filtered(top.width, top.height, top.rgba.clone(), true, filtering);
    // Image::new checks one level; the remaining mips follow it in the same buffer.
    result.data = Some(
        chain
            .iter()
            .flat_map(|mip| mip.rgba.iter().copied())
            .collect(),
    );
    result.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    result.texture_descriptor.mip_level_count = chain.len() as u32;
    result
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
    SourceMaterial {
        tint: Vec4::new(
            definition.tint[0],
            definition.tint[1],
            definition.tint[2],
            definition.opacity,
        ),
        parameters: Vec4::new(
            definition
                .alpha_cutoff
                .unwrap_or(if matches!(alpha, AlphaMode::Opaque) {
                    0.
                } else {
                    0.001
                }),
            f32::from(matches!(alpha, AlphaMode::Opaque)),
            // z: 1 additive output, 2 DecalModulate's mod2x.
            match alpha {
                AlphaMode::Add => 1.,
                AlphaMode::Multiply => 2.,
                _ => 0.,
            },
            if definition.camera {
                if definition.camera_vertex_color {
                    -2.
                } else {
                    -1.
                }
            } else if definition.two_texture.is_some() {
                -3.
            } else {
                f32::from(iris.is_some() && !definition.blended)
            },
        ),
        iris: iris.unwrap_or_else(|| white.clone()),
        secondary_uv: Mat3::IDENTITY,
        lighting: ModelLighting {
            params: Vec4::new(0., 0., 0., f32::from(unlit)),
            ..Default::default()
        },
        flashlight: flashlight.clone(),
        viewmodel_flashlight: Default::default(),
        envmap: black_cube.clone(),
        envmap_tint: Vec3::from_array(definition.envmap_tint).extend(0.),
        envmap_contrast: Vec3::from_array(definition.envmap_contrast)
            .extend(definition.fresnel_reflection),
        envmap_saturation: Vec3::from_array(definition.envmap_saturation)
            .extend(crate::assets::envmap_select::shader_flags(definition)),
        envmap_mask: white.clone(),
        self_illum: definition
            .self_illum
            .map_or(Vec4::ZERO, |tint| Vec3::from_array(tint).extend(1.)),
        base,
        lightmap: if definition.unlit {
            white.clone()
        } else {
            lightmap
        },
        alpha,
        two_sided: definition.two_sided,
    }
}

/// A vertex's colour. Only a ground that fades between two textures keeps its alpha, the share of the
/// second one; anywhere else that alpha would make the surface see-through.
pub(super) fn vertex_color(color: [u8; 4], material: Option<&MaterialData>) -> [f32; 4] {
    let [r, g, b, alpha] = color.map(|v| f32::from(v) / 255.);
    let ground = material.is_some_and(|m| m.blended);
    [r, g, b, if ground { alpha } else { 1. }]
}

/// Source render color/alpha of an entity (rendercolor, renderamt when rendermode != 0).
pub(super) fn entity_modulation(world: &modkit_core::World, id: usize) -> Vec4 {
    let Some(e) = world.entities.get(id) else {
        return Vec4::ONE;
    };
    let color = e
        .get("rendercolor")
        .and_then(modkit_core::parse_vec3)
        .map_or(Vec3::ONE, |c| {
            Vec3::from_array(c.to_array()).clamp(Vec3::ZERO, Vec3::splat(255.)) / 255.
        });
    let alpha = if e.get("rendermode").is_some_and(|m| m.trim() != "0") {
        e.get("renderamt")
            .and_then(|a| a.trim().parse::<f32>().ok())
            .map_or(1., |a| (a / 255.).clamp(0., 1.))
    } else {
        1.
    };
    color.extend(alpha)
}

/// Drawn in the blended pass, back to front.
pub(super) fn blends(definition: &MaterialData) -> bool {
    matches!(
        alpha_mode(definition),
        AlphaMode::Blend | AlphaMode::Add | AlphaMode::Multiply
    )
}
pub(super) fn alpha_mode(material: &MaterialData) -> AlphaMode {
    if material.modulate {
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
    } else if material.translucent || material.opacity < 1. {
        AlphaMode::Blend
    } else {
        AlphaMode::Opaque
    }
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

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct MaterialKey {
    two_sided: bool,
    modulate: bool,
}
impl From<&SourceMaterial> for MaterialKey {
    fn from(material: &SourceMaterial) -> Self {
        Self {
            two_sided: material.two_sided,
            modulate: matches!(material.alpha, AlphaMode::Multiply),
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
        // What is solid tells the water in front of it how deep it lies (source_fog.wesl).
        let blend = key
            .mesh_key
            .intersection(MeshPipelineKey::BLEND_RESERVED_BITS);
        if blend == MeshPipelineKey::BLEND_OPAQUE
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("SOURCE_OPAQUE".into());
        }
        if key.bind_group_data.modulate {
            let target = descriptor
                .fragment
                .as_mut()
                .and_then(|fragment| fragment.targets.first_mut())
                .and_then(Option::as_mut);
            if let Some(target) = target {
                target.blend = Some(mod2x_blend(target.blend));
            }
        }
        Ok(())
    }
}

/// DecalModulate (SDK DecalModulate_dx9.cpp): BlendFunc(DST_COLOR, SRC_COLOR), so the frame
/// becomes src x dst + dst x src = 2 x src x dst. The scene renders into an 8-bit target, which
/// clamps the fragment output to 0..1 before blending: Bevy's Multiply (Dst x Src) could only
/// darken, and the train's glass cracks (grey with brighter lines) changed no pixel. With both
/// terms the shader returns half the multiplier and keeps brightening up to 2 (linear).
fn mod2x_blend(current: Option<BlendState>) -> BlendState {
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
fn faces_culled(current: Option<Face>, two_sided: bool, mesh_key: MeshPipelineKey) -> Option<Face> {
    if two_sided {
        None
    } else if mesh_key.contains(MeshPipelineKey::MOTION_VECTOR_PREPASS) {
        Some(Face::Back)
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_uploads_its_authored_levels_and_colors_as_linear_light() {
        let texture = source_assets::vtf::Image {
            width: 4,
            height: 2,
            rgba: vec![5; 32],
            format: 0,
            translucent: false,
            mips: vec![vec![7; 8], vec![9; 4]],
        };
        let trilinear = hl2_ui::config::Filtering::Trilinear;
        let color = texture_image(&texture, true, true, trilinear);
        assert_eq!(color.texture_descriptor.mip_level_count, 3);
        assert_eq!(
            color.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        assert_eq!(
            color.data.unwrap(),
            [vec![5; 32], vec![7; 8], vec![9; 4]].concat()
        );
        let mask = texture_image(&texture, true, false, trilinear);
        assert_eq!(mask.texture_descriptor.format, TextureFormat::Rgba8Unorm);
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
    fn decal_modulate_blends_both_terms_and_keeps_the_alpha_blend() {
        let blend = mod2x_blend(Some(BlendState::ALPHA_BLENDING));
        assert_eq!(blend.color.src_factor, BlendFactor::Dst);
        assert_eq!(blend.color.dst_factor, BlendFactor::Src);
        assert_eq!(blend.color.operation, BlendOperation::Add);
        assert_eq!(blend.alpha, BlendState::ALPHA_BLENDING.alpha);
        assert_eq!(mod2x_blend(None).alpha, BlendComponent::OVER);
    }
}
