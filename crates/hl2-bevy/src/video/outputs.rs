//! Only the last active game camera copies the shared intermediate image into the game frame: each
//! earlier camera's copy would be overwritten by the next one.
use super::{GameFrame, PresentCamera, apply_video_config_to_window};
use bevy::asset::Assets;
use bevy::ecs::query::Has;
use bevy::image::{Image, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::TextureFormat;
use bevy::window::{PrimaryWindow, Window};
use bevy::{
    camera::{Camera, CameraOutputMode, ClearColorConfig, RenderTarget},
    prelude::{Color, Query, Res, ResMut, UVec2, With, Without},
    render::render_resource::BlendState,
};
use hl2_ui::extensions::RenderBudget;

/// The 2D HUD/menu camera composited onto the game frame without MSAA.
#[derive(bevy::ecs::component::Component)]
pub struct HudCamera;

/// A camera that renders into its own image (a monitor's or the intro's camera view), not
/// into the game frame.
#[derive(bevy::ecs::component::Component)]
pub struct OwnTarget;

/// Every game camera, routed into the frame by `present_frame`.
pub(crate) type FrameCameras<'w, 's> = Query<
    'w,
    's,
    (&'static mut Camera, &'static mut RenderTarget),
    (Without<OwnTarget>, Without<PresentCamera>),
>;

/// A render-target image for the game frame, linearly filtered when scaled.
pub fn frame_image(resolution: UVec2, nearest: bool) -> Image {
    let size = resolution.max(UVec2::ONE);
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    image.sampler = frame_sampler(nearest);
    image
}

fn frame_sampler(nearest: bool) -> ImageSampler {
    ImageSampler::Descriptor(if nearest {
        ImageSamplerDescriptor::nearest()
    } else {
        ImageSamplerDescriptor::linear()
    })
}

/// Rewrites the frame's sampler only when the budget changed it: a rewrite re-creates the image.
pub(super) fn sync_frame_sampler(frame: &GameFrame, images: &mut Assets<Image>) {
    let wanted = frame_sampler(frame.budget.nearest);
    if images
        .get(&frame.image)
        .is_some_and(|image| image.sampler != wanted)
        && let Some(mut image) = images.get_mut(&frame.image)
    {
        image.sampler = wanted;
    }
}

pub(crate) fn apply_video_settings(
    mut sim: ResMut<crate::simulation::Simulation>,
    mut frame: Option<ResMut<GameFrame>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
) {
    // A budget changes without any window setting changing, so it does not wait for one.
    if let (Some(budget), Some(frame)) = (sim.pending_budget.take(), frame.as_deref_mut())
        && take_budget(frame, budget)
    {
        sync_frame_sampler(frame, &mut images);
    }
    let Some(cfg) = sim.pending_video_config.take() else {
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    apply_video_config_to_window(&mut window, &cfg, frame.as_deref_mut());
}

/// Whether the frame's budget changed.
fn take_budget(frame: &mut GameFrame, budget: RenderBudget) -> bool {
    let changed = frame.budget != budget;
    frame.budget = budget;
    changed
}

/// Whether a camera of `order` writes the frame when the active cameras end at `last`.
fn writes_frame(order: isize, last: isize) -> bool {
    order == last
}

pub(crate) type OutputCameras<'w, 's> = Query<
    'w,
    's,
    (&'static mut Camera, &'static RenderTarget, Has<HudCamera>),
    (Without<OwnTarget>, Without<PresentCamera>),
>;

/// Runs after everything that turns game cameras on and off.
pub(crate) fn skip_covered_outputs(mut cameras: OutputCameras, frame: Option<Res<GameFrame>>) {
    let Some(frame) = frame else {
        return;
    };
    let routed =
        |target: &RenderTarget| matches!(target, RenderTarget::Image(t) if t.handle == frame.image);
    // Hud2d draws directly onto the game frame after the last 3D pass copies into it.
    let last = cameras
        .iter()
        .filter(|(camera, target, is_hud)| !*is_hud && camera.is_active && routed(target))
        .map(|(camera, _, _)| camera.order)
        .max();
    for (mut camera, target, is_hud) in &mut cameras {
        if !camera.is_active || !routed(target) {
            continue;
        }
        if is_hud {
            let clear_color = if last.is_some() {
                ClearColorConfig::None
            } else {
                ClearColorConfig::Custom(Color::BLACK)
            };
            let same = matches!(
                (&camera.output_mode, &clear_color),
                (
                    CameraOutputMode::Write {
                        blend_state: None,
                        clear_color: ClearColorConfig::None,
                    },
                    ClearColorConfig::None
                ) | (
                    CameraOutputMode::Write {
                        blend_state: None,
                        clear_color: ClearColorConfig::Custom(_),
                    },
                    ClearColorConfig::Custom(_)
                )
            );
            if !same {
                camera.output_mode = CameraOutputMode::Write {
                    blend_state: None,
                    clear_color,
                };
            }
            continue;
        }
        let Some(last) = last else {
            continue;
        };
        let writes = writes_frame(camera.order, last);
        let correct = match camera.output_mode {
            CameraOutputMode::Skip => !writes,
            // Not just "not Skip": a camera that has always been last still has the default
            // mode, which Bevy alpha-blends, and opaque pixels keep a water depth in alpha.
            CameraOutputMode::Write { blend_state, .. } => {
                writes && blend_state == Some(BlendState::REPLACE)
            }
        };
        if !correct {
            camera.output_mode = if writes {
                // The copy replaces the frame: nothing beneath it was written this frame.
                CameraOutputMode::Write {
                    blend_state: Some(BlendState::REPLACE),
                    clear_color: ClearColorConfig::None,
                }
            } else {
                CameraOutputMode::Skip
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        ecs::system::RunSystemOnce,
        prelude::{Handle, World},
    };

    #[test]
    fn only_the_last_camera_writes_the_frame() {
        assert!(writes_frame(2, 2));
        assert!(!writes_frame(1, 2));
        assert!(!writes_frame(-2, 2));
    }

    /// The viewmodel camera first turns on with the default output mode when a weapon is picked
    /// up. Alpha-blended, its copy showed walls and props over a water plane as black.
    #[test]
    fn a_camera_that_becomes_last_replaces_the_frame() {
        let mut world = World::new();
        world.insert_resource(super::super::tests::frame(UVec2::new(64, 64)));
        let mut camera = |order, is_active| {
            let camera = Camera {
                order,
                is_active,
                ..Default::default()
            };
            let target = RenderTarget::Image(Handle::<Image>::default().into());
            world.spawn((camera, target)).id()
        };
        let (view, viewmodel) = (camera(0, true), camera(1, false));
        let mut run = |weapon: bool| {
            world.get_mut::<Camera>(viewmodel).unwrap().is_active = weapon;
            world.run_system_once(skip_covered_outputs).unwrap();
            [view, viewmodel].map(|e| world.get::<Camera>(e).unwrap().output_mode)
        };
        let replaces = |mode: &CameraOutputMode| {
            matches!(mode, CameraOutputMode::Write { blend_state, clear_color: ClearColorConfig::None }
                if *blend_state == Some(BlendState::REPLACE))
        };
        assert!(replaces(&run(false)[0]));
        for weapon in [true, false, true] {
            let modes = run(weapon);
            let (last, other) = (modes[usize::from(weapon)], modes[usize::from(!weapon)]);
            assert!(replaces(&last), "weapon {weapon}: {last:?}");
            if weapon {
                assert!(matches!(other, CameraOutputMode::Skip));
            }
        }
    }
}
