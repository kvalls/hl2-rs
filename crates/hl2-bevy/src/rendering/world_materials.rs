//! The map's uploaded material textures, kept after the install so a live edit can draw a map
//! face with any of its materials, or with one loaded later, as the install would.

use super::{
    MaterialData, ModelCache, SourceMaterial,
    cubemaps::{Envmaps, ModelCubemaps},
    draw_material::{DrawImages, build_draw_material},
    lightstyles::LightmapPages,
    map_draw::TwoTextures,
    material::{self, UploadedTextures},
};
use bevy::prelude::{Assets, Handle, Image, Resource, Vec4};
use std::collections::BTreeMap;

/// Texture handles by material name (by path they are in `ModelCache::textures`), and how the
/// map's textures were uploaded.
#[derive(Resource)]
pub(crate) struct WorldMaterials {
    uploaded: UploadedTextures,
    camera_target: Handle<Image>,
    sampling: (hl2_ui::config::Filtering, bool),
}

impl WorldMaterials {
    pub(super) fn new(
        uploaded: UploadedTextures,
        camera_target: &Handle<Image>,
        sampling: (hl2_ui::config::Filtering, bool),
    ) -> Self {
        Self {
            uploaded,
            camera_target: camera_target.clone(),
            sampling,
        }
    }

    /// Uploads materials loaded after the map: the textures not on the GPU yet, then the
    /// definitions without their pixels, for map faces and models alike.
    pub(crate) fn add(
        &mut self,
        cache: &mut ModelCache,
        images: &mut Assets<Image>,
        mut loaded: BTreeMap<String, MaterialData>,
    ) {
        let (filtering, nearest) = self.sampling;
        let known = std::mem::take(&mut cache.textures);
        let fallbacks = (&self.camera_target, &cache.missing);
        let mut late = material::upload_textures(&mut loaded, known, images, fallbacks, filtering);
        cache.textures = std::mem::take(&mut late.handles);
        for (all, new) in self
            .uploaded
            .by_material()
            .into_iter()
            .zip(late.by_material())
        {
            material::unfilter(images, new.values(), nearest);
            all.append(new);
        }
        self.uploaded.two_textures.append(&mut late.two_textures);
        for (name, material) in loaded {
            cache.define(name, material);
        }
    }

    /// The material of a map face that shows `name` under a lightmap page.
    pub(super) fn world_material(
        &self,
        cache: &ModelCache,
        pages: &LightmapPages,
        (name, definition): (&str, &MaterialData),
        lightmap: Option<usize>,
    ) -> SourceMaterial {
        let plain = (&ModelCubemaps::default(), None);
        self.material(cache, pages, (name, definition), (lightmap, plain))
    }

    /// The material of faces that reflect a cubemap sample: a static prop's, or a map face's
    /// under its lightmap page.
    pub(super) fn reflecting_material(
        &self,
        cache: &ModelCache,
        pages: &LightmapPages,
        shown: (&str, &MaterialData),
        (lightmap, cubemaps, sample): (Option<usize>, &ModelCubemaps, usize),
    ) -> SourceMaterial {
        self.material(cache, pages, shown, (lightmap, (cubemaps, Some(sample))))
    }

    fn material(
        &self,
        cache: &ModelCache,
        pages: &LightmapPages,
        (name, definition): (&str, &MaterialData),
        (lightmap, (cubemaps, sample)): (Option<usize>, (&ModelCubemaps, Option<usize>)),
    ) -> SourceMaterial {
        let images = DrawImages {
            uploaded: &self.uploaded,
            lightmaps: pages.handles(),
            bump_lightmaps: pages.bump_handles(),
            bump_fallback: pages.bump_fallback(),
            white: &cache.white,
            black_cube: &cache.black_cube,
            flashlight: &cache.flashlight,
            missing: &cache.missing,
            plain_materials: cache.plain,
            cubemaps,
        };
        let reflections = Envmaps {
            world: &self.uploaded.envmaps,
            masks: &self.uploaded.envmap_masks,
            plain: cache.plain,
        };
        let map_face = (false, false, sample, false);
        let white = Vec4::ONE;
        build_draw_material(
            &images,
            name,
            definition,
            lightmap,
            white,
            map_face,
            &reflections,
        )
    }

    pub(super) fn two_textures(&self) -> &TwoTextures {
        &self.uploaded.two_textures
    }
}
