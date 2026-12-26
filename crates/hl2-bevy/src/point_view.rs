//! One picture of the running map from any point, beside the player's view. A request
//! ([`PointViews::ask`]) puts up its cameras for a single frame, reads the image back without
//! waiting for it and sends it to who asked. Between requests there is no camera and no system
//! of this runs, so an unused service costs nothing.
//!
//! The view changes nothing in the game: it feeds neither the actors' potentially visible set
//! (`eyes::attention_pvs`) nor what follows the player's camera (portal windows, holograms).
//! It has no water reflection of its own, no bloom and no colour correction, and sprites,
//! ropes and particles face the player's camera.
use crate::{
    bevy_to_source, gameplay::Gameplay, sky::SkyFace, source_to_bevy, visibility::SourceVisibility,
};
use bevy::{
    camera::{Exposure, RenderTarget, visibility::RenderLayers},
    ecs::system::SystemParam,
    prelude::{
        App, Assets, Camera, Camera3d, ClearColorConfig, Color, Commands, Component, Entity,
        Handle, Image, IntoScheduleConfigs, Msaa, On, PerspectiveProjection, Plugin, Projection,
        Query, Res, ResMut, Resource, Transform, Update, Vec3, With, any_with_component, default,
    },
    render::{
        Render, RenderApp, RenderSystems,
        camera::CameraRenderGraph,
        extract_component::{ExtractComponent, ExtractComponentPlugin},
        gpu_readback::{ReadbackComplete, ReadbackOnce},
        render_resource::{PipelineCache, TextureFormat, TextureUsages},
    },
};
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

/// How long a picture may wait for its shaders before it is sent as it is.
const PATIENCE: Duration = Duration::from_secs(5);
/// How far the plain view draws, in units.
const PLAIN_FAR: f32 = 8192.;
/// The empty space of the plain view: unlike anything unlit or missing, so a gap is seen.
const PLAIN_SKY: Color = Color::srgb(0.42, 0.55, 0.68);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// The world in one pass on a flat sky: no fog, no exposure, no antialiasing.
    Plain,
    /// The player's rendering: both skies, fog and exposure.
    Full,
}

/// What to draw: a point and direction in Source units and radians (positive pitch looks up,
/// as `Simulation::view_angles`), and the image.
#[derive(Clone, Copy, Debug)]
pub struct PointView {
    pub origin: glam::Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Vertical field of view in radians.
    pub fov: f32,
    pub size: [u32; 2],
    pub quality: Quality,
}

/// The image of a [`PointView`]: sRGB with alpha, its rows padded as the graphics card wants.
pub struct Picture {
    pub size: [u32; 2],
    pub data: Vec<u8>,
    /// Whether every shader was ready; otherwise something may be missing from it.
    pub complete: bool,
    /// Frames drawn for it, more than one when shaders had to be prepared.
    pub frames: u32,
}

struct Request {
    view: PointView,
    reply: Sender<Picture>,
    frames: u32,
    since: Option<Instant>,
}

/// The requested pictures, drawn one after the other.
#[derive(Resource, Default)]
pub struct PointViews {
    waiting: VecDeque<Request>,
    current: Option<(Request, Arc<Shot>)>,
}

impl PointViews {
    /// Asks for a picture. `reply` is dropped unanswered when there is no map to draw.
    pub fn ask(&mut self, view: PointView, reply: Sender<Picture>) {
        self.waiting.push_back(Request {
            view,
            reply,
            frames: 0,
            since: None,
        });
    }
    fn busy(&self) -> bool {
        self.current.is_some() || !self.waiting.is_empty()
    }
}

/// What the render world and the readback report about one frame.
struct Shot {
    /// Shaders still being prepared after it was drawn; `NOT_DRAWN` until then.
    unprepared: AtomicUsize,
    data: std::sync::Mutex<Option<Vec<u8>>>,
}
const NOT_DRAWN: usize = usize::MAX;

/// On every camera of a point view, for its one frame.
#[derive(Component, Clone, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct PointCamera(Arc<Shot>);

/// The camera that draws the world of a point view, with its image's height in pixels.
#[derive(Component)]
pub(crate) struct PointWorldCamera(pub f32);

pub(crate) struct PointViewPlugin;
impl Plugin for PointViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PointViews>()
            .add_plugins(ExtractComponentPlugin::<PointCamera>::default())
            .add_systems(Update, update.run_if(|views: Res<PointViews>| views.busy()));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(
                Render,
                note_drawn
                    .run_if(any_with_component::<PointCamera>)
                    .in_set(RenderSystems::Cleanup),
            );
        }
    }
}

fn note_drawn(cameras: Query<&PointCamera>, cache: Res<PipelineCache>) {
    let waiting = cache.waiting_pipelines().count();
    for camera in &cameras {
        camera.0.unprepared.store(waiting, Relaxed);
    }
}

/// What a view takes from the running map.
#[derive(SystemParam)]
struct Surroundings<'w, 's> {
    game: Option<Res<'w, Gameplay>>,
    sky: Option<Res<'w, crate::sky::Sky>>,
    visibility: Option<ResMut<'w, SourceVisibility>>,
    faces: Query<'w, 's, &'static Transform, With<SkyFace>>,
    player: Query<'w, 's, &'static Msaa, With<crate::FlyCamera>>,
    console: Option<Res<'w, crate::ui_host::Console>>,
}

/// Takes the last frame's cameras down, answers or repeats its request, or starts the next.
fn update(
    mut commands: Commands,
    mut views: ResMut<PointViews>,
    mut images: ResMut<Assets<Image>>,
    mut around: Surroundings,
    cameras: Query<Entity, With<PointCamera>>,
) {
    for camera in &cameras {
        commands.entity(camera).try_despawn();
    }
    let next = match views.current.take() {
        Some((request, shot)) => match finish(request, &shot) {
            Progress::Waiting(request) => {
                views.current = Some((request, shot));
                return;
            }
            Progress::Again(request) => Some(request),
            Progress::Done => views.waiting.pop_front(),
        },
        None => views.waiting.pop_front(),
    };
    let Some(mut request) = next else {
        return;
    };
    if around.game.is_none() || around.visibility.is_none() {
        return;
    }
    request.frames += 1;
    request.since.get_or_insert_with(Instant::now);
    let shot = Arc::new(Shot {
        unprepared: NOT_DRAWN.into(),
        data: Default::default(),
    });
    let image = target(&mut commands, &mut images, request.view.size, &shot);
    spawn(&mut commands, &mut around, (&request.view, &shot, image));
    views.current = Some((request, shot));
}

enum Progress {
    Waiting(Request),
    Again(Request),
    Done,
}

/// Sends the picture that came back, unless it lacks something that a next one may have.
fn finish(request: Request, shot: &Shot) -> Progress {
    let late = request.since.is_some_and(|t| t.elapsed() > PATIENCE);
    let Some(data) = shot.data.lock().expect("point view").take() else {
        // Frames may stop for a while, as when the window is resized.
        return match late {
            true => Progress::Done,
            false => Progress::Waiting(request),
        };
    };
    let complete = shot.unprepared.load(Relaxed) == 0;
    if !complete && !late {
        return Progress::Again(request);
    }
    if shot.unprepared.load(Relaxed) != NOT_DRAWN {
        let _ = request.reply.send(Picture {
            size: request.view.size,
            data,
            complete,
            frames: request.frames,
        });
    }
    Progress::Done
}

fn target(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    [width, height]: [u32; 2],
    shot: &Arc<Shot>,
) -> Handle<Image> {
    let mut image = Image::new_target_texture(width, height, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);
    let shot = shot.clone();
    (commands.spawn(ReadbackOnce::texture(image.clone()))).observe(
        move |mut event: On<ReadbackComplete>, mut commands: Commands| {
            *shot.data.lock().expect("point view") = Some(std::mem::take(&mut event.data));
            commands.entity(event.entity).despawn();
        },
    );
    image
}

/// Puts the view's cameras up for the frame being made.
fn spawn(
    commands: &mut Commands,
    around: &mut Surroundings,
    (view, shot, image): (&PointView, &Arc<Shot>, Handle<Image>),
) {
    let (Some(game), Some(visibility)) = (&around.game, &mut around.visibility) else {
        return;
    };
    let direction = crate::coords::source_direction(view.yaw, view.pitch);
    let forward = glam::Vec3::from_array(direction.to_array());
    let looking = |at: glam::Vec3| {
        Transform::from_translation(source_to_bevy(Vec3::from_array(at.to_array())))
            .looking_to(source_to_bevy(direction), Vec3::Y)
    };
    let pvs = visibility.prepare_view(view.origin, forward);
    let full = view.quality == Quality::Full;
    let hdr = (around.console.as_ref()).is_none_or(|c| c.source.config.video.hdr.is_hdr());
    // The player's sample count, so that the full view draws with shaders already prepared.
    let samples = around.player.single().copied().unwrap_or(Msaa::Off);
    let camera = |order, clear_color, (near, far)| {
        (
            PointCamera(shot.clone()),
            crate::campaign::MapOwned,
            crate::video::OwnTarget,
            Camera3d::default(),
            bevy::light::cluster::ClusterConfig::Single,
            Camera {
                order,
                clear_color,
                msaa_writeback: bevy::camera::MsaaWriteback::Off,
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            crate::tonemap::PASSTHROUGH,
            if full { samples } else { Msaa::Off },
            Projection::Perspective(PerspectiveProjection {
                fov: view.fov,
                aspect_ratio: view.size[0] as f32 / view.size[1] as f32,
                near,
                far,
                ..default()
            }),
        )
    };
    let world = RenderLayers::layer(0).with(crate::rendering::water::WATER_LAYER);
    let mut clear = ClearColorConfig::Custom(if full { Color::BLACK } else { PLAIN_SKY });
    if full {
        let (faces, miniature) = around
            .sky
            .as_ref()
            .map_or((false, None), |sky| sky.sun_layers(view.origin));
        let faces = faces.then(|| around.faces.iter().next()).flatten();
        let skies = [
            faces.map(|t| (-9, 3, looking(source_point(t.translation)))),
            miniature.map(|eye| (-8, 4, looking(eye))),
        ];
        for (order, layer, transform) in skies.into_iter().flatten() {
            commands.spawn((
                camera(
                    order,
                    std::mem::replace(&mut clear, ClearColorConfig::None),
                    (0.1, 32000.),
                ),
                CameraRenderGraph::new(crate::rendering::simple_pass::Simple3d),
                RenderLayers::layer(layer),
                (
                    crate::fog::disabled_fog(),
                    Exposure::default(),
                    crate::tonemap::ToneMapped,
                ),
                transform,
            ));
        }
    }
    let far = if full { 32000. } else { PLAIN_FAR };
    let mut body = commands.spawn((
        camera(-7, clear, (1., far)),
        PointWorldCamera(view.size[1] as f32),
        looking(view.origin),
    ));
    match view.quality {
        Quality::Full => body.insert((
            world.with(5),
            crate::fog::of_world(game, forward, hdr),
            Exposure::default(),
            crate::tonemap::ToneMapped,
        )),
        Quality::Plain => body.insert((
            world,
            CameraRenderGraph::new(crate::rendering::simple_pass::Simple3d),
            crate::fog::disabled_fog(),
            Exposure {
                ev100: crate::tonemap::ev100(1.),
            },
        )),
    };
    if let Some(at) = pvs {
        body.insert(crate::visibility::PvsEye(at));
    }
}

fn source_point(at: Vec3) -> glam::Vec3 {
    glam::Vec3::from_array(bevy_to_source(at).to_array())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    fn request(waited: Duration) -> (Request, Receiver<Picture>) {
        let (reply, got) = channel();
        let view = PointView {
            origin: glam::Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            fov: 1.,
            size: [2, 1],
            quality: Quality::Plain,
        };
        let request = Request {
            view,
            reply,
            frames: 1,
            since: Some(Instant::now().checked_sub(waited).unwrap()),
        };
        (request, got)
    }

    fn shot(unprepared: usize, data: Option<Vec<u8>>) -> Shot {
        Shot {
            unprepared: unprepared.into(),
            data: data.into(),
        }
    }

    #[test]
    fn a_picture_waits_for_its_shaders_but_not_for_ever() {
        let image = || Some(vec![1; 8]);
        let (asked, got) = request(Duration::ZERO);
        let Progress::Waiting(asked) = finish(asked, &shot(NOT_DRAWN, None)) else {
            panic!("nothing came back yet");
        };
        let Progress::Again(asked) = finish(asked, &shot(3, image())) else {
            panic!("three shaders were missing");
        };
        assert!(got.try_recv().is_err());
        assert!(matches!(finish(asked, &shot(0, image())), Progress::Done));
        let picture = got.try_recv().unwrap();
        assert!(picture.complete && picture.data.len() == 8);

        let long = PATIENCE + Duration::from_secs(1);
        let (asked, got) = request(long);
        assert!(matches!(finish(asked, &shot(3, image())), Progress::Done));
        assert!(!got.try_recv().unwrap().complete);
        // Frames stopped: who asked hears that there is none.
        let (asked, got) = request(long);
        assert!(matches!(
            finish(asked, &shot(NOT_DRAWN, None)),
            Progress::Done
        ));
        assert!(got.try_recv().is_err());
    }

    #[test]
    fn it_runs_only_while_a_picture_is_wanted_and_without_a_map_there_is_none() {
        let mut app = App::new();
        app.init_resource::<PointViews>()
            .init_resource::<Assets<Image>>()
            .add_systems(Update, update.run_if(|views: Res<PointViews>| views.busy()));
        app.update();
        let (asked, got) = request(Duration::ZERO);
        let mut views = app.world_mut().resource_mut::<PointViews>();
        views.ask(asked.view, asked.reply);
        assert!(views.busy());
        app.update();
        assert!(!app.world().resource::<PointViews>().busy());
        assert!(got.recv().is_err(), "dropped unanswered");
    }
}
