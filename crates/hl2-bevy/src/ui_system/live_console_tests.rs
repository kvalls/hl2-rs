//! The live console through the real devices: it takes them from the game, which goes on.
use super::update_ui;
use crate::{gameplay::Gameplay, simulation::Simulation, ui_host::Console};
use bevy::ecs::{message::Messages, system::RunSystemOnce};
use bevy::input::{
    keyboard::KeyboardInput,
    mouse::{AccumulatedMouseMotion, MouseWheel},
};
use bevy::prelude::{
    App, AppExit, ButtonInput, Entity, KeyCode, MouseButton, Mut, Vec2, Window, default,
};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowEvent};
use modkit_core::World as Map;

struct Game(App, Entity);

impl Game {
    fn new() -> Self {
        let mut app = App::new();
        let start = glam::Vec3::Z * 128.;
        app.insert_resource(Simulation::new(
            &Map::default(),
            start,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(Gameplay::synthetic(Map::default()))
        .insert_resource(Console::new(Default::default()))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(AccumulatedMouseMotion {
            delta: Vec2::splat(100.),
        })
        .add_message::<AppExit>()
        .add_message::<WindowEvent>()
        .add_message::<MouseWheel>();
        let window = Window {
            focused: true,
            ..default()
        };
        let cursor = CursorOptions {
            grab_mode: CursorGrabMode::Locked,
            ..default()
        };
        let window = app.world_mut().spawn((window, cursor, PrimaryWindow)).id();
        let mut game = Self(app, window);
        game.console().source.enable_live_console(true);
        game
    }

    fn console(&mut self) -> Mut<'_, Console> {
        self.0.world_mut().resource_mut::<Console>()
    }

    fn sim(&self) -> &Simulation {
        self.0.world().resource::<Simulation>()
    }

    fn focus(&mut self, focused: bool) {
        let mut window = self.0.world_mut().get_mut::<Window>(self.1).unwrap();
        window.focused = focused;
    }

    fn grab(&self) -> CursorGrabMode {
        let world = self.0.world();
        world.get::<CursorOptions>(self.1).unwrap().grab_mode
    }

    /// One frame with `keys` (and the text they type) and `buttons` going down in it; they are
    /// up again in the next.
    fn frame(&mut self, keys: &[(KeyCode, &str)], buttons: &[MouseButton]) {
        let window = self.1;
        let world = self.0.world_mut();
        world.resource_mut::<Messages<WindowEvent>>().clear();
        let mut down = ButtonInput::<KeyCode>::default();
        for &(key_code, text) in keys {
            down.press(key_code);
            world.write_message(WindowEvent::KeyboardInput(KeyboardInput {
                key_code,
                logical_key: bevy::input::keyboard::Key::Character(text.into()),
                state: bevy::input::ButtonState::Pressed,
                text: (!text.is_empty()).then(|| text.into()),
                repeat: false,
                window,
            }));
        }
        world.insert_resource(down);
        let mut pressed = ButtonInput::<MouseButton>::default();
        buttons.iter().for_each(|&button| pressed.press(button));
        world.insert_resource(pressed);
        world.run_system_once(update_ui).unwrap();
        world.run_system_once(crate::input::controls).unwrap();
    }
}

const TILDE: (KeyCode, &str) = (KeyCode::Backquote, "`");
const ESCAPE: (KeyCode, &str) = (KeyCode::Escape, "\u{1b}");

#[test]
fn it_takes_the_devices_while_the_game_goes_on() {
    let mut game = Game::new();
    game.frame(&[TILDE], &[]);
    assert!(game.console().source.live_console_open());
    assert_eq!(game.console().source.input_line(), "", "no ` typed");
    assert!(!game.sim().paused && !game.sim().transition);
    assert_eq!(game.grab(), CursorGrabMode::None);

    let look = (game.sim().yaw, game.sim().pitch);
    let keys = [(KeyCode::KeyW, "w"), (KeyCode::Space, " ")];
    game.frame(&keys, &[MouseButton::Left]);
    assert_eq!(game.console().source.input_line(), "w ");
    let sim = game.sim();
    assert!(sim.input.forward == 0. && !sim.input.jump);
    assert_eq!((sim.yaw, sim.pitch), look);
    assert!(!sim.paused && !sim.transition);
    assert!(!game.0.world().resource::<Gameplay>().primary);

    game.frame(&[], &[MouseButton::Right]);
    assert_eq!(game.grab(), CursorGrabMode::None, "for the Edit menu");
}

#[test]
fn escape_gives_the_devices_back_and_then_pauses() {
    let mut game = Game::new();
    game.frame(&[TILDE], &[]);
    game.frame(&[ESCAPE], &[]);
    assert!(!game.console().source.console_shown());
    assert!(!game.sim().paused);
    game.frame(&[(KeyCode::KeyW, "w")], &[]);
    assert_eq!(game.grab(), CursorGrabMode::Locked);
    game.frame(&[(KeyCode::KeyW, "w")], &[]);
    assert_eq!(game.sim().input.forward, 1.);
    assert_eq!(game.console().source.input_line(), "");

    game.frame(&[ESCAPE], &[]);
    assert!(game.sim().paused);
    game.frame(&[TILDE], &[]);
    assert!(
        game.console().source.console_open(),
        "the window over the menu"
    );
}

#[test]
fn losing_the_focus_frees_the_mouse_and_the_game_goes_on() {
    for console in [false, true] {
        let mut game = Game::new();
        if console {
            game.frame(&[TILDE], &[]);
        }
        game.focus(false);
        for _ in 0..2 {
            let look = game.sim().yaw;
            game.frame(&[], &[]);
            assert_eq!(game.console().source.live_console_open(), console);
            assert_eq!(game.grab(), CursorGrabMode::None);
            let sim = game.sim();
            assert!(!sim.paused && !sim.transition && sim.yaw == look);
        }
        game.focus(true);
        game.frame(&[], &[]);
        let play = if console {
            CursorGrabMode::None
        } else {
            CursorGrabMode::Locked
        };
        assert_eq!(game.grab(), play);
        assert!(!game.sim().paused && !game.sim().transition);
    }
}

#[test]
fn a_typed_pause_pauses() {
    let mut game = Game::new();
    game.frame(&[TILDE], &[]);
    game.console().source.shell.panel.editor.insert("pause");
    game.frame(&[(KeyCode::Enter, "")], &[]);
    assert!(game.sim().paused && game.sim().transition);
    assert!(!game.console().source.console_shown());
}

#[test]
fn its_log_alone_leaves_the_devices_to_the_game() {
    let mut game = Game::new();
    let log = hl2_ui::console::LiveView::Log;
    game.console().source.show_live_console(log);
    for _ in 0..2 {
        game.frame(&[(KeyCode::KeyW, "w")], &[]);
    }
    assert!(game.console().source.live_console_visible());
    assert_eq!(game.console().source.input_line(), "");
    assert_eq!(game.grab(), CursorGrabMode::Locked);
    assert_eq!(game.sim().input.forward, 1.);
    assert!(game.sim().yaw != 0., "the mouse looks around");
    game.frame(&[ESCAPE], &[]);
    assert!(game.sim().paused, "Escape is the game's");
}

/// The picture is 2560x1440 in a 1280x800 window, between two bars.
#[test]
fn an_extension_gets_the_pointer_in_canvas_pixels() {
    use bevy::math::UVec2;
    use std::sync::{Arc, Mutex};
    struct Pointer(Arc<Mutex<Option<glam::Vec2>>>);
    impl crate::extensions::RuntimeExtension for Pointer {
        fn ui_after(
            &mut self,
            _context: &mut crate::extensions::Context<'_>,
            input: &crate::extensions::UiInput<'_>,
        ) {
            *self.0.lock().unwrap() = input.pointer;
        }
    }
    let mut game = Game::new();
    let seen = Arc::default();
    let world = game.0.world_mut();
    let extension = Box::new(Pointer(Arc::clone(&seen)));
    world
        .resource_mut::<Simulation>()
        .extensions
        .push(extension);
    world.insert_resource(crate::video::VideoViewport {
        target_resolution: UVec2::new(2560, 1440),
        physical_rect: bevy::camera::Viewport {
            physical_position: UVec2::new(0, 40),
            physical_size: UVec2::new(1280, 720),
            depth: 0.0..1.0,
        },
        logical_offset: Vec2::new(0., 40.),
        logical_size: Vec2::new(1280., 720.),
    });
    let window = game.1;
    for (cursor, canvas) in [
        (Vec2::new(100., 140.), Some(glam::vec2(200., 200.))),
        (Vec2::new(100., 20.), None),
    ] {
        let mut window = game.0.world_mut().get_mut::<Window>(window).unwrap();
        window.resolution.set(1280., 800.);
        window.set_cursor_position(Some(cursor));
        game.frame(&[], &[]);
        assert_eq!(*seen.lock().unwrap(), canvas);
    }
}
