//! Water surface material using the opaque scene and the map's cubemap samples.
use crate::assets::water::PreparedWater;
use bevy::{
    app::{App, Plugin, Update},
    asset::{Asset, Assets, Handle},
    camera::visibility::RenderLayers,
    ecs::system::{Commands, Local, Res, ResMut},
    image::Image,
    light::NotShadowCaster,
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

pub(super) fn install(
    prepared: PreparedWater,
    uploaded: &super::material::UploadedTextures,
    cubes: &super::cubemaps::ModelCubemaps,
    black_cube: &Handle<Image>,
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
            let cube = uploaded
                .envmaps
                .get(&draw.name)
                .cloned()
                .or_else(|| cubes.pick(draw.centre).map(|(_, h)| h));
            let has_normal = uploaded
                .bases
                .get(&draw.name)
                .filter(|_| draw.has_normal)
                .cloned();
            let params = Params {
                fog: Vec3::from_array(spec.fog).extend(spec.density),
                refract: Vec3::from_array(spec.refract_tint).extend(spec.distortion),
                reflect: Vec3::from_array(spec.reflect_tint).extend(if cube.is_some() {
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
            };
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
        for (draw, normal, reflected, params) in draws {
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
