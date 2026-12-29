//! GPU texture upload for a map's loaded materials: deduplicating sRGB color textures and linear
//! data masks by key, draining `GpuImage`s without cloning when uniquely owned, and uploading
//! two-texture flipbooks and cubemaps.
use super::{MaterialData, cube_image_filtered, gpu_image_filtered, mip_image_filtered, unfilter};
use bevy::{
    asset::{Assets, Handle},
    image::Image,
};
use std::collections::BTreeMap;

/// A texture's GPU image, uploaded once per texture path; bases repeat, the iris does not.
pub(super) fn texture_handle(
    handles: &mut BTreeMap<String, Handle<Image>>,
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
    handles: &mut BTreeMap<String, Handle<Image>>,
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
pub(in crate::rendering) struct UploadedTextures {
    pub handles: BTreeMap<String, Handle<Image>>,
    pub bases: BTreeMap<String, Handle<Image>>,
    pub seconds: BTreeMap<String, Handle<Image>>,
    pub irises: BTreeMap<String, Handle<Image>>,
    pub overlays: BTreeMap<String, Handle<Image>>,
    pub two_textures: crate::rendering::map_draw::TwoTextures,
    pub envmaps: BTreeMap<String, Handle<Image>>,
    pub envmap_masks: BTreeMap<String, Handle<Image>>,
    pub auxes: BTreeMap<String, Handle<Image>>,
    pub bumps2: BTreeMap<String, Handle<Image>>,
    pub details: BTreeMap<String, Handle<Image>>,
    pub phong_exponents: BTreeMap<String, Handle<Image>>,
}

impl UploadedTextures {
    /// The maps from a material name to one of its textures, in a fixed order.
    pub(in crate::rendering) fn by_material(
        &mut self,
    ) -> [&mut BTreeMap<String, Handle<Image>>; 10] {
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
    BTreeMap<String, (std::sync::Arc<source_assets::vtf::GpuImage>, bool, bool)>;

#[derive(Default)]
struct DrainedSlots {
    pending: PendingGpuImages,
    bases: BTreeMap<String, Handle<Image>>,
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
    materials: &mut BTreeMap<String, MaterialData>,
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
        } else if let (Some(arc), Some((key, srgb))) = (material.base.take(), material.base_key()) {
            queue(&key, arc, true, srgb);
            slots.base_keys.push((name.clone(), key));
            // Flipbook frames upload as the base does, beside it.
            for (frame_key, frame) in crate::assets::flipbook::Flipbook::take_frames(material) {
                queue(&frame_key, frame, true, srgb);
            }
        } else {
            slots.bases.insert(name.clone(), missing.clone());
        }
        if let Some((path, arc)) = material.base2.take() {
            let key = crate::assets::color_key(&path, true);
            queue(&key, arc, true, true);
            slots.second_keys.push((name.clone(), key));
        }
        if let (Some(arc), Some(key)) = (material.iris.take(), material.iris_key()) {
            queue(&key, arc, false, true);
            slots.iris_keys.push((name.clone(), key));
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

pub(in crate::rendering) fn upload_map_textures(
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
pub(in crate::rendering) fn upload_textures(
    materials: &mut BTreeMap<String, MaterialData>,
    mut handles: BTreeMap<String, Handle<Image>>,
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
    let resolve = |keys: Vec<(String, String)>| -> BTreeMap<String, Handle<Image>> {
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

/// The name of a frame of a two-texture material among the uploaded textures.
pub(in crate::rendering) fn frame_key(path: &str, frame: usize) -> String {
    format!("{path}#frame{frame}#mips#srgb")
}

fn upload_two_textures(
    materials: &BTreeMap<String, MaterialData>,
    handles: &mut BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    filtering: hl2_ui::config::Filtering,
) -> crate::rendering::map_draw::TwoTextures {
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
                            .entry(frame_key(path, i))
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
    materials: &BTreeMap<String, MaterialData>,
    handles: &mut BTreeMap<String, Handle<Image>>,
    images: &mut Assets<Image>,
    filtering: hl2_ui::config::Filtering,
) -> BTreeMap<String, Handle<Image>> {
    materials
        .iter()
        .filter_map(|(name, m)| {
            let (cube, path) = m.envmap.as_ref().zip(m.envmap_path.as_ref())?;
            let handle = handles
                .entry(crate::rendering::cubemaps::cube_key(path))
                .or_insert_with(|| images.add(cube_image_filtered(cube, filtering)))
                .clone();
            Some((name.clone(), handle))
        })
        .collect()
}
