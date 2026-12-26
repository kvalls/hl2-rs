//! Water surfaces (Source SDK `materialsystem/stdshaders/water.cpp`, `water_ps2x.fxc`,
//! `game/client/viewrender.cpp`): the scene behind one, bent by its waves and lost in the water's
//! color, and over it what it mirrors, the more the flatter one looks at it. One plane a frame, the
//! nearest in sight, has a mirror picture ([`mirror`]) and lets the scene's shader tell how deep
//! under it things lie. After @OrbitalMan's PR #5.
use super::SourceMaterial;
use crate::{
    FlyCamera, assets::water::Water, gameplay::Gameplay, simulation::Simulation, ui_host::Console,
    visibility::PvsDraw,
};
use bevy::{
    camera::CameraProjection,
    camera::{primitives::Aabb, primitives::Frustum},
    light::NotShadowCaster,
    pbr::{
        DistanceFog, FogFalloff, Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin,
    },
    prelude::{
        Added, AlphaMode, App, Asset, Assets, Camera, Commands, Component, Entity, GlobalTransform,
        Handle, Image, IntoScheduleConfigs, LinearRgba, MeshMaterial3d, Plugin, PostUpdate,
        Projection, Query, Res, ResMut, Transform, TransformSystems, TypePath, Vec3, Vec4, With,
        Without,
    },
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
    shader::ShaderRef,
};
use hl2_ui::config::{Filtering, WaterDetail};
use modkit_core::movement::CollisionWorld;
use std::{collections::HashMap, sync::Arc};

pub(crate) mod mirror;
mod window;

/// Water is on a layer of its own, which its mirror's camera does not see.
pub(crate) const LAYER: usize = 7;

/// A surface of water among the map's draws.
#[derive(Component)]
pub(crate) struct WaterDraw(pub Arc<Water>);

#[derive(Clone, Copy, Debug, ShaderType)]
struct Look {
    /// w: 1 from under the surface.
    color: Vec4,
    /// Start and end of the color, how far waves bend what is behind and what is mirrored.
    range: Vec4,
    /// w: 1 if it mirrors.
    tint: Vec4,
    layers: Vec4,
    /// The waves' way a second, frames a second and how many there are; negative: only one layer.
    waves: Vec4,
}

impl Look {
    fn new(water: &Water, mirrors: bool) -> Self {
        let [near, far] = water.layers.unwrap_or_default();
        let count = water.waves.len().max(1) as f32;
        let frames = if water.layers.is_some() {
            count
        } else {
            -count
        };
        Self {
            color: water.color.extend(f32::from(water.beneath)),
            range: Vec4::new(
                water.range[0],
                water.range[1],
                water.bends[0],
                water.bends[1],
            ),
            tint: water.reflect_tint.extend(f32::from(mirrors)),
            layers: Vec4::new(near.x, near.y, far.x, far.y),
            waves: Vec4::new(water.flow.x, water.flow.y, water.rate, frames),
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct WaterMaterial {
    #[uniform(0)]
    look: Look,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    waves: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    mirror: Handle<Image>,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
    /// Drawn after everything solid, whose picture it reads.
    fn reads_view_transmission_texture(&self) -> bool {
        true
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // A surface and its underside lie in one plane, each seen from its own side only.
        descriptor.primitive.front_face = bevy::render::render_resource::FrontFace::Ccw;
        Ok(())
    }
}

pub(crate) struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(
                PostUpdate,
                (dress, present.after(crate::fog::present))
                    .chain()
                    .before(TransformSystems::Propagate),
            );
    }
}

/// The height of a surface as a number: the draws of a material's pools are kept apart by it.
pub(super) fn level(vertex: &modkit_core::Vertex) -> usize {
    (vertex.position.z + 65536.).max(0.) as usize
}

/// Every frame of the waves, a layer each.
fn waves(water: &Water, filtering: Filtering) -> Image {
    let top = water.waves.first().and_then(|mips| mips.first());
    let (width, height) = top.map_or((1, 1), |top| (top.width, top.height));
    let mut image = super::material::image_filtered(1, 1, vec![128, 128, 255, 0], true, filtering);
    if let Some(first) = water.waves.first() {
        let mips = water.waves.iter().flat_map(|frame| frame.iter());
        image.data = Some(mips.flat_map(|mip| mip.rgba.iter().copied()).collect());
        image.texture_descriptor.mip_level_count = first.len() as u32;
        image.texture_descriptor.size = Extent3d {
            width: width.into(),
            height: height.into(),
            depth_or_array_layers: water.waves.len() as u32,
        };
    }
    image.texture_descriptor.dimension = TextureDimension::D2;
    image.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    });
    image
}

/// Gives the surfaces of a new map their material.
fn dress(
    fresh: Query<(Entity, &WaterDraw), Added<WaterDraw>>,
    console: Option<Res<Console>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut commands: Commands,
) {
    if fresh.is_empty() {
        return;
    }
    // Ripples seen at a flat angle live from the player's own filtering.
    let filtering = console.map_or(Filtering::Trilinear, |ui| {
        ui.source.config.video.advanced.filtering
    });
    let mirror = if fresh.iter().any(|(_, water)| water.0.mirrors) {
        mirror::spawn(&mut commands, &mut images)
    } else {
        images.add(super::image(1, 1, vec![0; 4], true))
    };
    let mut made = HashMap::<*const Water, Handle<WaterMaterial>>::new();
    for (draw, WaterDraw(water)) in &fresh {
        let material = made.entry(Arc::as_ptr(water)).or_insert_with(|| {
            materials.add(WaterMaterial {
                look: Look::new(water, water.mirrors),
                waves: images.add(waves(water, filtering)),
                mirror: mirror.clone(),
            })
        });
        commands
            .entity(draw)
            .remove::<MeshMaterial3d<SourceMaterial>>()
            .insert((MeshMaterial3d(material.clone()), NotShadowCaster));
    }
}

/// A surface in the world: what it is made of, its height and the place on it nearest to the eye.
struct Surface<'a> {
    water: &'a Water,
    height: f32,
    near: Vec3,
    corners: [Vec3; 4],
    seen: bool,
}

type Eye<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static Projection,
        &'static Frustum,
        &'static mut DistanceFog,
    ),
    With<FlyCamera>,
>;
type Surfaces<'w, 's> = Query<
    'w,
    's,
    (
        &'static WaterDraw,
        &'static Aabb,
        &'static GlobalTransform,
        &'static PvsDraw,
    ),
>;

/// Picks the surface that is mirrored, tells the scene's shader its height and the time of the
/// waves, and under water fills the view with its color.
fn present(
    (game, simulation): (Res<Gameplay>, Res<Simulation>),
    console: Option<Res<Console>>,
    surfaces: Surfaces,
    skies: Query<(&crate::sky::SkyCamera, &Camera), Without<mirror::MirrorCamera>>,
    mut eye: Eye,
    mut mirrors: mirror::Cameras,
) {
    if surfaces.is_empty() {
        return;
    }
    let Ok((at, Projection::Perspective(lens), frustum, mut fog)) = eye.single_mut() else {
        return;
    };
    let detail = console.map_or(WaterDetail::World, |ui| {
        ui.source.config.video.advanced.water_detail
    });
    let looks_from = crate::bevy_to_source(at.translation).to_array();
    let under = simulation
        .physics
        .liquid(glam::Vec3::from_array(looks_from))
        .is_some();
    let nearest = (surfaces.iter())
        .map(|(WaterDraw(water), bounds, place, pvs)| {
            let center = place.transform_point(bounds.center.into());
            let half = Vec3::from(bounds.half_extents);
            let corner = |x: f32, z: f32| center + half * Vec3::new(x, 1., z);
            Surface {
                water,
                height: center.y + half.y,
                corners: [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, z)| corner(x, z)),
                near: at.translation.clamp(center - half, center + half),
                seen: !pvs.culled && frustum.intersects_obb(bounds, &place.affine(), true, false),
            }
        })
        .filter(|surface| {
            let above = at.translation.y > surface.height;
            surface.water.beneath == under && above != under && (surface.seen || under)
        })
        .min_by(|a, b| {
            let away = |surface: &Surface| surface.near.distance_squared(at.translation);
            away(a).total_cmp(&away(b))
        });
    let seconds = (game.scene.time % 3600.) as f32;
    let scene_fog = fog.clone();
    let mut depth = LinearRgba::new(0., 0., 0., seconds);
    if let Some(surface) = nearest.as_ref() {
        let [start, end] = surface.water.range;
        let side = if under { -1. } else { 1. };
        depth = LinearRgba::new(side, surface.height, 1. / (end - start), seconds);
    }
    fog.directional_light_color = depth.into();
    if let Some(surface) = nearest.as_ref().filter(|_| under) {
        let [start, end] = surface.water.range;
        let [r, g, b] = surface.water.color.to_array();
        fog.color = LinearRgba::rgb(r, g, b).into();
        fog.directional_light_exponent = 0.;
        fog.falloff = FogFalloff::Linear { start, end };
    }
    let plan = nearest
        .filter(|s| !under && s.water.mirrors)
        .filter(|s| s.water.always || detail != WaterDetail::Simple)
        .and_then(|surface| {
            let clip = lens.get_clip_from_view() * at.to_matrix().inverse();
            let bend = surface.water.bends[1] * surface.water.swing;
            Some(mirror::Plan {
                height: surface.height,
                near: surface.near,
                window: window::Window::of(surface.corners, clip, bend, mirror::SIZE)?,
                entities: surface.water.entities || detail == WaterDetail::All,
                sky: skies
                    .iter()
                    .any(|(sky, camera)| sky.is_2d() && camera.is_active),
            })
        });
    mirror::aim(plan.as_ref(), (at, lens, &scene_fog), &mut mirrors);
}
