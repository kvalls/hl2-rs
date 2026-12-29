//! The GPU textures and material definitions of the loaded map, kept for models drawn after the
//! map load.

use super::{
    MaterialData,
    cubemaps::cube_key,
    material::{cube_image_filtered, gpu_image_filtered},
};
use crate::assets::envmap_select::{set_strength, strength_of};
use bevy::{
    asset::{Assets, Handle},
    ecs::resource::Resource,
    image::Image,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The loaded map's GPU textures and material definitions, kept for models drawn after
/// the map load (DESIGN 14r part B): texture handles by VTF path (shared with the map's
/// draws) and definitions without their decoded pixels.
#[derive(Resource, Default)]
pub struct ModelCache {
    pub textures: BTreeMap<String, Handle<Image>>,
    pub definitions: BTreeMap<String, MaterialData>,
    pub white: Handle<Image>,
    pub black_cube: Handle<Image>,
    pub flashlight: Handle<Image>,
    pub missing: Handle<Image>,
    pub white_bump_array: Handle<Image>,
    /// Plain materials (a video option): no reflections, as for the map's own draws.
    pub plain: bool,
    /// How strongly the map has materials reflect (`World::reflections`).
    pub reflections: BTreeMap<String, f32>,
    /// The map's face models by asset key: runtime faces split by their flexes too.
    pub faces: BTreeMap<String, std::sync::Arc<source_assets::flexes::FaceModel>>,
}
/// The frames of an UnlitTwoTexture material's first and second texture.
type TwoTextures = (Vec<Handle<Image>>, Vec<Handle<Image>>);

impl ModelCache {
    /// The frames of both textures of an UnlitTwoTexture material.
    pub(crate) fn two_textures(&self, definition: &MaterialData) -> Option<TwoTextures> {
        let textures = definition.two_texture.as_ref()?;
        let frames = |path: &str| -> Vec<_> {
            (0..)
                .map_while(|i| {
                    self.textures
                        .get(&super::material::frame_key(path, i))
                        .cloned()
                })
                .collect()
        };
        let base = frames(definition.base_path.as_deref()?);
        let second = frames(&textures.second_path);
        (!base.is_empty() && !second.is_empty()).then_some((base, second))
    }

    /// Upload a late-loaded model's materials: textures not on the GPU yet, then the
    /// definitions without pixels.
    pub fn add_materials(
        &mut self,
        images: &mut Assets<Image>,
        loaded: BTreeMap<String, MaterialData>,
    ) {
        self.add_materials_filtered(images, loaded, hl2_ui::config::Filtering::Trilinear);
    }

    pub fn add_materials_filtered(
        &mut self,
        images: &mut Assets<Image>,
        loaded: BTreeMap<String, MaterialData>,
        filtering: hl2_ui::config::Filtering,
    ) {
        for (name, mut material) in loaded {
            if let Some((path, cube)) = material.envmap_path.as_deref().zip(material.envmap.take())
            {
                (self.textures.entry(cube_key(path)))
                    .or_insert_with(|| images.add(cube_image_filtered(&cube, filtering)));
            }
            let mut upload = |image: Option<std::sync::Arc<source_assets::vtf::GpuImage>>,
                              path: &str,
                              repeat: bool,
                              srgb: bool| {
                let Some(image) = image else {
                    return;
                };
                if self.textures.contains_key(path) {
                    return;
                }
                let owned = std::sync::Arc::try_unwrap(image).unwrap_or_else(|a| (*a).clone());
                self.textures.insert(
                    path.to_owned(),
                    images.add(gpu_image_filtered(owned, repeat, srgb, filtering)),
                );
            };
            if let Some((key, srgb)) = material.base_key() {
                upload(material.base.take(), &key, true, srgb);
                for (frame_key, frame) in
                    crate::assets::flipbook::Flipbook::take_frames(&mut material)
                {
                    upload(Some(frame), &frame_key, true, srgb);
                }
            }
            if let Some(key) = material.iris_key() {
                upload(material.iris.take(), &key, false, true);
            }
            // The mask uses the base UVs, so it repeats as the base does.
            if let Some(p) = material.envmap_mask_path.as_deref() {
                upload(material.envmap_mask.take(), p, true, false);
            }
            if let Some(p) = material.aux_path.as_deref() {
                upload(material.aux.take(), p, true, false);
            }
            let phong_path = material
                .phong
                .as_ref()
                .and_then(|p| p.exponent_texture_path.clone());
            if let Some(p) = phong_path {
                upload(
                    material
                        .phong
                        .as_mut()
                        .and_then(|x| x.exponent_texture.take()),
                    &p,
                    true,
                    false,
                );
            }
            if let Some(d) = &mut material.detail {
                let key = d.gpu_key();
                upload(d.texture.take(), &key, true, d.srgb);
            }
            self.define(name, material);
        }
    }

    /// Keeps a material that came after the map, without its pixels and reflecting as the map
    /// sets it. One that is there already stays.
    pub(crate) fn define(&mut self, name: String, mut material: MaterialData) {
        if self.definitions.contains_key(&name) {
            return;
        }
        strip_pixels(&mut material);
        if let Some(strength) = strength_of(&self.reflections, &name) {
            set_strength(&mut material, strength);
        }
        self.definitions.insert(name, material);
    }

    /// Insert images and stripped definitions already built on a background worker.
    pub fn add_prebuilt_materials(
        &mut self,
        images: &mut Assets<Image>,
        prebuilt_images: Vec<(String, Image)>,
        definitions: BTreeMap<String, MaterialData>,
    ) {
        for (path, image) in prebuilt_images {
            self.textures
                .entry(path)
                .or_insert_with(|| images.add(image));
        }
        for (name, material) in definitions {
            self.define(name, material);
        }
    }
}
impl ModelCache {
    /// A definition's base texture, once it is on the GPU.
    pub fn base_texture(&self, definition: &MaterialData) -> Option<&Handle<Image>> {
        self.textures.get(&definition.base_key()?.0)
    }
    /// A late model's light state. It reflects the sample near it when the map's own draws
    /// would: an `env_cubemap` material whose mask, when it names one, is on the GPU, since a
    /// reflection without its mask is far too strong.
    pub(super) fn model_lit(
        &self,
        id: usize,
        instance: &modkit_core::ModelInstance,
        definition: &MaterialData,
    ) -> super::lighting::ModelLit {
        let lit = super::lighting::ModelLit::new(
            Some(id),
            instance.asset_key(),
            instance.scale,
            definition.half_lambert,
        );
        lit.reflecting(self.reflects(definition))
    }
    /// The cube a material names, once it is on the GPU.
    pub(super) fn own_cube(&self, definition: &MaterialData) -> Option<&Handle<Image>> {
        let path = definition.envmap_path.as_deref().filter(|_| !self.plain)?;
        self.textures.get(&cube_key(path))
    }
    /// Whether a late model's material reflects its sample.
    pub(crate) fn reflects(&self, definition: &MaterialData) -> bool {
        let mask = definition.envmap_mask_path.as_ref();
        definition.model_envmap && !self.plain && mask.is_none_or(|p| self.textures.contains_key(p))
    }
}

/// Convert a batch of worker-loaded materials into ready-to-insert Bevy `Image`s and stripped
/// `MaterialData` definitions off the main thread.
pub(crate) fn prebuild_materials(
    loaded: BTreeMap<String, MaterialData>,
    known_textures: &BTreeSet<String>,
    filtering: hl2_ui::config::Filtering,
) -> (Vec<(String, Image)>, BTreeMap<String, MaterialData>) {
    let mut seen = known_textures.clone();
    let mut images = Vec::new();
    let mut definitions = BTreeMap::new();
    for (name, mut material) in loaded {
        if let Some((path, cube)) = material.envmap_path.as_deref().zip(material.envmap.take())
            && seen.insert(cube_key(path))
        {
            images.push((cube_key(path), cube_image_filtered(&cube, filtering)));
        }
        let mut convert = |image: Option<Arc<source_assets::vtf::GpuImage>>,
                           path: Option<&str>,
                           repeat: bool,
                           srgb: bool| {
            let (Some(image), Some(path)) = (image, path) else {
                return;
            };
            if !seen.insert(path.to_owned()) {
                return;
            }
            let owned = Arc::try_unwrap(image).unwrap_or_else(|a| (*a).clone());
            images.push((
                path.to_owned(),
                gpu_image_filtered(owned, repeat, srgb, filtering),
            ));
        };
        if let Some((key, srgb)) = material.base_key() {
            convert(material.base.take(), Some(&key), true, srgb);
            for (frame_key, frame) in crate::assets::flipbook::Flipbook::take_frames(&mut material)
            {
                convert(Some(frame), Some(&frame_key), true, srgb);
            }
        }
        if let Some(key) = material.iris_key() {
            convert(material.iris.take(), Some(&key), false, true);
        }
        convert(
            material.envmap_mask.take(),
            material.envmap_mask_path.as_deref(),
            true,
            false,
        );
        convert(
            material.aux.take(),
            material.aux_path.as_deref(),
            true,
            false,
        );
        let phong_path = material
            .phong
            .as_ref()
            .and_then(|p| p.exponent_texture_path.clone());
        convert(
            material
                .phong
                .as_mut()
                .and_then(|x| x.exponent_texture.take()),
            phong_path.as_deref(),
            true,
            false,
        );
        if let Some(d) = &mut material.detail {
            let key = d.gpu_key();
            convert(d.texture.take(), Some(&key), true, d.srgb);
        }
        strip_pixels(&mut material);
        definitions.insert(name, material);
    }
    (images, definitions)
}

/// A material definition without decoded images (their GPU copies stay in ModelCache).
pub(super) fn strip_pixels(material: &mut MaterialData) {
    material.base = None;
    material.base2 = None;
    material.iris = None;
    material.camera_overlay = None;
    material.envmap = None;
    material.envmap_mask = None;
    material.aux = None;
    if let Some(textures) = &mut material.two_texture {
        textures.base_frames = Arc::default();
        textures.second_frames = Arc::default();
    }
    if let Some(flipbook) = &mut material.flipbook {
        flipbook.frames = None;
    }
    if let Some(d) = &mut material.detail {
        d.texture = None;
    }
    if let Some(p) = &mut material.phong {
        p.exponent_texture = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_model_reflects_with_its_mask_on_the_gpu_and_never_with_plain_materials() {
        let mut cache = ModelCache::default();
        let mut definition = MaterialData {
            model_envmap: true,
            ..Default::default()
        };
        assert!(cache.reflects(&definition), "no mask named: full strength");
        definition.envmap_mask_path = Some("materials/models/m_mask.vtf".into());
        assert!(!cache.reflects(&definition), "a mask not uploaded yet");
        let path = "materials/models/m_mask.vtf".to_owned();
        cache.textures.insert(path, Handle::default());
        assert!(cache.reflects(&definition));
        cache.plain = true;
        assert!(!cache.reflects(&definition));
        cache.plain = false;
        definition.model_envmap = false;
        assert!(!cache.reflects(&definition));
    }

    /// A luggage rack set down in play shines like those of the map.
    #[test]
    fn a_late_model_reflects_the_cube_it_names() {
        let rack = MaterialData {
            envmap_path: Some("train.hdr.vtf".into()),
            envmap: Some(Arc::new(source_assets::vtf::Cube {
                size: 1,
                hdr: false,
                faces: std::array::from_fn(|_| vec![255; 4]),
                mips: Vec::new(),
            })),
            envmap_mask_path: Some("rack_mask.vtf".into()),
            ..Default::default()
        };
        let loaded = || BTreeMap::from([("rack".to_owned(), rack.clone())]);
        let filtering = hl2_ui::config::Filtering::Trilinear;
        let (built, definitions) = prebuild_materials(loaded(), &BTreeSet::new(), filtering);
        assert_eq!(built.len(), 1);
        let known = BTreeSet::from([built[0].0.clone()]);
        let again = prebuild_materials(loaded(), &known, filtering).0;
        assert!(again.is_empty(), "on the GPU already");
        let mut images = Assets::<Image>::default();
        let [mut prebuilt, mut added] = [ModelCache::default(), ModelCache::default()];
        prebuilt.add_prebuilt_materials(&mut images, built, definitions);
        added.add_materials(&mut images, loaded());
        for cache in [&mut prebuilt, &mut added] {
            let mask = images.add(Image::default());
            cache.textures.insert("rack_mask.vtf".into(), mask.clone());
            let draw = |cache: &ModelCache| {
                let one = bevy::math::Vec4::ONE;
                super::super::runtime::draw_material(cache, &cache.definitions["rack"], true, one)
            };
            let drawn = draw(cache);
            assert_eq!(drawn.envmap, cache.textures["train.hdr.vtf#cube"]);
            assert_eq!((drawn.envmap_mask, drawn.envmap_tint.w), (mask, 1.));
            cache.plain = true;
            assert_eq!(draw(cache).envmap_tint.w, 0., "plain materials");
        }
    }

    /// Models name their materials in the case of their files, a map in lower case; what comes
    /// after the map reflects as the map says too.
    #[test]
    fn a_late_material_takes_the_strength_its_map_sets_whatever_its_case() {
        let mut cache = ModelCache {
            reflections: [("models/items/tin".to_owned(), 3.)].into(),
            ..Default::default()
        };
        cache.define("models/Items/Tin".into(), MaterialData::default());
        cache.define("models/Items/Can".into(), MaterialData::default());
        let [tin, can] = ["Tin", "Can"].map(|n| &cache.definitions[&format!("models/Items/{n}")]);
        assert_eq!((tin.envmap_tint, tin.model_envmap), ([3.; 3], true));
        assert_eq!((can.envmap_tint, can.model_envmap), ([1.; 3], false));
        cache.define("models/Items/Tin".into(), MaterialData::default());
        let tin = &cache.definitions["models/Items/Tin"];
        assert_eq!(tin.envmap_tint, [3.; 3], "set once");
    }

    /// A shield fence whose skin changes in play is drawn again from the uploaded textures: its
    /// glow keeps both of them, and its proxies.
    #[test]
    fn a_two_texture_material_drawn_in_play_shows_its_frames() {
        let mut images = Assets::<Image>::default();
        let mut cache = ModelCache::default();
        let mut definition = MaterialData {
            base_path: Some("glow.vtf".into()),
            two_texture: Some(crate::assets::TwoTexture {
                second_path: "glow2.vtf".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        strip_pixels(&mut definition);
        assert!(cache.two_textures(&definition).is_none(), "not uploaded");
        let [first, next, second] = std::array::from_fn(|_| images.add(Image::default()));
        for (path, i, image) in [("glow.vtf", 0, &first), ("glow.vtf", 1, &next)]
            .into_iter()
            .chain([("glow2.vtf", 0, &second)])
        {
            let key = crate::rendering::material::frame_key(path, i);
            cache.textures.insert(key, image.clone());
        }
        let (base, over) = cache.two_textures(&definition).unwrap();
        assert_eq!((base.len(), over.len()), (2, 1));
        let one = bevy::math::Vec4::ONE;
        let drawn = crate::rendering::runtime::draw_material(&cache, &definition, false, one);
        assert_eq!((drawn.base, drawn.iris), (first, second));
        definition.two_texture = None;
        assert!(cache.two_textures(&definition).is_none());
    }
}
