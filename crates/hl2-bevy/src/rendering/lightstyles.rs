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
use hl2_simulation::lightstyles::LightStyles;
use modkit_core::World;
use source_assets::lighting::{compose_face, compose_face_bump, compose_styles};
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
    /// Pages that came after the first frame and are not composed yet.
    fresh: BTreeSet<usize>,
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
        fresh: BTreeSet::new(),
    }
}

impl LightmapPages {
    /// Uploads pages the running map got, numbered after the ones it has; their styled faces are
    /// composed in the same frame.
    pub(crate) fn append(&mut self, new: &[modkit_core::Lightmap], images: &mut Assets<Image>) {
        for page in new {
            self.fresh.insert(self.handles.len());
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
/// whole pages the first time, then the changed faces' rectangles. Pages that came since are
/// composed whole, before anything shows them.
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
    let stay = pages.applied == Some(styles.generation());
    if stay && pages.fresh.is_empty() || pages.handles.is_empty() {
        return;
    }
    let _timing = crate::performance::scope(performance.as_deref(), "light styles");
    // Without the render-world writer (headless apps) every change recomposes whole pages.
    let partial = writes.filter(|_| pages.applied.is_some());
    pages.applied = Some(styles.generation());
    let fresh = std::mem::take(&mut pages.fresh);
    let whole: BTreeSet<usize> = (game.world.lightmap_styles.iter())
        .map(|f| f.page)
        .filter(|page| partial.is_none() || fresh.contains(page))
        .collect();
    if let Some(mut writes) = partial {
        let faces = pages.changed_faces(&game.world, styles, &whole);
        if !faces.is_empty() {
            writes.serial += 1;
            writes.faces = Arc::new(faces);
        }
    }
    for page in whole {
        pages.compose(page, &game.world, styles, &mut images);
    }
    pages.values = styles.values().to_vec();
}

impl LightmapPages {
    /// The faces, on other pages than those composed `whole`, with a style whose value changed.
    fn changed_faces(
        &self,
        world: &World,
        styles: &LightStyles,
        whole: &BTreeSet<usize>,
    ) -> Vec<FaceWrite> {
        let value = |s: u16| styles.value(s);
        let changed = |(style, _): &(u16, Vec<[f32; 3]>)| {
            self.values.get(usize::from(*style)) != Some(&value(*style))
        };
        let mut faces = Vec::new();
        for f in &world.lightmap_styles {
            let bumps = f.bump_styles.iter().flatten().flatten();
            if whole.contains(&f.page) || !f.styles.iter().chain(bumps).any(changed) {
                continue;
            }
            let Some(page) = self.handles.get(f.page) else {
                continue;
            };
            let write = |page: &Handle<Image>, layer: usize, texels: &[u16]| FaceWrite {
                page: page.id(),
                layer: layer as u32,
                origin: (f.x as u32 - 1, f.y as u32 - 1),
                size: (f.width as u32 + 2, f.height as u32 + 2),
                bytes: bytes(texels),
            };
            faces.push(write(page, 0, &compose_face(f, value)));
            if let Some(Some(page)) = self.bump_handles.get(f.page) {
                let layers = (0..3).filter_map(|n| Some((n, compose_face_bump(f, n, value)?)));
                faces.extend(layers.map(|(n, texels)| write(page, n, &texels)));
            }
        }
        faces
    }

    /// Uploads a page again with its styled faces as they shine now.
    fn compose(
        &self,
        page: usize,
        world: &World,
        styles: &LightStyles,
        images: &mut Assets<Image>,
    ) {
        let (Some(base), Some(handle)) = (world.lightmaps.get(page), self.handles.get(page)) else {
            return;
        };
        let mut lightmap = base.clone();
        compose_styles(&mut lightmap, page, &world.lightmap_styles, |s| {
            styles.value(s)
        });
        let _ = images.insert(handle, image(&lightmap));
        if let (Some(Some(handle)), Some(bump)) =
            (self.bump_handles.get(page), lightmap.bump.as_deref())
        {
            let _ = images.insert(handle, bump_image(lightmap.width, lightmap.height, bump));
        }
    }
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
    use modkit_core::{Lightmap, StyledLightmap};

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

    /// A light may go on and off again between two frames: what a new page was made with is not
    /// told from the values the other pages have.
    #[test]
    fn pages_that_come_later_are_composed_whole_and_the_others_by_face() {
        let page = || Lightmap {
            width: 3,
            height: 3,
            rgba: vec![0; 3 * 3 * 4],
            bump: None,
        };
        let switched = |page: usize| StyledLightmap {
            page,
            x: 1,
            y: 1,
            width: 1,
            height: 1,
            styles: vec![(0, vec![[1.; 3]]), (64, vec![[2.; 3]])],
            bump_styles: None,
        };
        let mut world = World {
            lightmaps: vec![page()],
            lightmap_styles: vec![switched(0)],
            ..World::default()
        };
        let mut images = Assets::<Image>::default();
        let mut pages = upload(&world, &mut images);
        let mut styles = LightStyles::default();
        styles.use_styles([0, 64]);
        styles.spawn(1, 64, "", 0, 0);
        pages.values = styles.values().to_vec();
        let whole = BTreeSet::from([1]);
        assert!(pages.changed_faces(&world, &styles, &whole).is_empty());
        world.lightmaps.push(page());
        world.lightmap_styles.push(switched(1));
        pages.append(&world.lightmaps[1..], &mut images);
        assert_eq!(pages.fresh, whole);
        styles.switch(1, Some(false));
        assert_eq!(pages.changed_faces(&world, &styles, &whole).len(), 1);
        pages.compose(1, &world, &styles, &mut images);
        let image = images.get(&pages.handles[1]).unwrap();
        let middle = &image.data.as_ref().unwrap()[4 * 8..][..2];
        assert_eq!(middle, [0x00, 0x3c], "the half-float 1");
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
