//! Screenshot readback for `--capture` and `--monitor-capture`: the observers that keep the captured images
//! in the run status, and saving them.
use crate::Status;
use bevy::{
    ecs::{observer::On, system::Res},
    image::Image,
    render::view::screenshot::ScreenshotCaptured,
};
use std::path::PathBuf;

pub(crate) fn capture_complete(event: On<ScreenshotCaptured>, status: Res<Status>) {
    let mut report = status.0.lock().expect("status lock");
    report.capture_completed = true;
    report.capture_size = Some([event.image.width(), event.image.height()]);
    report.captured_image = Some(event.image.clone());
}

pub(crate) fn monitor_capture_complete(event: On<ScreenshotCaptured>, status: Res<Status>) {
    let mut report = status.0.lock().expect("monitor capture");
    report.monitor_capture_completed = true;
    report.monitor_image = Some(event.image.clone());
}

/// Saves a screenshot as an unfiltered, uncompressed RGB PNG (`source_assets::png`): quick to
/// write and for the checks to read; returns the error, if any.
pub(crate) fn save_capture(image: Option<Image>, path: Option<&PathBuf>) -> Option<String> {
    let path = path?;
    let Some(image) = image else {
        return Some("screenshot readback did not finish".into());
    };
    let rgb = match image.try_into_dynamic() {
        Ok(image) => image.to_rgb8(),
        Err(error) => return Some(format!("screenshot conversion: {error}")),
    };
    match source_assets::png::encode_rgb(rgb.width(), rgb.height(), rgb.as_raw()) {
        Ok(png) => std::fs::write(path, png)
            .err()
            .map(|error| error.to_string()),
        Err(error) => Some(error),
    }
}

/// An observer saving its screenshot to `path` like `--capture` (see [`save_capture`]).
pub(crate) fn save_to(path: PathBuf) -> impl FnMut(On<ScreenshotCaptured>) {
    move |event: On<ScreenshotCaptured>| {
        if let Some(error) = save_capture(Some(event.image.clone()), Some(&path)) {
            bevy::log::error!("capture {}: {error}", path.display());
        }
    }
}

/// `--capture-every`: saves the frame as `<capture>-<seconds>s.png` each time the scene clock
/// passes another interval, so one run gives a time-lapse to set beside native frames.
pub(crate) fn timelapse(
    commands: &mut bevy::prelude::Commands,
    control: &mut crate::CaptureControl,
    (path, every): (&PathBuf, f64),
    scene_time: f64,
    source: impl Fn() -> bevy::render::view::screenshot::Screenshot,
) {
    if every <= 0.0 {
        return;
    }
    let interval = (scene_time / every).floor() as u64;
    if interval < control.next_timelapse {
        return;
    }
    control.next_timelapse = interval + 1;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    // Whole seconds keep their short names; shorter intervals name milliseconds too.
    let at = interval as f64 * every;
    let file = if every >= 1.0 {
        path.with_file_name(format!("{name}-{at:05.0}s.png"))
    } else {
        path.with_file_name(format!("{name}-{at:09.3}s.png"))
    };
    commands.spawn(source()).observe(save_to(file));
}

/// Diagnostic captures include the actual install frame, before any fixed simulation tick.
/// Ordinary play does no screenshot work. This exposes one-frame loading handoff regressions
/// that a movement-script capture, taken after the first tick, cannot observe.
pub(crate) fn installed_frame(commands: &mut bevy::prelude::Commands, capture: Option<&PathBuf>) {
    let Some(capture) = capture else {
        return;
    };
    let name = capture.file_stem().unwrap_or_default().to_string_lossy();
    let path = capture.with_file_name(format!("{name}-installed.png"));
    commands.queue(move |world: &mut bevy::prelude::World| {
        let Some(frame) = world.get_resource::<crate::video::GameFrame>() else {
            return;
        };
        let frame = frame.image.clone();
        world
            .spawn(bevy::render::view::screenshot::Screenshot::image(frame))
            .observe(save_to(path));
    });
}

/// `screenshot`: captures the next game frame (the window without one) and saves it on a
/// thread as `<map>_NNNN.png` in `screenshots/` beside the settings file (retail writes into the
/// game folder, which stays read-only here). The number is chosen when the shot is asked for,
/// after the last one this run took, and runtime extensions are told the path and size then
/// (`RuntimeExtension::screenshot`), while the frame they see is the one being captured.
pub(crate) fn console_screenshot(
    mut commands: bevy::prelude::Commands,
    (ui, game, sim): ShotScene,
    frame: Option<Res<crate::video::GameFrame>>,
    (window, camera): ShotViews,
    mut last: bevy::prelude::Local<Option<(String, u32)>>,
) {
    let Some(mut ui) = ui.filter(|ui| ui.screenshot_requested) else {
        return;
    };
    ui.screenshot_requested = false;
    let stem = ui
        .source
        .loaded_map
        .as_ref()
        .map_or_else(|| "screenshot".to_owned(), |map| map.map.clone());
    let folder = crate::console_log::settings_folder().join("screenshots");
    let from = match &*last {
        Some((last_stem, n)) if *last_stem == stem => n + 1,
        _ => 0,
    };
    let Some((path, n)) = numbered_path(&folder, &stem, from, |path| path.exists()) else {
        bevy::log::warn!("screenshot: {} is full", folder.display());
        return;
    };
    *last = Some((stem, n));
    let size = frame.as_ref().map_or_else(
        || {
            window
                .single()
                .map_or([0; 2], |w| [w.physical_width(), w.physical_height()])
        },
        |frame| frame.resolution.to_array(),
    );
    let source = frame.map_or_else(
        bevy::render::view::screenshot::Screenshot::primary_window,
        |frame| bevy::render::view::screenshot::Screenshot::image(frame.image.clone()),
    );
    let saved = path.clone();
    commands
        .spawn(source)
        .observe(move |event: On<ScreenshotCaptured>| {
            let (image, path) = (event.image.clone(), saved.clone());
            if let Err(error) =
                crate::priority::spawn_background("hl2-screenshot", move || save_shot(image, &path))
            {
                bevy::log::warn!("screenshot thread failed: {error}");
            }
        });
    if let Some(mut sim) = sim {
        let camera = camera
            .single()
            .ok()
            .and_then(|(at, projection)| crate::extensions::WorldView::of(at, projection));
        let shot = crate::extensions::Shot {
            path: &path,
            size,
            camera,
        };
        sim.notify_screenshot(game.map(|g| g.into_inner()), Some(&mut ui), &shot);
    }
}

/// The window (for its size without a game frame) and the world camera `screenshot` reads.
pub(crate) type ShotViews<'w, 's> = (
    bevy::prelude::Query<
        'w,
        's,
        &'static bevy::window::Window,
        bevy::prelude::With<bevy::window::PrimaryWindow>,
    >,
    bevy::prelude::Query<
        'w,
        's,
        (
            &'static bevy::prelude::GlobalTransform,
            &'static bevy::prelude::Projection,
        ),
        bevy::prelude::With<crate::FlyCamera>,
    >,
);

/// The resources `screenshot` reads.
pub(crate) type ShotScene<'w> = (
    Option<bevy::prelude::ResMut<'w, crate::ui_host::Console>>,
    Option<bevy::prelude::ResMut<'w, crate::gameplay::Gameplay>>,
    Option<bevy::prelude::ResMut<'w, crate::simulation::Simulation>>,
);

/// Saves `image` at `path`, making its folder.
fn save_shot(image: Image, path: &std::path::Path) {
    if let Some(folder) = path.parent()
        && let Err(error) = std::fs::create_dir_all(folder)
    {
        bevy::log::warn!("screenshot: {error}");
        return;
    }
    match save_capture(Some(image), Some(&path.to_path_buf())) {
        Some(error) => bevy::log::warn!("screenshot {}: {error}", path.display()),
        None => bevy::log::info!("Wrote {}", path.display()),
    }
}

/// The first free `<stem>_NNNN.png` in `folder` from number `from` on, and its number.
fn numbered_path(
    folder: &std::path::Path,
    stem: &str,
    from: u32,
    exists: impl Fn(&std::path::Path) -> bool,
) -> Option<(PathBuf, u32)> {
    // Old captures reserve their number too, so upgrading continues the sequence.
    (from..10_000).find_map(|n| {
        let path = folder.join(format!("{stem}_{n:04}.png"));
        (!exists(&path) && !exists(&folder.join(format!("{stem}{n:04}.png")))).then_some((path, n))
    })
}

#[test]
fn capture_numbers_continue_across_legacy_and_separated_names() {
    let folder = std::path::Path::new("screenshots");
    let next = numbered_path(folder, "d1_trainstation_02", 0, |path| {
        path.ends_with("d1_trainstation_020000.png")
            || path.ends_with("d1_trainstation_02_0001.png")
    });
    assert_eq!(next, Some((folder.join("d1_trainstation_02_0002.png"), 2)));
    let after = numbered_path(folder, "d1_trainstation_02", 3, |_| false);
    assert_eq!(after, Some((folder.join("d1_trainstation_02_0003.png"), 3)));
}
