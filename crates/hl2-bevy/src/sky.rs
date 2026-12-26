//! Ordered owned LDR background and miniature scenery, before playable-world depth.
use crate::{FlyCamera, assets::LoadedMap, bevy_to_source, rendering, source_to_bevy};
use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use source_assets::{
    bsp::{Bsp, SkyVisibility},
    sky::Skybox,
};

#[derive(Component)]
pub struct SkyCamera;
/// A 2D sky face; it follows the sky camera at FACE_DISTANCE.
#[derive(Component)]
pub struct SkyFace;
/// Any 2D or 3D skybox draw warmed behind the loading cover (O9).
#[derive(Component)]
pub(crate) struct SkyDraw;
/// How far out the 2D sky faces are from the sky camera (Source units).
pub(crate) const FACE_DISTANCE: f32 = 16000.;
#[derive(Resource)]
pub struct Sky {
    volume_fog: Vec<Option<crate::assets::water::Water>>,
    bsp: Bsp,
    background: Option<modkit_core::BackgroundCamera>,
    faces: serde_json::Value,
    visible: SkyVisibility,
    frames_2d: u64,
    frames_3d: u64,
    error: Option<String>,
    /// Extension-opened space, whose eye reads sky flags at its anchor (the leaf there is solid).
    opened: Vec<modkit_core::OpenedRegion>,
    /// Whether the visibility cluster last looked from sees into opened space.
    sees_opened: Option<(i16, bool)>,
}
pub(crate) fn scaled_eye(b: &modkit_core::BackgroundCamera, eye: glam::Vec3) -> glam::Vec3 {
    b.origin + eye / b.scale
}

impl Sky {
    /// Evaluate at the effects camera, which can differ from the player during an intro.
    pub(crate) fn sun_layers(&self, eye: glam::Vec3) -> (bool, Option<glam::Vec3>) {
        let visible = self.sky_at(eye).unwrap_or_default();
        let miniature = self
            .background
            .as_ref()
            .filter(|_| visible.sky_3d)
            .map(|b| scaled_eye(b, eye));
        (visible.background_visible(), miniature)
    }
    /// Whether the eye sees any sky and the map has 2D sky faces: a water reflection then
    /// draws the 2D skybox (the SDK's reflection view never draws the 3D one).
    pub fn draws_2d(&self) -> bool {
        self.visible.background_visible() && !self.faces.is_null()
    }
    /// The look of the water an eye is in, and the height of its surface.
    pub(crate) fn submerged(&self, eye: glam::Vec3) -> Option<(crate::assets::water::Water, f32)> {
        if self.volume_fog.is_empty() {
            return None;
        }
        let volume = self.bsp.water_volume(eye)?;
        let look = self.volume_fog.get(volume).copied().flatten()?;
        Some((look, self.bsp.water_height(volume)?))
    }
    pub fn new(
        bsp: Bsp,
        background: Option<modkit_core::BackgroundCamera>,
        sky: Option<&Skybox>,
        volume_fog: Vec<Option<crate::assets::water::Water>>,
    ) -> Self {
        Self {
            volume_fog,
            bsp,
            background,
            faces: sky.map_or(serde_json::Value::Null, faces_report),
            visible: SkyVisibility::default(),
            frames_2d: 0,
            frames_3d: 0,
            error: None,
            opened: Vec::new(),
            sees_opened: None,
        }
    }
    /// Reports these faces from now on; their draws are `spawn_skybox_faces`'s.
    pub(crate) fn show(&mut self, sky: &Skybox) {
        self.faces = faces_report(sky);
    }
    pub fn with_opened(mut self, opened: Vec<modkit_core::OpenedRegion>) -> Self {
        self.opened = opened;
        self
    }
    /// Which skies the leaf at `eye` shows; an eye in extension-opened space reads its anchor.
    /// An eye that sees such space sees the sky through it, which the map's leaves cannot tell.
    fn sky_at(&self, eye: glam::Vec3) -> anyhow::Result<SkyVisibility> {
        let at = modkit_core::OpenedRegion::leaf_point(&self.opened, eye);
        let mut visible = self.bsp.sky_visibility(at)?;
        if !visible.background_visible() && !self.opened.is_empty() {
            visible.sky_3d = at != eye || self.sees_opened(eye)?;
        }
        Ok(visible)
    }
    /// Whether the map's visibility data lets `eye` see one of the opened boxes.
    fn sees_opened(&self, eye: glam::Vec3) -> anyhow::Result<bool> {
        let cluster = self.bsp.cluster(eye)?;
        if let Some((_, sees)) = self.sees_opened.filter(|(c, _)| *c == cluster) {
            return Ok(sees);
        }
        for r in &self.opened {
            // The box was solid: what can be seen is the open space it borders.
            if self.bsp.bounds_in_pvs(eye, r.min - 1., r.max + 1.)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Follows the boxes opened since, and keeps the answer for the cluster `eye` is in: it is
    /// asked every frame and only changes with the cluster.
    fn follow(&mut self, opened: &[modkit_core::OpenedRegion], eye: glam::Vec3) {
        if self.opened != opened {
            self.opened = opened.to_vec();
            self.sees_opened = None;
        }
        if self.opened.is_empty() {
            return;
        }
        let Ok(cluster) = self.bsp.cluster(eye) else {
            return;
        };
        if self.sees_opened.is_none_or(|(c, _)| c != cluster) {
            self.sees_opened = None;
            let sees = self.sees_opened(eye).unwrap_or_default();
            self.sees_opened = Some((cluster, sees));
        }
    }
    pub fn bounds_in_pvs(
        &self,
        eye: glam::Vec3,
        mins: glam::Vec3,
        maxs: glam::Vec3,
    ) -> anyhow::Result<bool> {
        self.bsp.bounds_in_pvs(eye, mins, maxs)
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"ldr":self.faces,"leaf_visibility":self.visible,"frames_2d":self.frames_2d,
            "frames_3d":self.frames_3d,"visibility_error":self.error,
            "limitations":"LDR only; leaf eligibility and world-depth occlusion, not Source sky polygon masks/HDR"})
    }
}
fn faces_report(sky: &Skybox) -> serde_json::Value {
    let faces = sky.faces.iter().map(|f| {
        serde_json::json!({"suffix":f.suffix,"texture":f.texture,"width":f.image.width,
            "height":f.image.height,"uv_transform":f.transform.rows()})
    });
    serde_json::json!({"name":sky.name,"faces":faces.collect::<Vec<_>>()})
}
pub fn install(
    loaded: &LoadedMap,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<rendering::SourceMaterial>,
    images: &mut Assets<Image>,
    target: Option<&Handle<Image>>,
) {
    if let Some(sky) = &loaded.sky {
        spawn_skybox_faces(sky, commands, meshes, materials, images);
    }
    let target_comp = target
        .map(|t| RenderTarget::Image(t.clone().into()))
        .unwrap_or_default();
    // One camera draws the 2D sky faces (layer 3) and the miniature sky (layer 4) in one pass:
    // the faces sit FACE_DISTANCE out around it, behind every miniature-sky surface (checked by
    // source_assets' owned sky test), so a camera's whole fixed cost is not paid for six quads.
    commands.spawn((
        crate::campaign::MapOwned,
        Camera3d::default(),
        bevy::render::camera::CameraRenderGraph::new(crate::rendering::simple_pass::Simple3d),
        bevy::light::cluster::ClusterConfig::Single,
        Camera {
            order: -1,
            is_active: false,
            msaa_writeback: bevy::camera::MsaaWriteback::Off,
            ..default()
        },
        target_comp,
        RenderLayers::layer(4),
        SkyCamera,
        crate::fog::disabled_fog(),
        crate::tonemap::PASSTHROUGH,
        // Sky_HDR_DX9 and the miniature 3D skybox both end in TONEMAP_SCALE_LINEAR.
        bevy::camera::Exposure::default(),
        crate::tonemap::ToneMapped,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: 2. * ((75f32.to_radians() / 2.).tan() / (4. / 3.)).atan(),
            near: 0.1,
            far: 32000.,
            ..default()
        }),
        Transform::IDENTITY,
    ));
}

pub(crate) fn spawn_skybox_faces(
    sky: &Skybox,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<rendering::SourceMaterial>,
    images: &mut Assets<Image>,
) {
    let white = images.add(rendering::image(1, 1, vec![255; 4], false));
    let black_cube = images.add(rendering::black_cube());
    let white_bump_array = rendering::fallback_bump_array(images);
    for (face, data) in sky.faces.iter().enumerate() {
        let corners = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)];
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            corners
                .iter()
                .map(|&(s, t)| {
                    source_to_bevy(
                        Vec3::from_array(source_assets::sky::face_vector(face, s, t).to_array())
                            * FACE_DISTANCE,
                    )
                    .to_array()
                })
                .collect::<Vec<_>>(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 4]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; 4]);
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_UV_0,
            corners
                .iter()
                .map(|&(s, t)| source_assets::sky::face_uv(s, t, data.transform).to_array())
                .collect::<Vec<_>>(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; 4]);
        mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        // HDR faces are linear RGBA16F, drawn through the shader's linear-base path
        // (parameters.w = -2 with a white second texture), times the tonemap scale.
        let (base, linear) = if let Some(hdr) = &data.hdr {
            let image = Image::new(
                bevy::render::render_resource::Extent3d {
                    width: hdr.width.into(),
                    height: hdr.height.into(),
                    depth_or_array_layers: 1,
                },
                bevy::render::render_resource::TextureDimension::D2,
                hdr.rgba.iter().flat_map(|t| t.to_le_bytes()).collect(),
                bevy::render::render_resource::TextureFormat::Rgba16Float,
                RenderAssetUsages::RENDER_WORLD,
            );
            (images.add(image), true)
        } else {
            let trilinear = hl2_ui::config::Filtering::Trilinear;
            let image = rendering::texture_image(&data.image, false, true, trilinear);
            (images.add(image), false)
        };
        commands.spawn((
            crate::campaign::MapOwned,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(face_material(
                base,
                linear,
                (&white, &black_cube, &white_bump_array),
            ))),
            Transform::IDENTITY,
            RenderLayers::layer(3),
            SkyFace,
            SkyDraw,
        ));
    }
}
type SkyCameras<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Camera,
        &'static mut Projection,
        &'static mut RenderLayers,
    ),
    (With<SkyCamera>, Without<FlyCamera>),
>;
type SkyFaces<'w, 's> =
    Query<'w, 's, &'static mut Transform, (With<SkyFace>, Without<SkyCamera>, Without<FlyCamera>)>;

pub fn present(
    mut sky: ResMut<Sky>,
    game: Option<Res<crate::gameplay::Gameplay>>,
    frame: Option<Res<crate::video::GameFrame>>,
    warmup: Option<Res<crate::rendering::variant_warmup::VariantWarmup>>,
    mut world: Query<(&Transform, &mut Camera, &Projection), With<FlyCamera>>,
    mut backgrounds: SkyCameras,
    mut faces: SkyFaces,
) {
    let Ok((world_transform, mut world_camera, world_projection)) = world.single_mut() else {
        return;
    };
    let eye = glam::Vec3::from_array(bevy_to_source(world_transform.translation).to_array());
    if let Some(game) = game {
        sky.follow(&game.world.opened, eye);
    }
    sky.visible = match sky.sky_at(eye) {
        Ok(v) => v,
        Err(e) => {
            if sky.error.is_none() {
                sky.error = Some(format!("{e:#}"));
            }
            SkyVisibility::default()
        }
    };
    let flat = frame.as_ref().and_then(|f| f.budget.flat_sky);
    let visible_2d = flat.is_none() && sky.visible.background_visible() && !sky.faces.is_null();
    let visible_3d = flat.is_none() && sky.visible.sky_3d && sky.background.is_some();
    let warming = warmup.is_some_and(|w| w.active());
    let draw_2d = visible_2d || (warming && flat.is_none() && !sky.faces.is_null());
    let draw_3d = visible_3d || (warming && flat.is_none() && sky.background.is_some());
    world_camera.clear_color = if let Some([r, g, b]) = flat {
        ClearColorConfig::Custom(Color::linear_rgb(r, g, b))
    } else if visible_2d || visible_3d {
        ClearColorConfig::None
    } else {
        ClearColorConfig::Default
    };
    sky.frames_2d += u64::from(visible_2d);
    sky.frames_3d += u64::from(visible_3d);
    for (mut transform, mut camera, mut projection, mut layers) in &mut backgrounds {
        // Follow scripted world FOV changes; keep the sky's own clip planes.
        if let (Projection::Perspective(sky_p), Projection::Perspective(world_p)) =
            (&mut *projection, world_projection)
            && sky_p.fov != world_p.fov
        {
            sky_p.fov = world_p.fov;
        }
        if frame.as_ref().is_some_and(|f| f.suspended > 0) {
            camera.is_active = false;
            continue;
        }
        // Each sky draws only while the BSP allows it or during post-install warm-up (O9): 2D
        // faces on layer 3, the miniature sky on layer 4, behind them nothing (the pass clears).
        camera.is_active = draw_2d || draw_3d;
        let wanted = sky_layers(draw_2d, draw_3d);
        if *layers != wanted {
            *layers = wanted;
        }
        transform.rotation = world_transform.rotation;
        let at = match (&sky.background, draw_3d) {
            (Some(b), true) => source_to_bevy(Vec3::from_array(scaled_eye(b, eye).to_array())),
            _ => Vec3::ZERO,
        };
        transform.translation = at;
        // The faces stay centred on the camera, so they sit FACE_DISTANCE out in every view.
        for mut face in &mut faces {
            if face.translation != at {
                face.translation = at;
            }
        }
    }
}

/// The sky camera's layers for the skies the BSP allows this frame.
fn sky_layers(visible_2d: bool, visible_3d: bool) -> RenderLayers {
    let mut layers = RenderLayers::none();
    if visible_2d {
        layers = layers.with(3);
    }
    if visible_3d {
        layers = layers.with(4);
    }
    layers
}

/// A 2D sky face's material: its texture unlit (`linear`: already linear HDR), no flashlight.
fn face_material(
    base: Handle<Image>,
    linear: bool,
    (white, black_cube, white_bump_array): (&Handle<Image>, &Handle<Image>, &Handle<Image>),
) -> rendering::SourceMaterial {
    rendering::SourceMaterial {
        parameters: Vec4::new(0., 1., 0., if linear { -2. } else { 0. }),
        base,
        lightmap: white.clone(),
        lightmap_bump: white_bump_array.clone(),
        iris: white.clone(),
        detail: white.clone(),
        lighting: rendering::ModelLighting {
            params: Vec4::W,
            ..Default::default()
        },
        flashlight: white.clone(),
        envmap: black_cube.clone(),
        // Bit 32 ($nofog): 2D skybox faces are behind 3D-skybox fog and must stay crisp.
        envmap_saturation: Vec4::new(0., 0., 0., 32.),
        envmap_mask: white.clone(),
        two_sided: true,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderLayers, Sky, SkyCamera, present, sky_layers};
    use crate::{FlyCamera, rendering::variant_warmup::VariantWarmup};
    use bevy::{
        ecs::system::RunSystemOnce,
        prelude::{Camera, ClearColorConfig, Projection, Transform, World},
    };
    use source_assets::bsp::Bsp;

    #[test]
    fn the_sky_pass_draws_only_the_skies_the_bsp_allows() {
        assert_eq!(sky_layers(true, true), RenderLayers::from_layers(&[3, 4]));
        assert_eq!(sky_layers(true, false), RenderLayers::layer(3));
        assert_eq!(sky_layers(false, true), RenderLayers::layer(4));
        assert_eq!(sky_layers(false, false), RenderLayers::none());
    }

    /// The sky shows through an opened box to the eyes the map's data lets see it, and only to
    /// them: checked from points of a map whose leaves there show no sky.
    #[test]
    #[ignore = "needs the owned game"]
    fn an_opened_box_shows_the_sky_to_those_who_can_see_it() {
        use source_assets::{install, vpk::Vfs};
        let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
        let data = vfs.read("maps/d1_canals_03.bsp").unwrap().unwrap();
        let mut sky = Sky::new(Bsp::parse(&data).unwrap(), None, None, Vec::new());
        let shown = |sky: &Sky, at| sky.sky_at(at).unwrap().background_visible();
        let grid = (0..64 * 64 * 16).map(|i| glam::IVec3::new(i % 64, i / 64 % 64, i / 4096));
        let points = grid.map(|g| (g - glam::IVec3::new(32, 32, 12)).as_vec3() * 96.);
        let dark = |p: &glam::Vec3| sky.bsp.cluster(*p).unwrap() >= 0 && !shown(&sky, *p);
        let rooms: Vec<_> = points.filter(dark).collect();
        let opened = modkit_core::OpenedRegion {
            min: rooms[0] - 8.,
            max: rooms[0] + 8.,
            anchor: rooms[0],
        };
        sky.follow(&[opened], rooms[0]);
        assert!(shown(&sky, rooms[0]));
        let seen = rooms.iter().filter(|p| shown(&sky, **p)).count();
        println!("{seen} of {} skyless points see the box", rooms.len());
        assert!(seen < rooms.len(), "the others stay as they were");
        for &at in &rooms {
            let before = shown(&sky, at);
            sky.follow(&[opened], at);
            assert_eq!(shown(&sky, at), before, "the kept answer is the same");
        }
        sky.follow(&[], rooms[0]);
        assert!(!shown(&sky, rooms[0]));
    }

    #[test]
    fn indoor_spawn_warms_sky_camera_without_changing_world_clear_or_counts() {
        let mut world = World::new();
        let mut sky = Sky::new(
            Bsp::empty(),
            Some(modkit_core::BackgroundCamera {
                origin: glam::Vec3::new(0., 0., 160.),
                scale: 16.,
            }),
            None,
            Vec::new(),
        );
        sky.faces = serde_json::json!({"name": "test_sky"});
        world.insert_resource(sky);
        world.insert_resource(VariantWarmup::new());
        let world_cam = world
            .spawn((
                FlyCamera,
                Camera::default(),
                Projection::default(),
                Transform::IDENTITY,
            ))
            .id();
        let sky_cam = world
            .spawn((
                SkyCamera,
                Camera {
                    is_active: false,
                    ..Default::default()
                },
                Projection::default(),
                Transform::IDENTITY,
                RenderLayers::none(),
            ))
            .id();

        world.run_system_once(present).unwrap();
        assert!(world.get::<Camera>(sky_cam).unwrap().is_active);
        assert_eq!(
            world.get::<RenderLayers>(sky_cam).unwrap(),
            &RenderLayers::from_layers(&[3, 4])
        );
        assert!(matches!(
            world.get::<Camera>(world_cam).unwrap().clear_color,
            ClearColorConfig::Default
        ));
        let sky_res = world.resource::<Sky>();
        assert_eq!(sky_res.frames_2d, 0);
        assert_eq!(sky_res.frames_3d, 0);

        world.remove_resource::<VariantWarmup>();
        world.run_system_once(present).unwrap();
        assert!(!world.get::<Camera>(sky_cam).unwrap().is_active);
        assert_eq!(
            world.get::<RenderLayers>(sky_cam).unwrap(),
            &RenderLayers::none()
        );
    }
}
