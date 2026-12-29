//! The material of one map draw from the map's uploaded textures, for the install and for draws
//! a live edit adds.

use super::{
    ModelLighting, SourceMaterial,
    material::{self, UploadedTextures, make_material},
};
use crate::assets::MaterialData;
use bevy::{
    asset::Handle,
    math::{Vec3, Vec4},
    prelude::Image,
};

/// The uploaded images a map draw's material binds, at install or for a live edit.
pub(super) struct DrawImages<'a> {
    pub uploaded: &'a UploadedTextures,
    pub lightmaps: &'a [Handle<Image>],
    pub bump_lightmaps: &'a [Option<Handle<Image>>],
    pub bump_fallback: &'a Handle<Image>,
    pub white: &'a Handle<Image>,
    pub black_cube: &'a Handle<Image>,
    pub flashlight: &'a Handle<Image>,
    pub missing: &'a Handle<Image>,
    pub plain_materials: bool,
    pub cubemaps: &'a super::cubemaps::ModelCubemaps,
}

impl SourceMaterial {
    /// Static props with this material add the lamps that their vertices name to their light.
    pub(super) fn take_prop_lamps(&mut self) {
        self.lighting.params.z = 1.;
    }
}

pub(super) fn build_draw_material(
    cx: &DrawImages<'_>,
    name: &str,
    definition: &MaterialData,
    lm: Option<usize>,
    modulation: Vec4,
    (lit, reflects, static_cubemap, is_model): (bool, bool, Option<usize>, bool),
    reflections: &super::cubemaps::Envmaps<'_>,
) -> SourceMaterial {
    let mut material = make_material(
        definition,
        cx.uploaded.bases.get(name).unwrap_or(cx.missing).clone(),
        lm.and_then(|index| cx.lightmaps.get(index))
            .unwrap_or(cx.white)
            .clone(),
        (cx.uploaded.irises.get(name))
            .or_else(|| cx.uploaded.overlays.get(name))
            .or_else(|| cx.uploaded.seconds.get(name))
            .cloned(),
        (cx.white, cx.black_cube, cx.flashlight),
    );
    if let Some((base, second)) = cx.uploaded.two_textures.get(name) {
        bind_two_textures(&mut material, definition, (base, second), modulation);
    } else {
        material::apply_entity_modulation(&mut material, modulation);
    }
    if cx.uploaded.seconds.contains_key(name)
        && !definition.camera
        && definition.two_texture.is_none()
    {
        material.parameters.w = material::BLEND_SECOND_BASE;
        if let (Some(first), Some(second)) = (
            cx.uploaded.envmap_masks.get(name),
            cx.uploaded.bumps2.get(name),
        ) {
            material.envmap_mask = first.clone();
            material.bump2 = second.clone();
            material.aux_params.y = if definition.terrain_ssbump { 2. } else { 1. };
        }
    }
    reflections.bind(&mut material, name, reflects || static_cubemap.is_some());
    if let Some((_, cube)) = static_cubemap.and_then(|idx| cx.cubemaps.0.get(idx)) {
        material.envmap = cube.clone();
        material.envmap_tint.w = 1.;
    }
    material.lightmap_bump = cx.bump_fallback.clone();
    if lit {
        material::bind_lit_textures(
            &mut material,
            definition,
            cx.uploaded.envmap_masks.get(name),
            cx.uploaded.phong_exponents.get(name),
            cx.plain_materials,
        );
    } else if let Some(mask) = cx
        .uploaded
        .envmap_masks
        .get(name)
        .filter(|_| !is_model && definition.diffuse_bump && !cx.plain_materials)
    {
        material.envmap_mask = mask.clone();
        material.aux_params.z = if definition.ssbump { 2. } else { 1. };
        if let Some(Some(bump_page)) = (!definition.unlit)
            .then(|| lm.and_then(|index| cx.bump_lightmaps.get(index)))
            .flatten()
        {
            material.lightmap_bump = bump_page.clone();
            material.lighting.params.y = 1.;
        }
    }
    material::bind_aux(
        &mut material,
        definition,
        cx.uploaded.auxes.get(name),
        cx.white,
    );
    material::bind_detail(
        &mut material,
        definition,
        cx.uploaded.details.get(name),
        cx.plain_materials,
    );
    if lit {
        material.lighting = ModelLighting::fallback(definition.half_lambert);
    }
    material
}

/// UnlitTwoTexture shows the first frames until its proxies run; its tint is linear.
pub(super) fn bind_two_textures(
    material: &mut SourceMaterial,
    definition: &MaterialData,
    (base, second): (&[Handle<Image>], &[Handle<Image>]),
    modulation: Vec4,
) {
    material.base = base[0].clone();
    material.iris = second[0].clone();
    material.tint = Vec3::from_array(std::array::from_fn(|i| {
        crate::monitors::linear_modulation(definition.tint[i] * modulation[i])
    }))
    .extend(1.);
}
