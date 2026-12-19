//! The lightmap atlas pages and their light styles. The first frame composes every page holding
//! faces lit by a style other than 0 (a named light's TurnOn/TurnOff, SDK lights.cpp; an
//! animated pattern) from their baked style samples. After that only the faces whose styles
//! changed value are composed, and the render world writes their rectangles into the uploaded
//! pages, so a style animating at 10 Hz costs its own faces, not whole 1024 x 1024 pages.
//! Nothing runs while the values stay the same.
use bevy::asset::{AssetId, RenderAssetUsages};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::prelude::{App, Assets, Handle, Image, Local, Plugin, Res, ResMut, Resource};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    Extent3d, Origin3d, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect,
    TextureDimension, TextureFormat,
};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use std::collections::BTreeSet;
use std::sync::Arc;

/// RGBA16F.
const TEXEL_BYTES: u32 = 8;

/// The map's atlas pages, the style generation last composed into them and the style values
/// they hold.
#[derive(Resource, Default)]
pub struct LightmapPages {
    handles: Vec<Handle<Image>>,
    bump_handles: Vec<Option<Handle<Image>>>,
    bump_fallback: Handle<Image>,
    applied: Option<u64>,
    values: Vec<f32>,
}

/// One face rectangle (with its border) to write into an uploaded page.
struct FaceWrite {
    page: AssetId<Image>,
    layer: u32,
    origin: (u32, u32),
    size: (u32, u32),
    bytes: Vec<u8>,
}

/// The latest face writes, extracted to the render world; `serial` tells new ones apart.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub struct LightmapWrites {
    serial: u64,
    faces: Arc<Vec<FaceWrite>>,
}

fn bytes(rgba: &[u16]) -> Vec<u8> {
    packed_layers([rgba])
}

// Keep the exact word count through collection, including the three directional
// layers. Flattening the byte pairs reuses the allocation on every platform.
fn packed_layers<const N: usize>(layers: [&[u16]; N]) -> Vec<u8> {
    let mut pairs = Vec::with_capacity(layers.iter().map(|layer| layer.len()).sum());
    for layer in layers {
        pairs.extend(layer.iter().copied().map(u16::to_le_bytes));
    }
    pairs.into_flattened()
}

fn image(lightmap: &modkit_core::Lightmap) -> Image {
    Image::new(
        Extent3d {
            width: lightmap.width.into(),
            height: lightmap.height.into(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes(&lightmap.rgba),
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn bump_image(width: u16, height: u16, bump: &[Vec<u16>; 3]) -> Image {
    let data = packed_layers(bump.each_ref().map(Vec::as_slice));
    Image::new(
        Extent3d {
            width: width.into(),
            height: height.into(),
            depth_or_array_layers: 3,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Uploads the map's baked pages; styled faces are composed on the first frame.
pub(super) fn upload(world: &modkit_core::World, images: &mut Assets<Image>) -> LightmapPages {
    LightmapPages {
        handles: world
            .lightmaps
            .iter()
            .map(|lm| images.add(image(lm)))
            .collect(),
        bump_handles: world
            .lightmaps
            .iter()
            .map(|lm| {
                lm.bump
                    .as_deref()
                    .map(|bump| images.add(bump_image(lm.width, lm.height, bump)))
            })
            .collect(),
        bump_fallback: crate::rendering::material::fallback_bump_array(images),
        applied: None,
        values: Vec::new(),
    }
}

impl LightmapPages {
    /// Uploads pages the running map got, numbered after the ones it has.
    pub(crate) fn append(&mut self, new: &[modkit_core::Lightmap], images: &mut Assets<Image>) {
        for page in new {
            self.handles.push(images.add(image(page)));
            let bump = page.bump.as_deref();
            let bump = bump.map(|b| images.add(bump_image(page.width, page.height, b)));
            self.bump_handles.push(bump);
        }
    }

    /// Lets go of pages no face shows; their numbers stay taken.
    pub(crate) fn forget(&mut self, pages: &[usize]) {
        for &page in pages {
            self.handles[page] = Handle::default();
            self.bump_handles[page] = None;
        }
    }

    pub(super) fn handles(&self) -> &[Handle<Image>] {
        &self.handles
    }

    pub(super) fn bump_handles(&self) -> &[Option<Handle<Image>>] {
        &self.bump_handles
    }

    pub(super) fn bump_fallback(&self) -> &Handle<Image> {
        &self.bump_fallback
    }
}

/// Recomposes the styled faces when the scene's light styles changed since the last frame:
/// whole pages the first time, then the changed faces' rectangles.
pub fn apply_lightstyles(
    game: Res<crate::gameplay::Gameplay>,
    pages: Option<ResMut<LightmapPages>>,
    mut images: ResMut<Assets<Image>>,
    writes: Option<ResMut<LightmapWrites>>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    let Some(mut pages) = pages else {
        return;
    };
    let styles = &game.scene.lightstyles;
    let world = &game.world;
    if pages.applied == Some(styles.generation()) || pages.handles.is_empty() {
        return;
    }
    let _timing = crate::performance::scope(performance.as_deref(), "light styles");
    // Without the render-world writer (headless apps) every change recomposes whole pages.
    let partial = writes.filter(|_| pages.applied.is_some());
    pages.applied = Some(styles.generation());
    let values: Vec<f32> = (0..=u8::MAX).map(|s| styles.value(s)).collect();
    let changed =
        |style: u8| pages.values.get(usize::from(style)) != Some(&values[usize::from(style)]);
    if let Some(mut writes) = partial {
        let mut faces = Vec::new();
        for f in world.lightmap_styles.iter() {
            let bump_changed = f
                .bump_styles
                .as_ref()
                .is_some_and(|layers| layers.iter().flatten().any(|(s, _)| changed(*s)));
            if !f.styles.iter().any(|(s, _)| changed(*s)) && !bump_changed {
                continue;
            }
            let Some(page_handle) = pages.handles.get(f.page) else {
                continue;
            };
            let origin = (f.x as u32 - 1, f.y as u32 - 1);
            let size = (f.width as u32 + 2, f.height as u32 + 2);
            faces.push(FaceWrite {
                page: page_handle.id(),
                layer: 0,
                origin,
                size,
                bytes: bytes(&source_assets::lighting::compose_face(f, |s| {
                    styles.value(s)
                })),
            });
            if let Some(Some(bump_handle)) = pages.bump_handles.get(f.page) {
                for layer in 0..3 {
                    if let Some(layer_texels) =
                        source_assets::lighting::compose_face_bump(f, layer, |s| styles.value(s))
                    {
                        faces.push(FaceWrite {
                            page: bump_handle.id(),
                            layer: layer as u32,
                            origin,
                            size,
                            bytes: bytes(&layer_texels),
                        });
                    }
                }
            }
        }
        if !faces.is_empty() {
            writes.serial += 1;
            writes.faces = Arc::new(faces);
        }
    } else {
        let touched: BTreeSet<usize> = world.lightmap_styles.iter().map(|f| f.page).collect();
        for page in touched {
            let (Some(base), Some(handle)) = (world.lightmaps.get(page), pages.handles.get(page))
            else {
                continue;
            };
            let mut lightmap = base.clone();
            source_assets::lighting::compose_styles(
                &mut lightmap,
                page,
                &world.lightmap_styles,
                |s| styles.value(s),
            );
            let _ = images.insert(handle, image(&lightmap));
            if let (Some(Some(bump_handle)), Some(bump)) =
                (pages.bump_handles.get(page), lightmap.bump.as_deref())
            {
                let _ = images.insert(
                    bump_handle,
                    bump_image(lightmap.width, lightmap.height, bump),
                );
            }
        }
    }
    pages.values = values;
}

/// Writes the newest face rectangles into the uploaded pages (render world, after the image
/// assets are prepared).
fn write_faces(
    writes: Res<LightmapWrites>,
    mut written: Local<u64>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
) {
    if writes.serial == *written {
        return;
    }
    *written = writes.serial;
    for face in writes.faces.iter() {
        let Some(page) = images.get(face.page) else {
            continue;
        };
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &page.texture,
                mip_level: 0,
                origin: Origin3d {
                    x: face.origin.0,
                    y: face.origin.1,
                    z: face.layer,
                },
                aspect: TextureAspect::All,
            },
            &face.bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(face.size.0 * TEXEL_BYTES),
                rows_per_image: None,
            },
            Extent3d {
                width: face.size.0,
                height: face.size.1,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// The face writes' resource, its extraction and the render-world writer.
pub struct LightmapWritesPlugin;
impl Plugin for LightmapWritesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightmapWrites>()
            .add_plugins(ExtractResourcePlugin::<LightmapWrites>::default());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, write_faces.in_set(RenderSystems::PrepareResources));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Lightmap, World};

    #[test]
    fn lightmap_upload_preserves_half_bits_and_direction_order() {
        let words: Vec<_> = (0..=u16::MAX).collect();
        let expected: Vec<_> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(bytes(&words), expected);
        assert!(bytes(&[]).is_empty());
        let layers = [vec![0x1234; 4], vec![0x5678; 4], vec![0x9abc; 4]];
        let image = bump_image(1, 1, &layers);
        let expected = [[0x34, 0x12], [0x78, 0x56], [0xbc, 0x9a]]
            .map(|pair| pair.repeat(4))
            .concat();
        assert_eq!(image.data.unwrap(), expected);
    }

    #[test]
    fn upload_builds_array_texture_only_for_bumped_pages() {
        let mut world = World::default();
        world.lightmaps.push(Lightmap {
            width: 2,
            height: 2,
            rgba: vec![0x3c00; 2 * 2 * 4],
            bump: None,
        });
        world.lightmaps.push(Lightmap {
            width: 2,
            height: 2,
            rgba: vec![0x3c00; 2 * 2 * 4],
            bump: Some(Box::new([
                vec![0x3c00; 2 * 2 * 4],
                vec![0x3c00; 2 * 2 * 4],
                vec![0x3c00; 2 * 2 * 4],
            ])),
        });
        let mut images = Assets::<Image>::default();
        let pages = upload(&world, &mut images);
        assert_eq!(pages.handles().len(), 2);
        assert!(pages.bump_handles()[0].is_none());
        let bumped = pages.bump_handles()[1].as_ref().expect("bumped array");
        let img = images.get(bumped).unwrap();
        assert_eq!(img.texture_descriptor.size.depth_or_array_layers, 3);
        let fallback = images.get(pages.bump_fallback()).unwrap();
        assert_eq!(fallback.texture_descriptor.size.depth_or_array_layers, 3);
    }
}
