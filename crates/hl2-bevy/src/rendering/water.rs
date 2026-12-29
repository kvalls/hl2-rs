//! Water surface material: the opaque scene behind it, the planar reflection ([`reflection`])
//! or the map's cubemap.
use crate::assets::water::PreparedWater;
use bevy::{
    app::{App, Plugin, Update},
    asset::{Asset, Assets, Handle},
    camera::visibility::RenderLayers,
    ecs::system::Commands,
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

pub(crate) mod overlay;
mod reflection;
mod window;
pub(crate) use reflection::{REFLECT_WORLD_LAYER, WATER_LAYER, WaterReflection, WaterSurface};

#[derive(Clone, Debug, ShaderType)]
struct Params {
    fog: Vec4,
    refract: Vec4,
    reflect: Vec4,
    scroll: Vec4,
    range: Vec4,
    /// An AnimatedTexture on `$normalmap`: x frames a second, y frame count (1: none); z 1 with
    /// a cubemap; w 1 while this surface shows the planar reflection.
    anim: Vec4,
    /// x `$fogstart`, y `$fogend`, z 1 for `$abovewater`, w 1 for `$fogenable`.
    fog_range: Vec4,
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
    /// The planar reflection target (a placeholder on maps without reflecting water).
    #[texture(8)]
    #[sampler(9)]
    reflection: Handle<Image>,
    /// `$refracttexture` without `$forcecheap`: refraction at every Water detail setting.
    refractive: bool,
    /// `$forcecheap`: opaque, fog colour and cubemap mixed by Fresnel.
    force_cheap: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct WaterKey(bool, bool);
impl From<&WaterMaterial> for WaterKey {
    fn from(material: &WaterMaterial) -> Self {
        Self(material.refractive, material.force_cheap)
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
        if self.refractive || self.force_cheap {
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
        if let Some(fragment) = &mut descriptor.fragment {
            if key.bind_group_data.0 {
                fragment.shader_defs.push("SOURCE_WATER_REFRACT".into());
            }
            if key.bind_group_data.1 {
                fragment.shader_defs.push("SOURCE_WATER_FORCE_CHEAP".into());
            }
        }
        crate::rendering::shader_variants::tag(descriptor);
        Ok(())
    }
}

pub(crate) struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        let _ = app.try_register_required_components::<Camera3d, ScreenSpaceTransmission>();
        use bevy::ecs::schedule::IntoScheduleConfigs;
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_plugins(overlay::Plugin)
            .add_systems(
                Update,
                reflection::present
                    .after(crate::fog::present)
                    .after(crate::sky::present)
                    .run_if(
                        bevy::ecs::schedule::common_conditions::resource_exists::<crate::sky::Sky>,
                    ),
            );
    }
}

/// The store a map with water installs into, for tests without the plugin.
#[cfg(test)]
pub(crate) fn init_assets(app: &mut App) {
    app.init_resource::<Assets<WaterMaterial>>();
}

fn water_params(spec: crate::assets::water::Water, has_cube: bool) -> Params {
    Params {
        fog: Vec3::from_array(spec.fog).extend(if spec.above_water {
            spec.density
        } else {
            -spec.density
        }),
        refract: Vec3::from_array(spec.refract_tint).extend(spec.distortion),
        reflect: Vec3::from_array(spec.reflect_tint).extend(spec.reflect),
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
        anim: Vec4::new(spec.frame_rate, 1., f32::from(u8::from(has_cube)), 0.),
        fog_range: Vec4::new(
            spec.fog_range[0],
            spec.fog_range[1],
            f32::from(u8::from(spec.above_water)),
            f32::from(u8::from(spec.fog_enable)),
        ),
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
        mips: Vec::new(),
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
    overlay::install(prepared.overlays, commands);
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
        let reflection = if draws.iter().any(|(draw, ..)| reflects_ever(draw)) {
            reflection::spawn(world, prepared.picmip)
        } else {
            world
                .resource_mut::<Assets<Image>>()
                .add(super::image(1, 1, vec![0; 4], true))
        };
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
            let material = world
                .resource_mut::<Assets<WaterMaterial>>()
                .add(WaterMaterial {
                    params,
                    normal,
                    reflected,
                    frames,
                    rows: crate::material_slots::MATERIAL_ROWS,
                    reflection: reflection.clone(),
                    refractive: draw.spec.refract && !draw.background,
                    force_cheap: draw.spec.force_cheap,
                });
            spawn_draw(world, draw, material);
        }
    });
}

/// Whether a surface can ever show the planar reflection (at Reflect all).
fn reflects_ever(draw: &crate::assets::water::WaterDraw) -> bool {
    !draw.background && reflection::mode(&draw.spec, hl2_ui::config::WaterDetail::All).reflect
}

/// One water surface: the 3D skybox's on the miniature-sky layer, the rest on the water layer
/// with their spec and bounds for the reflection.
fn spawn_draw(
    world: &mut bevy::ecs::world::World,
    draw: crate::assets::water::WaterDraw,
    material: Handle<WaterMaterial>,
) {
    let mesh = world.resource_mut::<Assets<Mesh>>().add(draw.mesh);
    let mut entity = world.spawn((
        crate::campaign::MapOwned,
        Mesh3d(mesh),
        MeshMaterial3d(material),
        NotShadowCaster,
    ));
    if draw.background {
        entity.insert((RenderLayers::layer(4), crate::sky::SkyDraw));
    } else {
        // Reflection selection only controls the reflected image. Both sides of the actual
        // surface must also belong to the world each camera sees.
        entity.insert((
            RenderLayers::layer(WATER_LAYER),
            crate::visibility::PvsDraw::default(),
            reflection::WaterSurface {
                spec: draw.spec,
                min: draw.bounds.0,
                max: draw.bounds.1,
            },
        ));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assets::water::Water;
    use bevy::math::Vec2;

    pub(crate) fn sample_spec(above_water: bool) -> Water {
        Water {
            overlay: None,
            fog_range: [0., 256.],
            fog_enable: true,
            fog: [0.02, 0.015, 0.008],
            refract_tint: [1.; 3],
            reflect_tint: [1.; 3],
            scroll: Vec2::ZERO,
            layers: [Vec2::ZERO; 2],
            distortion: 0.05,
            reflect: 0.4,
            swing: 0.5,
            density: 0.25,
            cheap: [1000., 2000.],
            refract: true,
            force_cheap: false,
            force_expensive: false,
            reflect_texture: true,
            reflect_entities: false,
            lod_proxy: false,
            above_water,
            has_envmap: above_water,
            frame_rate: 0.,
        }
    }

    #[test]
    fn both_sides_of_world_water_use_the_draw_pvs_and_sky_water_stays_separate() {
        use crate::{assets::water::WaterDraw, sky::SkyDraw, visibility::PvsDraw};
        use bevy::{ecs::world::World, render::render_resource::PrimitiveTopology};

        for (background, above) in [(false, true), (false, false), (true, true)] {
            let mut world = World::new();
            world.init_resource::<Assets<Mesh>>();
            let draw = WaterDraw {
                has_normal: false,
                name: String::new(),
                centre: glam::Vec3::ZERO,
                bounds: (glam::Vec3::ZERO, glam::Vec3::ONE),
                mesh: Mesh::new(PrimitiveTopology::TriangleList, Default::default()),
                spec: sample_spec(above),
                background,
                frames: None,
            };
            spawn_draw(&mut world, draw, Handle::default());
            let mut query = world.query::<(
                &RenderLayers,
                Option<&PvsDraw>,
                Option<&SkyDraw>,
                Option<&WaterSurface>,
            )>();
            let (layers, pvs, sky, surface) = query.single(&world).unwrap();
            assert_eq!(pvs.is_some(), !background);
            assert_eq!(sky.is_some(), background);
            assert_eq!(surface.is_some(), !background);
            let layer = if background { 4 } else { WATER_LAYER };
            assert_eq!(layers, &RenderLayers::layer(layer));
        }
    }

    #[test]
    #[ignore = "requires installed Station 05"]
    fn owned_station_05_water_is_visible_on_both_sides_but_not_from_the_dunes() {
        use glam::Vec3;

        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount_game(&root, "hl2").unwrap();
        let bytes = vfs.read("maps/d1_trainstation_05.bsp").unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
        // The entire water surface of the second teleport destination, padded as in test_draw.
        let pad = Vec3::splat(1. / 32.);
        let min = Vec3::new(-11832., 223., 10752.) - pad;
        let max = Vec3::new(-4240., 8496., 10752.) + pad;
        let seen = |eye| bsp.bounds_in_pvs(eye, min, max).unwrap();
        assert!(!seen(Vec3::new(3635., -4666., 9890.)));
        assert!(seen(Vec3::new(-7218., 4688., 10761.)));
        assert!(seen(Vec3::new(-7218., 4688., 10748.)));
    }

    #[test]
    fn frames_stack_into_one_array_texture() {
        let frame = |v: u8| source_assets::vtf::Image {
            width: 2,
            height: 2,
            rgba: vec![v; 16],
            format: 0,
            translucent: false,
            mips: Vec::new(),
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
    fn blend_modes_and_params_follow_the_material_not_the_setting() {
        let top = water_params(sample_spec(true), true);
        assert!(top.fog.w > 0.);
        assert_eq!(top.reflect.w, 0.4, "$reflectamount is the lookup shift");
        assert_eq!(top.anim, Vec4::new(0., 1., 1., 0.), "one frame, a cubemap");
        let bottom = water_params(sample_spec(false), false);
        assert!(bottom.fog.w < 0.);
        assert_eq!(bottom.anim.z, 0., "no cubemap");

        let refractive = WaterMaterial {
            params: top,
            normal: Handle::default(),
            reflected: Handle::default(),
            frames: Handle::default(),
            rows: Handle::default(),
            reflection: Handle::default(),
            refractive: true,
            force_cheap: false,
        };
        assert_eq!(refractive.alpha_mode(), AlphaMode::Opaque);
        let cheap = WaterMaterial {
            refractive: false,
            ..refractive.clone()
        };
        assert_eq!(
            cheap.alpha_mode(),
            AlphaMode::Blend,
            "cubemap blended by alpha"
        );
        let forced = WaterMaterial {
            force_cheap: true,
            ..cheap
        };
        assert_eq!(
            forced.alpha_mode(),
            AlphaMode::Opaque,
            "$forcecheap is opaque"
        );
    }
}
