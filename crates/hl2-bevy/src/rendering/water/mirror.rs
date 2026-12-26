//! What water mirrors: the sky and the world from the eye's mirror image under the surface, clipped
//! there, in a picture of its own (Source SDK `game/client/viewrender.cpp`, the above-water
//! reflection view). From @OrbitalMan's PR #5; only the part the surface can need is drawn.
use super::window::Window;
use bevy::{
    camera::{
        CameraOutputMode, CameraProjection, RenderTarget, SubCameraView, visibility::RenderLayers,
    },
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::Vec3A,
    pbr::DistanceFog,
    prelude::{
        Assets, Camera, Camera3d, ClearColorConfig, Color, Commands, Component, Handle, Image,
        Mat3, Mat4, Msaa, PerspectiveProjection, Projection, Quat, Query, Transform, Vec3, Vec4,
        Without, default,
    },
    render::render_resource::TextureFormat,
};

/// World brushes are on this layer too: the only one that most water mirrors.
pub(crate) const WORLD_LAYER: usize = 6;
/// `_rt_WaterReflection` (SDK `baseclientrendertargets.cpp`).
pub(super) const SIZE: u32 = 1024;
/// It shows what lies above the surface less this (SDK `CBaseWorldView::PushView`).
const CLIP_FUDGE: f32 = 2.;

/// A camera that draws the mirrored sky, or the world over it.
#[derive(Component)]
pub(crate) struct MirrorCamera {
    sky: bool,
}

/// What is mirrored this frame.
pub(super) struct Plan {
    /// The surface's height, and the place on it nearest to the eye.
    pub height: f32,
    pub near: Vec3,
    /// The part of the picture that it needs.
    pub window: Window,
    pub entities: bool,
    /// The 2D sky shows.
    pub sky: bool,
}

/// The eye mirrored in the plane at `height`, kept upright: its picture is upside down, and the
/// shader reads it at 1 - v.
fn mirrored(eye: &Transform, height: f32) -> Transform {
    let mirror = |v: Vec3| Vec3::new(v.x, -v.y, v.z);
    let at = eye.translation;
    let axes = Mat3::from_cols(
        mirror(*eye.right()),
        -mirror(*eye.up()),
        mirror(*eye.back()),
    );
    Transform {
        translation: Vec3::new(at.x, 2. * height - at.y, at.z),
        rotation: Quat::from_mat3(&axes).normalize(),
        scale: Vec3::ONE,
    }
}

/// The near plane that keeps only what lies above `clip`, for a camera below it.
fn clip_plane(camera: &Transform, clip: f32) -> Option<Vec4> {
    let below = camera.translation.y - clip;
    (below < 0.).then(|| (camera.rotation.inverse() * Vec3::Y).extend(below))
}

/// The main view's lens whatever the shape of the picture, which the look-up stretches back; it
/// looks through the window only.
#[derive(Clone, Debug, Default)]
struct Lens {
    whole: PerspectiveProjection,
    part: Mat4,
}

impl CameraProjection for Lens {
    fn get_clip_from_view(&self) -> Mat4 {
        self.part * self.whole.get_clip_from_view()
    }
    fn get_clip_from_view_for_sub(&self, sub_view: &SubCameraView) -> Mat4 {
        self.part * self.whole.get_clip_from_view_for_sub(sub_view)
    }
    fn update(&mut self, _width: f32, _height: f32) {}
    fn far(&self) -> f32 {
        self.whole.far()
    }
    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        self.whole.get_frustum_corners(z_near, z_far)
    }
}

/// The picture and its two cameras, off until water comes into sight.
pub(super) fn spawn(commands: &mut Commands, images: &mut Assets<Image>) -> Handle<Image> {
    let mut image = Image::new_target_texture(SIZE, SIZE, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        ..ImageSamplerDescriptor::linear()
    });
    let picture = images.add(image);
    for (sky, order, layer) in [(true, -6, 3), (false, -5, WORLD_LAYER)] {
        let mut camera = commands.spawn((
            crate::campaign::MapOwned,
            MirrorCamera { sky },
            crate::video::OwnTarget,
            Camera3d::default(),
            Camera {
                order,
                is_active: false,
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                // The world is drawn over the sky and written with it.
                output_mode: match sky {
                    true => CameraOutputMode::Skip,
                    false => CameraOutputMode::default(),
                },
                ..default()
            },
            RenderTarget::Image(picture.clone().into()),
            RenderLayers::layer(layer),
            crate::tonemap::PASSTHROUGH,
            bevy::camera::Exposure::default(),
            crate::tonemap::ToneMapped,
            Msaa::Off,
            crate::fog::disabled(),
            Projection::custom(Lens::default()),
            Transform::IDENTITY,
        ));
        if !sky {
            camera.insert(crate::visibility::PvsEye(Vec3::ZERO));
        }
    }
    picture
}

type Parts = (
    &'static MirrorCamera,
    &'static mut Camera,
    &'static mut Transform,
    &'static mut Projection,
    &'static mut RenderLayers,
    &'static mut DistanceFog,
    Option<&'static mut crate::visibility::PvsEye>,
);
pub(crate) type Cameras<'w, 's> =
    Query<'w, 's, Parts, (Without<crate::FlyCamera>, Without<crate::sky::SkyCamera>)>;

/// Points both cameras, or turns them off.
pub(super) fn aim(
    plan: Option<&Plan>,
    (eye, lens, fog): (&Transform, &PerspectiveProjection, &DistanceFog),
    cameras: &mut Cameras,
) {
    for (kind, mut camera, mut place, mut projection, mut layers, mut own_fog, pvs) in cameras {
        let plan = plan.filter(|plan| !kind.sky || plan.sky);
        if camera.is_active != plan.is_some() {
            camera.is_active = plan.is_some();
        }
        let Some(plan) = plan else { continue };
        let mirror = mirrored(eye, plan.height);
        let Projection::Custom(custom) = &mut *projection else {
            continue;
        };
        let Some(Lens { whole: own, part }) = custom.get_mut::<Lens>() else {
            continue;
        };
        camera.viewport = Some(plan.window.viewport());
        *part = plan.window.enlarge(SIZE);
        *own = PerspectiveProjection {
            near_clip_plane: PerspectiveProjection::default().near_clip_plane,
            ..lens.clone()
        };
        let Some(mut pvs) = pvs else {
            *place = Transform::from_rotation(mirror.rotation);
            own.far = crate::fog::FAR;
            continue;
        };
        own.near_clip_plane =
            clip_plane(&mirror, plan.height - CLIP_FUDGE).unwrap_or(own.near_clip_plane);
        *place = mirror;
        pvs.0 = plan.near + Vec3::Y;
        let shown = if plan.entities {
            RenderLayers::from_layers(&[0, 5, WORLD_LAYER])
        } else {
            RenderLayers::layer(WORLD_LAYER)
        };
        if *layers != shown {
            *layers = shown;
        }
        camera.clear_color = if plan.sky {
            ClearColorConfig::None
        } else {
            ClearColorConfig::Custom(Color::BLACK)
        };
        *own_fog = fog.clone();
        own_fog.directional_light_color = Color::NONE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mirrored_eye_looks_up_at_what_it_looked_down_on() {
        let eye = Transform::from_xyz(3., 50., 7.).looking_at(Vec3::new(3., 10., -33.), Vec3::Y);
        let mirror = mirrored(&eye, 10.);
        assert_eq!(mirror.translation, Vec3::new(3., -30., 7.));
        let (down, up) = (eye.forward(), mirror.forward());
        assert!((down.y + up.y).abs() < 1e-5 && (down.z - up.z).abs() < 1e-5);
        // Clipped at the surface: a place above it is in front of the plane, one below is not.
        let plane = clip_plane(&mirror, 10.).unwrap();
        let side = |at: Vec3| {
            let seen = mirror.to_matrix().inverse().transform_point3(at);
            plane.truncate().dot(seen) + plane.w
        };
        assert!(side(Vec3::new(3., 11., -40.)) > 0. && side(Vec3::new(3., 9., -40.)) < 0.);
        assert!(clip_plane(&eye, 10.).is_none());
    }
}
