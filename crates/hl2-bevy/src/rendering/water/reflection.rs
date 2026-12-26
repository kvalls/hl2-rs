//! Planar water reflection (Source SDK `game/client/viewrender.cpp`: DetermineWaterRenderInfo
//! and the above-water reflection view; `materialsystem/stdshaders/water.cpp`).
//!
//! - **When it is drawn:** a Water material reflects the scene when `r_waterforceexpensive`
//!   (Water detail above Simple reflections) or its own `$forceexpensive` asks for expensive
//!   water, it names a `$reflecttexture` and it does not set `$forcecheap`. Most campaign water
//!   sets `$forceexpensive 1`, so it reflects at every setting.
//! - **What it shows:** world brushes and the 2D skybox, plus every entity with Reflect all
//!   (`r_waterforcereflectentities`) or the material's `$reflectentities 1`.
//! - **How it is drawn:** from the eye mirrored across the surface (pitch and roll negated),
//!   clipped 2 units below it, into a 1024² target shrunk by picmip (`_rt_WaterReflection`).
//!   The reflection uses the PVS of the water rather than of the mirrored eye, which often lies
//!   in solid.
//! - **Which surface:** one per frame, the nearest reflecting top surface below the eye that is
//!   in view and in the PVS. Other water keeps its cubemap. With none in sight both cameras are
//!   off, so nothing is paid.
//! - **How much of it:** the part of the picture that the surfaces on that plane cover, and as far
//!   beside it as their waves bend it ([`Window`]).
use super::window::Window;
use crate::assets::water::Water;
use bevy::{
    camera::{
        CameraProjection, RenderTarget, SubCameraView,
        primitives::{Aabb, Frustum},
        visibility::RenderLayers,
    },
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::Vec3A,
    pbr::DistanceFog,
    prelude::{
        Assets, Camera, Camera3d, ClearColorConfig, Color, Component, Handle, Image, Mat3, Mat4,
        MeshMaterial3d, Msaa, Or, PerspectiveProjection, Projection, Quat, Query, Res, ResMut,
        Resource, Transform, Vec3, Vec4, With, Without, World, default,
    },
    render::render_resource::TextureFormat,
};
use hl2_ui::config::WaterDetail;

/// World brushes, the layer a Reflect world reflection draws.
pub(crate) const REFLECT_WORLD_LAYER: usize = 6;
/// Water surfaces: every view but the reflection draws them.
pub(crate) const WATER_LAYER: usize = 7;
/// `_rt_WaterReflection`'s size before picmip (SDK `baseclientrendertargets.cpp`).
const SIZE: u32 = 1024;
/// The reflection draws what lies above the surface less this (SDK `CBaseWorldView::PushView`).
const CLIP_FUDGE: f32 = 2.;
/// Surfaces within this of the reflection plane share its reflection (game units).
const SAME_PLANE: f32 = 1.;

/// What a Water material renders for the Water detail setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mode {
    /// A planar reflection.
    pub reflect: bool,
    /// Entities in it, not only world brushes.
    pub entities: bool,
}

/// DetermineWaterRenderInfo's reflection rules for one material.
pub(crate) fn mode(spec: &Water, detail: WaterDetail) -> Mode {
    let expensive = (detail != WaterDetail::Simple || spec.force_expensive) && !spec.force_cheap;
    let reflect = expensive && spec.reflect_texture && spec.above_water;
    Mode {
        reflect,
        entities: reflect && (detail == WaterDetail::All || spec.reflect_entities),
    }
}

/// A water surface's material spec and bounds (Source units) and its mesh entity.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct WaterSurface {
    pub spec: Water,
    pub min: glam::Vec3,
    pub max: glam::Vec3,
}

#[derive(Component)]
pub(crate) struct ReflectionCamera;
#[derive(Component)]
pub(crate) struct ReflectionSkyCamera;

/// Present on maps whose water can reflect (the reflection cameras exist): what they drew.
#[derive(Resource, Default)]
pub(crate) struct WaterReflection {
    /// Pixels along a side of the target.
    size: u32,
    /// The last frame's reflected plane (Source z) and whether entities showed in it.
    plane: Option<(f32, bool)>,
    /// Frames with a planar reflection, and those of them with entities.
    frames: u64,
    entity_frames: u64,
}

impl WaterReflection {
    pub(crate) fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "height": self.plane.map(|p| p.0),
            "entities": self.plane.map(|p| p.1),
            "frames": self.frames,
            "entity_frames": self.entity_frames,
        })
    }
}

/// The eye mirrored across the plane `height` (Bevy y), kept upright: forward mirrored, up kept
/// up, so pitch and roll flip as in the SDK's reflection view. Its image is upside down; the
/// shader samples it at v = 1 - screen v.
pub(crate) fn mirrored(eye: &Transform, height: f32) -> Transform {
    let mirror = |v: Vec3| Vec3::new(v.x, -v.y, v.z);
    let p = eye.translation;
    let right = mirror(*eye.right());
    let up = -mirror(*eye.up());
    let back = mirror(*eye.back());
    Transform {
        translation: Vec3::new(p.x, 2. * height - p.y, p.z),
        rotation: Quat::from_mat3(&Mat3::from_cols(right, up, back)).normalize(),
        scale: Vec3::ONE,
    }
}

/// The view-space plane that keeps only what lies above `clip` (Bevy y) for a camera at
/// `camera`: visible where `n·p + w > 0`. None when the camera is not below it.
pub(crate) fn clip_plane(camera: &Transform, clip: f32) -> Option<Vec4> {
    let w = camera.translation.y - clip;
    (w < 0.).then(|| (camera.rotation.inverse() * Vec3::Y).extend(w))
}

/// A projection that keeps the main view's aspect whatever the square target's shape; the
/// reflection is stretched back by the screen-space lookup.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReflectionProjection {
    pub lens: PerspectiveProjection,
    /// Puts the drawn part of the picture into the viewport that has its size.
    pub part: Mat4,
}

impl CameraProjection for ReflectionProjection {
    fn get_clip_from_view(&self) -> Mat4 {
        self.part * self.lens.get_clip_from_view()
    }
    fn get_clip_from_view_for_sub(&self, sub_view: &SubCameraView) -> Mat4 {
        self.part * self.lens.get_clip_from_view_for_sub(sub_view)
    }
    fn update(&mut self, _width: f32, _height: f32) {}
    fn far(&self) -> f32 {
        self.lens.far()
    }
    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        self.lens.get_frustum_corners(z_near, z_far)
    }
}

/// The reflection target and its two cameras: the 2D skybox (order -6, clearing) and the scene
/// over it (order -5).
pub(crate) fn spawn(world: &mut World, picmip: i32) -> Handle<Image> {
    let size = (SIZE >> picmip.clamp(0, 4)).max(64);
    let mut image = Image::new_target_texture(size, size, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        ..ImageSamplerDescriptor::linear()
    });
    let target = world.resource_mut::<Assets<Image>>().add(image);
    let camera = |order, clear| {
        (
            crate::campaign::MapOwned,
            Camera3d::default(),
            bevy::render::camera::CameraRenderGraph::new(super::super::simple_pass::Simple3d),
            bevy::light::cluster::ClusterConfig::Single,
            Camera {
                order,
                is_active: false,
                clear_color: clear,
                ..default()
            },
            RenderTarget::Image(target.clone().into()),
            crate::video::OwnTarget,
            crate::fog::disabled_fog(),
            crate::tonemap::PASSTHROUGH,
            bevy::camera::Exposure::default(),
            crate::tonemap::ToneMapped,
            Msaa::Off,
            Projection::custom(ReflectionProjection::default()),
            Transform::IDENTITY,
        )
    };
    world.spawn((
        camera(-6, ClearColorConfig::Custom(Color::BLACK)),
        RenderLayers::layer(3),
        ReflectionSkyCamera,
    ));
    world.spawn((
        camera(-5, ClearColorConfig::None),
        RenderLayers::layer(REFLECT_WORLD_LAYER),
        ReflectionCamera,
        crate::visibility::PvsEye(glam::Vec3::ZERO),
    ));
    world.insert_resource(WaterReflection { size, ..default() });
    target
}

/// The reflecting surface for an eye (Source units): the nearest top surface below it whose
/// material reflects at this setting and that `seen` accepts, as (height, entities, its
/// clamped point just above the surface for the PVS).
pub(crate) fn pick(
    eye: glam::Vec3,
    detail: WaterDetail,
    surfaces: impl Iterator<Item = WaterSurface>,
    mut seen: impl FnMut(&WaterSurface) -> bool,
) -> Option<(f32, bool, glam::Vec3)> {
    surfaces
        .filter_map(|s| {
            let mode = mode(&s.spec, detail);
            (mode.reflect && s.max.z < eye.z && seen(&s)).then(|| {
                let near = eye.clamp(s.min, s.max);
                (near.distance_squared(eye), s.max.z, mode.entities, near)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, z, entities, near)| (z, entities, glam::Vec3::new(near.x, near.y, z + 1.)))
}

/// Whether a surface's bounds (Source units) touch a frustum.
pub(crate) fn in_frustum(frustum: &Frustum, min: glam::Vec3, max: glam::Vec3) -> bool {
    let to_bevy = |v: glam::Vec3| crate::source_to_bevy(Vec3::from_array(v.to_array()));
    let (a, b) = (to_bevy(min), to_bevy(max));
    let aabb = Aabb::from_min_max(a.min(b), a.max(b));
    frustum.intersects_obb(&aabb, &bevy::math::Affine3A::IDENTITY, true, false)
}

/// The part of the picture that these surfaces show, seen through `clip_from_world`; None: they
/// are out of sight.
fn part_shown(
    surfaces: impl Iterator<Item = WaterSurface>,
    clip_from_world: Mat4,
    size: u32,
) -> Option<Window> {
    let shown = surfaces.filter_map(|s| {
        let corner = |x, y| crate::source_to_bevy(Vec3::new(x, y, s.max.z));
        let corners = [
            corner(s.min.x, s.min.y),
            corner(s.max.x, s.min.y),
            corner(s.max.x, s.max.y),
            corner(s.min.x, s.max.y),
        ];
        let bend = s.spec.reflect * s.spec.swing;
        Window::of(corners, clip_from_world, bend, size)
    });
    shown.reduce(Window::join)
}

type SkyFaces<'w, 's> =
    Query<'w, 's, &'static Transform, (With<crate::sky::SkyFace>, Without<crate::FlyCamera>)>;
type EyeQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static Projection,
        &'static Camera,
        Option<&'static Frustum>,
        &'static DistanceFog,
    ),
    With<crate::FlyCamera>,
>;
type ReflectionCameras<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Camera,
        &'static mut Transform,
        &'static mut Projection,
        &'static mut RenderLayers,
        &'static mut DistanceFog,
        Option<&'static mut crate::visibility::PvsEye>,
    ),
    (
        Or<(With<ReflectionCamera>, With<ReflectionSkyCamera>)>,
        Without<crate::FlyCamera>,
        Without<crate::sky::SkyFace>,
    ),
>;
type Surfaces<'w, 's> = Query<
    'w,
    's,
    (
        &'static WaterSurface,
        &'static MeshMaterial3d<super::WaterMaterial>,
    ),
>;

/// What the reflection draws this frame: the plane (Bevy y), entities, the PVS point (Source
/// units) and whether the 2D skybox shows.
struct Plan {
    height: f32,
    entities: bool,
    pvs: glam::Vec3,
    sky: bool,
    window: Window,
    size: u32,
}

/// Per frame, after the fog and sky: picks the reflected surface, turns the planar lookup on
/// for the surfaces on its plane, and aims both reflection cameras (off with no plane).
pub(crate) fn present(
    console: Option<Res<crate::ui_host::Console>>,
    reflection: Option<ResMut<WaterReflection>>,
    (sky, warmup): (
        Res<crate::sky::Sky>,
        Option<Res<super::super::variant_warmup::VariantWarmup>>,
    ),
    (eye, faces): (EyeQuery, SkyFaces),
    mut cameras: ReflectionCameras,
    surfaces: Surfaces,
    mut materials: ResMut<Assets<super::WaterMaterial>>,
) {
    let Some(mut reflection) = reflection else {
        return;
    };
    let detail = console.map_or(WaterDetail::World, |c| {
        c.source.config.video.advanced.water_detail
    });
    let Ok((eye_tf, projection, eye_camera, frustum, fog)) = eye.single() else {
        return;
    };
    let at = crate::bevy_to_source(eye_tf.translation);
    let at = glam::Vec3::from_array(at.to_array());
    let warming = warmup.is_some_and(|w| w.active());
    let under = surfaces.iter().any(|(s, _)| {
        s.spec.above_water
            && (s.min.x..=s.max.x).contains(&at.x)
            && (s.min.y..=s.max.y).contains(&at.y)
            && at.z < s.max.z
    });
    let picked = (eye_camera.is_active && !under)
        .then(|| {
            pick(at, detail, surfaces.iter().map(|(s, _)| *s), |s| {
                warming
                    || (frustum.is_none_or(|f| in_frustum(f, s.min, s.max))
                        && sky.bounds_in_pvs(at, s.min, s.max).unwrap_or(true))
            })
        })
        .flatten();
    let shows = |surface: &WaterSurface, z: f32| {
        (surface.max.z - z).abs() < SAME_PLANE && mode(&surface.spec, detail).reflect
    };
    let size = reflection.size;
    let picked = picked.and_then(|(z, entities, pvs)| {
        let clip = projection.get_clip_from_view() * eye_tf.to_matrix().inverse();
        let on_plane = surfaces.iter().map(|(s, _)| *s).filter(|s| shows(s, z));
        let window = if warming {
            Some(Window::whole(size))
        } else {
            part_shown(on_plane, clip, size)
        };
        Some((z, entities, pvs, window?))
    });
    for (surface, handle) in &surfaces {
        let on = picked.is_some_and(|(z, ..)| shows(surface, z));
        if materials
            .get(&handle.0)
            .is_some_and(|m| (m.params.anim.w > 0.5) != on)
            && let Some(mut material) = materials.get_mut(&handle.0)
        {
            material.params.anim.w = f32::from(u8::from(on));
        }
    }
    let plane = picked.map(|(z, entities, ..)| (z, entities));
    if reflection.plane != plane {
        reflection.plane = plane;
    }
    if let Some((_, entities)) = plane {
        reflection.frames += 1;
        reflection.entity_frames += u64::from(entities);
    }
    let plan = picked.map(|(z, entities, pvs, window)| Plan {
        height: z,
        entities,
        pvs,
        sky: sky.draws_2d(),
        window,
        size,
    });
    let face = faces.iter().next().map_or(Vec3::ZERO, |f| f.translation);
    aim(plan.as_ref(), (eye_tf, projection, fog), face, &mut cameras);
}

/// Points both cameras for a plan, or turns them off.
fn aim(
    plan: Option<&Plan>,
    (eye, projection, fog): (&Transform, &Projection, &DistanceFog),
    face: Vec3,
    cameras: &mut ReflectionCameras,
) {
    let Projection::Perspective(main) = projection else {
        return;
    };
    for (mut camera, mut transform, mut projection, mut layers, mut camera_fog, pvs) in
        cameras.iter_mut()
    {
        let is_sky = pvs.is_none();
        let active = plan.is_some_and(|p| !is_sky || p.sky);
        if camera.is_active != active {
            camera.is_active = active;
        }
        let Some(plan) = plan.filter(|_| active) else {
            continue;
        };
        let mirror = mirrored(eye, plan.height);
        let Projection::Custom(custom) = projection.as_mut() else {
            continue;
        };
        let Some(ReflectionProjection { lens, part }) = custom.get_mut::<ReflectionProjection>()
        else {
            continue;
        };
        camera.viewport = Some(plan.window.viewport());
        *part = plan.window.enlarge(plan.size);
        lens.fov = main.fov;
        lens.aspect_ratio = main.aspect_ratio;
        lens.near = main.near;
        lens.far = main.far;
        if let Some(mut pvs) = pvs {
            *transform = mirror;
            lens.near_clip_plane = clip_plane(&mirror, plan.height - CLIP_FUDGE)
                .unwrap_or(PerspectiveProjection::default().near_clip_plane);
            pvs.0 = plan.pvs;
            let wanted = if plan.entities {
                RenderLayers::from_layers(&[0, 5, REFLECT_WORLD_LAYER])
            } else {
                RenderLayers::layer(REFLECT_WORLD_LAYER)
            };
            if *layers != wanted {
                *layers = wanted;
            }
            let clears = matches!(camera.clear_color, ClearColorConfig::Custom(_));
            if clears == plan.sky {
                camera.clear_color = if plan.sky {
                    ClearColorConfig::None
                } else {
                    ClearColorConfig::Custom(Color::BLACK)
                };
            }
            if !crate::fog::fog_eq(&camera_fog, fog) {
                *camera_fog = fog.clone();
            }
        } else {
            *transform = Transform::from_translation(face).with_rotation(mirror.rotation);
            lens.far = 32000.;
        }
    }
}

#[cfg(test)]
mod tests;
