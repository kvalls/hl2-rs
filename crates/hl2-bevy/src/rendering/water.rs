//! Water surface material using the opaque scene and the map's cubemap samples.
use crate::assets::water::PreparedWater;
use bevy::{
    app::{App, Plugin, Update},
    asset::{Asset, Assets, Handle},
    camera::visibility::RenderLayers,
    ecs::system::{Commands, Local, Res, ResMut},
    image::Image,
    light::NotShadowCaster,
    material::AlphaMode,
    math::{Vec3, Vec4},
    mesh::{Mesh, Mesh3d, MeshVertexBufferLayoutRef},
    pbr::{
        Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin, MeshMaterial3d,
        ScreenSpaceTransmission,
    },
    prelude::Camera3d,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use hl2_ui::config::WaterDetail;

#[derive(Clone, Debug, ShaderType)]
struct Params {
    fog: Vec4,
    refract: Vec4,
    reflect: Vec4,
    scroll: Vec4,
    range: Vec4,
    /// An AnimatedTexture on `$normalmap`: x frames a second, y frame count (1: none).
    anim: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(WaterKey)]
struct WaterMaterial {
    #[uniform(0)]
    params: Params,
    #[texture(1)]
    #[sampler(2)]
    normal: Handle<Image>,
    #[texture(3, dimension = "cube")]
    #[sampler(4)]
    reflected: Handle<Image>,
    /// The animated normal map's frames as array layers, else a one-layer placeholder.
    #[texture(5, dimension = "2d_array")]
    #[sampler(6)]
    frames: Handle<Image>,
    /// The shared material rows, for their scene clock ([`crate::material_slots`]).
    #[storage(7, read_only, visibility(fragment))]
    rows: Handle<bevy::render::storage::ShaderBuffer>,
    refractive: bool,
    can_refract: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct WaterKey(bool);
impl From<&WaterMaterial> for WaterKey {
    fn from(material: &WaterMaterial) -> Self {
        Self(material.refractive)
    }
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }

    fn reads_view_transmission_texture(&self) -> bool {
        self.refractive
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.refractive {
            AlphaMode::Opaque
        } else {
            AlphaMode::Blend
        }
    }

    fn enable_shadows() -> bool {
        false
    }

    fn enable_prepass() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Back faces stay culled, as retail's Water shader culls them outside the editor
        // (Source SDK `materialsystem/stdshaders/water.cpp`): vbsp writes each water surface
        // twice on one plane, up-facing with the top material and down-facing with
        // `$bottommaterial`, and drawing both made them z-fight.
        descriptor.primitive.front_face = bevy::render::render_resource::FrontFace::Ccw;
        if key.bind_group_data.0
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("SOURCE_WATER_REFRACT".into());
        }
        Ok(())
    }
}

pub(crate) struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        let _ = app.try_register_required_components::<Camera3d, ScreenSpaceTransmission>();
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(Update, sync_water_detail);
    }
}

fn sync_water_detail(
    console: Option<Res<crate::ui_host::Console>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut previous: Local<Option<WaterDetail>>,
) {
    let Some(console) = console else { return };
    let detail = console.source.config.video.advanced.water_detail;
    let expensive = detail != WaterDetail::Simple;
    if previous
        .replace(detail)
        .is_none_or(|p| (p != WaterDetail::Simple) != expensive)
    {
        for (_, material) in materials.iter_mut() {
            material.refractive = material.can_refract && expensive;
        }
    }
}

fn water_params(spec: crate::assets::water::Water, has_cube: bool) -> Params {
    Params {
        fog: Vec3::from_array(spec.fog).extend(if spec.above_water {
            spec.density
        } else {
            -spec.density
        }),
        refract: Vec3::from_array(spec.refract_tint).extend(spec.distortion),
        reflect: Vec3::from_array(spec.reflect_tint).extend(if has_cube {
            spec.reflect
        } else {
            0.
        }),
        scroll: Vec4::new(
            spec.scroll.x,
            spec.scroll.y,
            spec.layers[0].x,
            spec.layers[0].y,
        ),
        range: Vec4::new(
            spec.cheap[0],
            spec.cheap[1],
            spec.layers[1].x,
            spec.layers[1].y,
        ),
        anim: Vec4::new(spec.frame_rate, 1., 0., 0.),
    }
}

/// Equal-sized frames as one array texture (linear, repeating, one level as the static normal
/// map is uploaded).
fn frames_image(frames: &[source_assets::vtf::Image]) -> Option<Image> {
    use bevy::render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    };
    let first = frames.first()?;
    if frames
        .iter()
        .any(|f| (f.width, f.height) != (first.width, first.height))
    {
        return None;
    }
    let mut image = Image::new(
        Extent3d {
            width: first.width.into(),
            height: first.height.into(),
            depth_or_array_layers: u32::try_from(frames.len()).ok()?,
        },
        TextureDimension::D2,
        frames.iter().flat_map(|f| f.rgba.iter().copied()).collect(),
        TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    });
    image.sampler = bevy::image::ImageSampler::Descriptor(super::material::sampler_descriptor(
        true,
        hl2_ui::config::Filtering::Trilinear,
    ));
    Some(image)
}

/// Each animated normal map's array texture and frame count, by texture path.
type FrameArrays = std::collections::BTreeMap<String, (Handle<Image>, u32)>;

/// Each animated normal map's array texture and frame count, and the placeholder the other
/// water binds.
fn frame_arrays(
    world: &mut bevy::ecs::world::World,
    frames: &crate::assets::water::NormalFrames,
) -> (FrameArrays, Handle<Image>) {
    let mut images = world.resource_mut::<Assets<Image>>();
    let arrays = frames
        .iter()
        .filter_map(|(path, frames)| {
            let image = frames_image(frames)?;
            Some((path.clone(), (images.add(image), frames.len() as u32)))
        })
        .collect();
    let flat = source_assets::vtf::Image {
        width: 1,
        height: 1,
        rgba: vec![128, 128, 255, 255],
        format: 0,
        translucent: false,
    };
    let placeholder = frames_image(std::slice::from_ref(&flat)).map(|image| images.add(image));
    (arrays, placeholder.unwrap_or_default())
}

pub(super) fn install(
    prepared: PreparedWater,
    (uploaded, cubes, black_cube, plain_materials): (
        &super::material::UploadedTextures,
        &super::cubemaps::ModelCubemaps,
        &Handle<Image>,
        bool,
    ),
    commands: &mut Commands,
) {
    if prepared.draws.is_empty() {
        return;
    }
    let draws: Vec<_> = prepared
        .draws
        .into_iter()
        .map(|draw| {
            let spec = draw.spec;
            let cube = (spec.has_envmap && !plain_materials)
                .then(|| {
                    uploaded
                        .envmaps
                        .get(&draw.name)
                        .cloned()
                        .or_else(|| cubes.pick(draw.centre).map(|(_, h)| h))
                })
                .flatten();
            let has_normal = uploaded
                .bases
                .get(&draw.name)
                .filter(|_| draw.has_normal)
                .cloned();
            let params = water_params(spec, cube.is_some());
            (
                draw,
                has_normal,
                cube.unwrap_or_else(|| black_cube.clone()),
                params,
            )
        })
        .collect();
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let detail = world
            .get_resource::<crate::ui_host::Console>()
            .map_or(prepared.detail, |c| {
                c.source.config.video.advanced.water_detail
            });
        let mut fallback = None;
        let (arrays, placeholder) = frame_arrays(world, &prepared.frames);
        for (draw, normal, reflected, mut params) in draws {
            let (frames, count) = draw
                .frames
                .as_ref()
                .and_then(|path| arrays.get(path))
                .cloned()
                .unwrap_or_else(|| (placeholder.clone(), 1));
            params.anim.y = count as f32;
            let normal = normal.unwrap_or_else(|| {
                fallback
                    .get_or_insert_with(|| {
                        world.resource_mut::<Assets<Image>>().add(super::image(
                            1,
                            1,
                            vec![128, 128, 255, 255],
                            true,
                        ))
                    })
                    .clone()
            });
            let can_refract = draw.spec.refract && !draw.background;
            let material = world
                .resource_mut::<Assets<WaterMaterial>>()
                .add(WaterMaterial {
                    params,
                    normal,
                    reflected,
                    frames,
                    rows: crate::material_slots::MATERIAL_ROWS,
                    refractive: can_refract && detail != WaterDetail::Simple,
                    can_refract,
                });
            let mesh = world.resource_mut::<Assets<Mesh>>().add(draw.mesh);
            let mut entity = world.spawn((
                crate::campaign::MapOwned,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                NotShadowCaster,
                RenderLayers::layer(if draw.background { 4 } else { 0 }),
            ));
            if draw.background {
                entity.insert(crate::sky::SkyDraw);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::water::Water;
    use bevy::math::Vec2;

    fn sample_spec(above_water: bool) -> Water {
        Water {
            fog: [0.02, 0.015, 0.008],
            refract_tint: [1.; 3],
            reflect_tint: [1.; 3],
            scroll: Vec2::ZERO,
            layers: [Vec2::ZERO; 2],
            distortion: 0.05,
            reflect: 0.4,
            density: 0.25,
            cheap: [1000., 2000.],
            refract: true,
            lod_proxy: false,
            above_water,
            has_envmap: above_water,
            frame_rate: 0.,
        }
    }

    #[test]
    fn frames_stack_into_one_array_texture() {
        let frame = |v: u8| source_assets::vtf::Image {
            width: 2,
            height: 2,
            rgba: vec![v; 16],
            format: 0,
            translucent: false,
        };
        let image = frames_image(&[frame(1), frame(2), frame(3)]).expect("array");
        assert_eq!(image.texture_descriptor.size.depth_or_array_layers, 3);
        assert_eq!(image.data.as_ref().map(Vec::len), Some(48));
        let mut odd = frame(4);
        odd.width = 4;
        assert!(
            frames_image(&[frame(1), odd]).is_none(),
            "frames must share a size"
        );
    }

    #[test]
    fn simple_water_alpha_blends_and_beneath_encodes_no_cube_and_negative_density() {
        let top = water_params(sample_spec(true), true);
        assert!(top.fog.w > 0.);
        assert_eq!(top.reflect.w, 0.4);

        assert_eq!(
            top.anim,
            Vec4::new(0., 1., 0., 0.),
            "no animation: one frame"
        );
        let bottom = water_params(sample_spec(false), false);
        assert!(bottom.fog.w < 0.);
        assert_eq!(bottom.reflect.w, 0.);

        let simple = WaterMaterial {
            params: top,
            normal: Handle::default(),
            reflected: Handle::default(),
            frames: Handle::default(),
            rows: Handle::default(),
            refractive: false,
            can_refract: true,
        };
        assert_eq!(simple.alpha_mode(), AlphaMode::Blend);

        let world = WaterMaterial {
            refractive: true,
            ..simple
        };
        assert_eq!(world.alpha_mode(), AlphaMode::Opaque);
    }
}
