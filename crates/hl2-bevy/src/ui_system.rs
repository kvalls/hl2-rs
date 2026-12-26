//! User interface interaction, canvas viewport management, and menu hit testing.

use crate::video::VideoViewport;
use bevy::{
    app::AppExit,
    ecs::message::{MessageReader, MessageWriter},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryMonitor, PrimaryWindow, Window},
};

mod native_text;

/// Maps a window cursor position in logical window coordinates to UI canvas coordinates
/// (game-frame pixels), offsetting for letterbox/pillarbox black stripes, scaling from the
/// presented size to the frame resolution and filtering out positions outside the frame.
pub fn cursor_to_canvas(
    cursor_pos: Option<Vec2>,
    viewport: Option<&VideoViewport>,
    window: &Window,
) -> Option<glam::Vec2> {
    source_ui::viewport::cursor_to_canvas(
        cursor_pos.map(|p| glam::Vec2::new(p.x, p.y)),
        viewport.map(|v| v.bounds()).as_ref(),
        glam::Vec2::new(window.width(), window.height()),
    )
}

/// Resizes the UI canvas to the game-frame resolution it is drawn into.
pub fn resize_canvas(
    canvas: &source_ui::canvas::Canvas,
    viewport: Option<&VideoViewport>,
    window: &Window,
) {
    source_ui::viewport::resize_canvas(
        canvas,
        viewport.map(|v| v.bounds()).as_ref(),
        glam::Vec2::new(window.width(), window.height()),
    );
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct UiInputSet;

/// Gives the Options dialog the display's resolutions each time it opens or the window is resized,
/// whatever triggered it (pointer, keyboard or a scripted replay).
pub fn refresh_display_modes(
    mut was_options: Local<bool>,
    windows: Query<Ref<Window>, With<PrimaryWindow>>,
    monitors: Query<&bevy::window::Monitor, With<PrimaryMonitor>>,
    options: Option<Res<crate::Options>>,
    ui: Option<ResMut<crate::ui_host::Console>>,
) {
    let Some(mut ui) = ui else {
        return;
    };
    let is_options = ui.source.options_open();
    let opened = is_options && !*was_options;
    *was_options = is_options;
    if is_options
        && let Ok(window) = windows.single()
        && (opened || window.is_changed())
    {
        let fake = options.as_ref().and_then(|o| o.fake_monitor.as_ref());
        ui.source
            .set_display_modes(crate::video::display::modes(&monitors, &window, fake));
    }
}

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, refresh_display_modes);
        #[cfg(target_os = "macos")]
        app.add_systems(
            Last,
            native_text::end_composition_on_close.before(bevy::window::close_when_requested),
        );
        app.add_systems(
            RunFixedMainLoop,
            update_ui
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .in_set(UiInputSet)
                .before(crate::simulation::MovementControlsSet),
        );
    }
}

type UiInputDevices<'w, 's> = (
    Res<'w, ButtonInput<KeyCode>>,
    Res<'w, ButtonInput<MouseButton>>,
    MessageReader<'w, 's, bevy::window::WindowEvent>,
    MessageReader<'w, 's, bevy::input::mouse::MouseWheel>,
    (Option<Res<'w, Time<Real>>>, Option<Res<'w, Time<Virtual>>>),
    Option<ResMut<'w, bevy::clipboard::Clipboard>>,
);

type UiWindow<'w, 's> =
    Query<'w, 's, (Entity, &'static mut Window, &'static mut CursorOptions), With<PrimaryWindow>>;

#[allow(clippy::too_many_arguments)]
pub fn update_ui(
    (keys, buttons, mut characters, mut wheels, (real_time, game_time), mut clipboard): UiInputDevices,
    mut windows: UiWindow,
    video_viewport: Option<Res<VideoViewport>>,
    mut sim: ResMut<crate::simulation::Simulation>,
    mut game: Option<ResMut<crate::gameplay::Gameplay>>,
    mut exit: MessageWriter<AppExit>,
    mut ui: Option<ResMut<crate::ui_host::Console>>,
    mut global_volume: Option<ResMut<bevy::audio::GlobalVolume>>,
) {
    let Ok((window_id, mut window, mut cursor)) = windows.single_mut() else {
        return;
    };
    let text = native_text::read(characters.read(), window_id, window.ime_enabled);
    let wheel = crate::ui_host::wheel_steps(wheels.read());
    // The UI clock runs every frame, also while a script drives the input (a keep-video
    // confirmation reverts at its timeout).
    if let (Some(ui), Some(game), Some(now)) = (
        ui.as_deref_mut(),
        game.as_deref_mut(),
        ui_clock(sim.scripted(), real_time.as_deref(), game_time.as_deref()),
    ) {
        tick_console(&mut sim, ui, game, now);
        sync_master_volume(global_volume.as_mut(), &ui.source.config);
    }
    if sim.scripted() {
        return;
    }
    sim.transition = false;
    let cancel_selection = keys.just_pressed(KeyCode::Escape)
        && !sim.paused
        && game.as_ref().is_some_and(|g| g.selection.pending.is_some());
    if cancel_selection && let Some(game) = game.as_deref_mut() {
        game.actions.push(crate::gameplay::Action::Cancel);
    }
    sim.input_claims = crate::extensions::InputClaims::of_console(ui.as_deref());
    macro_rules! extension_input {
        () => {
            crate::extensions::UiInput {
                keys: &keys,
                buttons: &buttons,
                text: &text,
                wheel,
                delta: real_time.as_deref().map_or(0., |time| time.delta_secs()),
                window: &window,
                cursor: &cursor,
                selection_cancelled: cancel_selection,
            }
        };
    }
    let extension_input = extension_input!();
    sim.with_extensions(|extension, simulation| {
        extension.ui_before(
            &mut crate::extensions::Context {
                simulation,
                gameplay: game.as_deref_mut(),
                console: ui.as_deref_mut(),
            },
            &extension_input,
        )
    });
    let cancel_selection = cancel_selection || sim.input_claims.escape;
    let overlay_open = sim.input_claims.pointer;
    if let Some(ui) = ui.as_deref_mut() {
        let before = (ui.source.mode(), ui.source.live_console_open());
        resize_canvas(&ui.source.canvas, video_viewport.as_deref(), &window);
        if keys.just_pressed(KeyCode::Escape) && !cancel_selection {
            ui.source.escape_pressed();
        }
        if keys.just_released(KeyCode::Escape) {
            ui.source.escape_released();
        }
        if keys.just_pressed(KeyCode::Backquote) {
            ui.source.toggle();
        }
        if (ui.source.mode(), ui.source.live_console_open()) == before
            && let Some(game) = game.as_deref_mut()
        {
            let pointer =
                cursor_to_canvas(window.cursor_position(), video_viewport.as_deref(), &window);
            if buttons.just_pressed(MouseButton::Left) {
                debug!(
                    "[ui] click cursor={:?} window={}x{} (scale {}) focused={} viewport={:?} -> canvas {:?} mode={:?}",
                    window.cursor_position(),
                    window.width(),
                    window.height(),
                    window.scale_factor(),
                    window.focused,
                    video_viewport.as_deref().map(|v| v.bounds()),
                    pointer,
                    ui.source.mode()
                );
            }
            let modifiers = crate::ui_host::modifiers(&keys);
            let wants_paste = modifiers.paste
                || buttons.just_released(MouseButton::Left)
                    && ui.source.clipboard_paste_at(pointer);
            let paste = read_clipboard(clipboard.as_deref_mut(), wants_paste);
            let bg_debug = ui.source.presentation.capture_menu_navigation
                && ui.source.mode() != hl2_ui::console::Mode::Console;
            let input = prepare_ui_input(UiInputContext {
                keys: &keys,
                buttons: &buttons,
                wheel,
                modifiers: &modifiers,
                pointer,
                text: text.clone(),
                paste,
                time: real_time.as_deref().map(Time::elapsed_secs_f64),
                bg_debug,
            });
            let effects = ui.source.input(&input);
            if let Some(copied) = ui.source.take_copied()
                && let Some(clipboard) = clipboard.as_deref_mut()
                && let Err(error) = clipboard.set_text(copied)
            {
                warn!("[ui] console copy failed: {error:?}");
            }
            sim.console_effects(ui, game, effects);
            sync_master_volume(global_volume.as_mut(), &ui.source.config);
        }
        // Applied video settings (`sim.pending_video_config`) are carried out by
        // `video::apply_video_settings`.
        native_text::sync_console_focus(&mut window, &ui.source);
        sim.transition = ui.source.mode() != before.0;
        sim.paused = ui.source.paused();
        capture_pointer(&mut sim, ui, (&mut cursor, &window), (&keys, &buttons));
        if ui.quit_requested {
            exit.write(AppExit::Success);
        }
    } else {
        let cfg = ui.as_ref().map(|u| &u.source.config);
        if keys.just_pressed(KeyCode::Escape) && !cancel_selection {
            sim.transition = !sim.paused;
            sim.paused = true;
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
            sim.jump_suppressed |= crate::input::action_pressed("+jump", &keys, &buttons, cfg);
        } else if buttons.just_pressed(MouseButton::Left) && (sim.paused || !overlay_open) {
            sim.transition = sim.paused || cursor.grab_mode == CursorGrabMode::None;
            if sim.transition {
                sim.jump_suppressed |= crate::input::action_pressed("+jump", &keys, &buttons, cfg);
            }
            sim.paused = false;
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
        }
    }
    let extension_input = extension_input!();
    sim.with_extensions(|extension, simulation| {
        extension.ui_after(
            &mut crate::extensions::Context {
                simulation,
                gameplay: game.as_deref_mut(),
                console: ui.as_deref_mut(),
            },
            &extension_input,
        )
    });
}

/// Locks the cursor for play and frees it for a menu, or for what claimed the pointer: there the
/// right button locks it to look around, unless the live console has it (its Edit menu). The
/// game goes on without the window focus: the cursor is free until the focus is back.
fn capture_pointer(
    sim: &mut crate::simulation::Simulation,
    ui: &crate::ui_host::Console,
    (cursor, window): (&mut CursorOptions, &Window),
    (keys, buttons): (&ButtonInput<KeyCode>, &ButtonInput<MouseButton>),
) {
    let live = ui.source.live_console_open();
    let overlay_open = live || sim.input_claims.pointer;
    let cfg = Some(&ui.source.config);
    if sim.transition || sim.paused {
        cursor.grab_mode = if sim.paused {
            CursorGrabMode::None
        } else {
            CursorGrabMode::Locked
        };
        cursor.visible = sim.paused;
        sim.jump_suppressed |= crate::input::action_pressed("+jump", keys, buttons, cfg);
    } else if !sim.paused
        && !overlay_open
        && buttons.just_pressed(MouseButton::Left)
        && cursor.grab_mode == CursorGrabMode::None
    {
        sim.transition = true;
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        sim.jump_suppressed |= crate::input::action_pressed("+jump", keys, buttons, cfg);
    }
    let free = overlay_open || !window.focused;
    if !sim.paused {
        if free {
            let look = window.focused && !live && buttons.pressed(MouseButton::Right);
            let grab = if look {
                CursorGrabMode::Locked
            } else {
                CursorGrabMode::None
            };
            if cursor.grab_mode != grab {
                cursor.grab_mode = grab;
                cursor.visible = grab == CursorGrabMode::None;
            }
        } else if sim.pointer_capture_was_active {
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
        }
    }
    sim.pointer_capture_was_active = free;
}

struct UiInputContext<'a> {
    keys: &'a ButtonInput<KeyCode>,
    buttons: &'a ButtonInput<MouseButton>,
    wheel: f32,
    modifiers: &'a crate::ui_host::Modifiers,
    pointer: Option<glam::Vec2>,
    text: String,
    paste: Option<String>,
    time: Option<f64>,
    bg_debug: bool,
}

/// The UI clock in seconds: real time for a person, whatever the game's speed; a script's own
/// time while one plays, so a timeout comes at the same tick however fast the replay runs.
fn ui_clock(
    scripted: bool,
    real: Option<&Time<Real>>,
    game: Option<&Time<Virtual>>,
) -> Option<f64> {
    match (scripted, game) {
        (true, Some(game)) => Some(game.elapsed_secs_f64()),
        _ => real.map(Time::elapsed_secs_f64),
    }
}

/// One console tick: the UI clock and the command buffer's due commands, plus a finished
/// `exec` read (its file's commands run before the commands it held).
fn tick_console(
    sim: &mut crate::simulation::Simulation,
    ui: &mut crate::ui_host::Console,
    game: &mut crate::gameplay::Gameplay,
    now: f64,
) {
    let mut effects = ui.source.tick(now);
    if let Some(result) = ui.take_finished_exec() {
        effects.extend(ui.source.complete_exec(result));
    }
    if !effects.is_empty() {
        sim.console_effects(ui, game, effects);
    }
}

/// Bevy's master gain follows the stored `volume`, whichever path changed it (the Options
/// dialog, a typed command, a buffered or exec'd one). It compares through a read so an
/// unchanged volume does not mark the resource changed.
fn sync_master_volume(
    global: Option<&mut ResMut<bevy::audio::GlobalVolume>>,
    config: &hl2_ui::config::Config,
) {
    let want = bevy::audio::Volume::Linear(config.audio.volume);
    if let Some(global) = global
        && global.volume != want
    {
        **global = bevy::audio::GlobalVolume::from(want);
    }
}

fn read_clipboard(
    clipboard: Option<&mut bevy::clipboard::Clipboard>,
    requested: bool,
) -> Option<String> {
    if !requested {
        return None;
    }
    // Desktop clipboards answer immediately. Do not wait on an asynchronous backend.
    clipboard?.fetch_text().poll_result()?.ok()
}

fn prepare_ui_input(ctx: UiInputContext) -> source_ui::input::Input {
    let mut ui_keys = crate::ui_host::keys(ctx.keys);
    let mut ui_held_keys = crate::ui_host::held_keys(ctx.keys);
    let input_text = if ctx.modifiers.ctrl || ctx.modifiers.command {
        String::new()
    } else if ctx.bg_debug {
        ctx.text
            .chars()
            .filter(|&c| !matches!(c, ',' | '.' | '[' | ']' | '-' | '0'..='4'))
            .collect()
    } else {
        ctx.text
    };
    if ctx.bg_debug {
        for k in [
            source_ui::input::Key::Up,
            source_ui::input::Key::Down,
            source_ui::input::Key::Left,
            source_ui::input::Key::Right,
        ] {
            ui_keys.remove(&k);
            ui_held_keys.remove(&k);
        }
    }
    source_ui::input::Input {
        text: input_text,
        ctrl: ctx.modifiers.ctrl,
        shift: ctx.modifiers.shift,
        alt: ctx.modifiers.alt,
        command: ctx.modifiers.command,
        paste: ctx.paste,
        copy: ctx.modifiers.copy,
        cut: ctx.modifiers.cut,
        undo: ctx.modifiers.undo,
        select_all: ctx.modifiers.select_all,
        keys: ui_keys,
        held_keys: ui_held_keys,
        pointer: ctx.pointer,
        click: ctx.buttons.just_pressed(MouseButton::Left),
        held: ctx.buttons.pressed(MouseButton::Left),
        released: ctx.buttons.just_released(MouseButton::Left),
        right_click: ctx.buttons.just_pressed(MouseButton::Right),
        wheel: ctx.wheel,
        binding_keys: crate::ui_host::binding_keys(ctx.keys, ctx.buttons, ctx.wheel),
        time: ctx.time,
    }
}

#[cfg(test)]
mod live_console_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn cursor_to_canvas_maps_inside_letterbox_viewport() {
        let window = Window {
            resolution: bevy::window::WindowResolution::new(1920, 1080),
            ..default()
        };
        let viewport = VideoViewport {
            target_resolution: UVec2::new(1024, 768),
            physical_rect: bevy::camera::Viewport {
                physical_position: UVec2::new(240, 0),
                physical_size: UVec2::new(1440, 1080),
                depth: 0.0..1.0,
            },
            logical_offset: Vec2::new(240.0, 0.0),
            logical_size: Vec2::new(1440.0, 1080.0),
        };

        // Click at top-left of the 4:3 area on screen (x=240, y=0) -> frame pixel (0, 0)
        let p = cursor_to_canvas(Some(Vec2::new(240.0, 0.0)), Some(&viewport), &window);
        assert_eq!(p, Some(glam::Vec2::new(0.0, 0.0)));

        // Click in the center of the 4:3 area (x=960, y=540) -> centre of the 1024x768 frame
        let p_center = cursor_to_canvas(Some(Vec2::new(960.0, 540.0)), Some(&viewport), &window);
        assert_eq!(p_center, Some(glam::Vec2::new(512.0, 384.0)));

        // Click in black stripe on the left (x=100 < 240) -> None
        let p_left_stripe =
            cursor_to_canvas(Some(Vec2::new(100.0, 500.0)), Some(&viewport), &window);
        assert_eq!(p_left_stripe, None);

        // Click in black stripe on the right (x=1700 > 1680) -> None
        let p_right_stripe =
            cursor_to_canvas(Some(Vec2::new(1700.0, 500.0)), Some(&viewport), &window);
        assert_eq!(p_right_stripe, None);
    }

    #[test]
    fn cursor_to_canvas_consistent_across_window_modes_and_scale() {
        let mut window = Window {
            resolution: bevy::window::WindowResolution::new(1280, 720),
            ..default()
        };
        let viewport = VideoViewport {
            target_resolution: UVec2::new(1280, 720),
            physical_rect: bevy::camera::Viewport {
                physical_position: UVec2::ZERO,
                physical_size: UVec2::new(1280, 720),
                depth: 0.0..1.0,
            },
            logical_offset: Vec2::ZERO,
            logical_size: Vec2::new(1280.0, 720.0),
        };

        // Inner client coordinates directly at (100, 200) -> (100, 200)
        let p = cursor_to_canvas(Some(Vec2::new(100.0, 200.0)), Some(&viewport), &window);
        assert_eq!(p, Some(glam::Vec2::new(100.0, 200.0)));

        // Scale factor 2.0 (Retina high-DPI)
        window.resolution.set_scale_factor(2.0);
        let p_retina = cursor_to_canvas(Some(Vec2::new(100.0, 200.0)), Some(&viewport), &window);
        assert_eq!(p_retina, Some(glam::Vec2::new(100.0, 200.0)));
    }

    #[test]
    fn resize_canvas_resizes_to_viewport_logical_size() {
        let canvas = source_ui::canvas::Canvas::default();
        let window = Window {
            resolution: bevy::window::WindowResolution::new(1920, 1080),
            ..default()
        };
        let viewport = VideoViewport {
            target_resolution: UVec2::new(1024, 768),
            physical_rect: bevy::camera::Viewport {
                physical_position: UVec2::new(240, 0),
                physical_size: UVec2::new(1440, 1080),
                depth: 0.0..1.0,
            },
            logical_offset: Vec2::new(240.0, 0.0),
            logical_size: Vec2::new(1440.0, 1080.0),
        };

        resize_canvas(&canvas, Some(&viewport), &window);
        assert_eq!(canvas.width(), 1024.0);
        assert_eq!(canvas.height(), 768.0);
    }

    #[test]
    fn the_ui_clock_follows_the_script_only_while_one_plays() {
        let mut real = Time::<Real>::default();
        let mut game = Time::<Virtual>::default();
        real.advance_by(std::time::Duration::from_secs(2));
        game.advance_by(std::time::Duration::from_secs(32));
        assert_eq!(ui_clock(false, Some(&real), Some(&game)), Some(2.));
        assert_eq!(ui_clock(true, Some(&real), Some(&game)), Some(32.));
        assert_eq!(ui_clock(false, None, Some(&game)), None);
    }

    #[test]
    fn update_ui_system_resizes_canvas_and_syncs_mode() {
        let mut app = App::new();
        app.insert_resource(crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(crate::gameplay::Gameplay::synthetic(
            modkit_core::World::default(),
        ))
        .insert_resource(crate::ui_host::Console::new(Default::default()))
        .insert_resource(VideoViewport {
            target_resolution: UVec2::new(1024, 768),
            physical_rect: bevy::camera::Viewport {
                physical_position: UVec2::new(240, 0),
                physical_size: UVec2::new(1440, 1080),
                depth: 0.0..1.0,
            },
            logical_offset: Vec2::new(240.0, 0.0),
            logical_size: Vec2::new(1440.0, 1080.0),
        })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>();

        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(1920, 1080),
                focused: true,
                ..default()
            },
            CursorOptions {
                grab_mode: CursorGrabMode::None,
                visible: true,
                ..default()
            },
            PrimaryWindow,
        ));

        app.world_mut().run_system_once(update_ui).unwrap();

        let ui = app.world().resource::<crate::ui_host::Console>();
        assert_eq!(ui.source.canvas.width(), 1024.0);
        assert_eq!(ui.source.canvas.height(), 768.0);
    }

    #[test]
    fn cursor_to_canvas_maps_inside_letterbox_horizontal_bars() {
        let window = Window {
            resolution: bevy::window::WindowResolution::new(1024, 1024),
            ..default()
        };
        // 16:9 target in a square 1024x1024 window -> top and bottom letterbox bars
        let viewport = VideoViewport {
            target_resolution: UVec2::new(1280, 720),
            physical_rect: bevy::camera::Viewport {
                physical_position: UVec2::new(0, 224),
                physical_size: UVec2::new(1024, 576),
                depth: 0.0..1.0,
            },
            logical_offset: Vec2::new(0.0, 224.0),
            logical_size: Vec2::new(1024.0, 576.0),
        };

        // Top stripe (y=100 < 224) -> None
        let p_top = cursor_to_canvas(Some(Vec2::new(512.0, 100.0)), Some(&viewport), &window);
        assert_eq!(p_top, None);

        // Bottom stripe (y=850 > 800) -> None
        let p_bottom = cursor_to_canvas(Some(Vec2::new(512.0, 850.0)), Some(&viewport), &window);
        assert_eq!(p_bottom, None);

        // Inside active area (x=512, y=224 + 100 = 324) -> 1280x720 frame pixel (640, 125)
        let p_inside = cursor_to_canvas(Some(Vec2::new(512.0, 324.0)), Some(&viewport), &window);
        assert_eq!(p_inside, Some(glam::Vec2::new(640.0, 125.0)));
    }

    #[test]
    fn update_ui_escape_key_toggles_menu() {
        let mut app = App::new();
        app.insert_resource(crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(crate::gameplay::Gameplay::synthetic(
            modkit_core::World::default(),
        ))
        .insert_resource(crate::ui_host::Console::new(Default::default()))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>();

        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(800, 600),
                focused: true,
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));

        // Press Escape
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);

        app.world_mut().run_system_once(update_ui).unwrap();

        // UI state should now be in Pause menu
        let ui = app.world().resource::<crate::ui_host::Console>();
        assert_eq!(ui.source.mode(), hl2_ui::console::Mode::Pause);
    }

    #[test]
    fn update_ui_keeps_the_background_level_main_menu_on_escape() {
        let mut app = App::new();
        let mut console = crate::ui_host::Console::new(Default::default());
        console.source.level_loaded(true);
        app.insert_resource(crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(crate::gameplay::Gameplay::synthetic(
            modkit_core::World::default(),
        ))
        .insert_resource(console)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>();
        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(800, 600),
                focused: true,
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.world_mut().run_system_once(update_ui).unwrap();
        let ui = app.world().resource::<crate::ui_host::Console>();
        assert_eq!(ui.source.mode(), hl2_ui::console::Mode::MainMenu);
        assert!(ui.source.background_level());
        let sim = app.world().resource::<crate::simulation::Simulation>();
        assert!(
            sim.paused(),
            "the background level stays paused behind the menu"
        );
        let (window, cursor) = app
            .world_mut()
            .query::<(&Window, &CursorOptions)>()
            .single(app.world())
            .map(|(w, c)| (w.focused, c.visible))
            .unwrap();
        assert!(window && cursor, "menu cursor is visible");
    }
}

#[cfg(test)]
mod loading_tests;
