//! Bevy host resource and input adapter for the portable Source GameUI/console.
use bevy::prelude::*;
use hl2_ui::console::Mode;
use serde::Deserialize;

#[allow(dead_code)]
pub type UiHost = Console;

#[derive(Resource)]
pub struct Console {
    pub source: hl2_ui::console::Console,
    pub map_request: Option<String>,
    /// Installation folder of the game `map_request` belongs to, when the request names it
    /// (menu backgrounds); otherwise the loader finds the game that ships the map.
    pub map_request_game: Option<String>,
    /// The pending `map_request` loads a main-menu background level.
    pub background_request: bool,
    pub quit_requested: bool,
    /// `screenshot` asked for the next frame.
    pub screenshot_requested: bool,
    pub(crate) remote_console: Option<crate::rcon::RemoteConsole>,
    pub(crate) exec_vfs: Option<std::sync::Arc<source_assets::vpk::Vfs>>,
    pub(crate) pending_exec: Option<crate::exec_script::PendingExec>,
}
impl Console {
    pub fn new(source: hl2_ui::console::Console) -> Self {
        Self {
            source,
            map_request: None,
            map_request_game: None,
            background_request: false,
            quit_requested: false,
            screenshot_requested: false,
            remote_console: None,
            exec_vfs: None,
            pending_exec: None,
        }
    }
    pub(crate) fn take_finished_exec(&mut self) -> Option<hl2_ui::console::ExecRead> {
        let result = self.pending_exec.as_mut()?.try_take()?;
        self.pending_exec = None;
        Some(result)
    }
    /// Resolves a console log name the same way as the console log writer.
    pub fn console_log_path(name: &str) -> std::io::Result<Option<std::path::PathBuf>> {
        hl2_ui::console::remote::log_file(name)
            .map_err(std::io::Error::other)?
            .map(|relative| {
                std::path::absolute(crate::console_log::settings_folder().join(relative))
            })
            .transpose()
    }
    pub fn report(&self) -> serde_json::Value {
        serde_json::json!({"mode":self.source.mode(),"background_level":self.source.background_level(),"loading_dialog":self.source.loading_dialog.is_some(),"sv_cheats":self.source.cheats,"input":self.source.input_line(),"output":self.source.shell.panel.output,"pending_map":self.map_request,"pending_game":self.map_request_game,"options":self.source.options_report(),"chapters":self.source.chapters_report(),"windows":self.source.open_windows(),"confirm":self.source.confirm_report(),"menu":self.source.menu_report(),"console_frame":self.source.console_frame_report(),"live_console":self.source.live_console_open(),"video":self.source.video_report()})
    }
}
#[derive(Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum CoreAction {
    Escape,
    ToggleConsole,
    Resume,
    Command { command: String },
    Input { input: source_ui::input::Input },
}
#[derive(Clone)]
pub enum Action {
    Escape,
    ToggleConsole,
    Resume,
    Command { command: String },
    Input { input: source_ui::input::Input },
    Extension(serde_json::Value),
}
impl<'de> serde::Deserialize<'de> for Action {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let name = value
            .get("action")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| serde::de::Error::custom("action must name an operation"))?;
        if !matches!(
            name,
            "escape" | "toggle_console" | "resume" | "command" | "input"
        ) {
            return Ok(Self::Extension(value));
        }
        let action =
            serde_json::from_value::<CoreAction>(value).map_err(serde::de::Error::custom)?;
        Ok(match action {
            CoreAction::Escape => Self::Escape,
            CoreAction::ToggleConsole => Self::ToggleConsole,
            CoreAction::Resume => Self::Resume,
            CoreAction::Command { command } => Self::Command { command },
            CoreAction::Input { input } => Self::Input { input },
        })
    }
}
impl Action {
    pub fn valid(&self) -> bool {
        match self {
            Self::Command { command } => command.len() <= 1024,
            Self::Extension(value) => value.to_string().len() <= 4096,
            Self::Input { input } => {
                input.text.len() <= 4096 && input.pointer.is_none_or(|p| p.is_finite())
            }
            _ => true,
        }
    }
}
impl crate::simulation::Simulation {
    pub fn ui_action(
        &mut self,
        ui: &mut Console,
        game: &mut crate::gameplay::Gameplay,
        action: &Action,
    ) {
        let effects = match action {
            Action::Escape => {
                if !ui.source.paused() && game.selection.pending.is_some() {
                    game.actions.push(crate::gameplay::Action::Cancel);
                } else {
                    ui.source.escape();
                }
                vec![]
            }
            Action::ToggleConsole => {
                ui.source.toggle();
                vec![]
            }
            Action::Resume => {
                ui.source.set_mode(Mode::Gameplay);
                vec![]
            }
            Action::Command { command } => ui.source.submit(command),
            Action::Input { input } => ui.source.input(input),
            Action::Extension(value) => {
                let mut handled = false;
                self.with_extensions(|extension, simulation| {
                    handled |= extension.action(
                        &mut crate::extensions::Context {
                            simulation,
                            gameplay: Some(game),
                            console: Some(ui),
                        },
                        value,
                    );
                });
                if !handled {
                    self.reject_extension_event("UI action", value);
                }
                vec![]
            }
        };
        self.console_effects(ui, game, effects);
    }
}
/// The UI keys and the native keys they come from.
const UI_KEYS: [(KeyCode, source_ui::input::Key); 13] = {
    use source_ui::input::Key;
    [
        (KeyCode::ArrowUp, Key::Up),
        (KeyCode::ArrowDown, Key::Down),
        (KeyCode::Enter, Key::Enter),
        (KeyCode::Backspace, Key::Backspace),
        (KeyCode::Delete, Key::Delete),
        (KeyCode::ArrowLeft, Key::Left),
        (KeyCode::ArrowRight, Key::Right),
        (KeyCode::Home, Key::Home),
        (KeyCode::End, Key::End),
        (KeyCode::PageUp, Key::PageUp),
        (KeyCode::PageDown, Key::PageDown),
        (KeyCode::Tab, Key::Tab),
        (KeyCode::Space, Key::Space),
    ]
};

/// UI keys pressed this frame.
pub fn keys(native: &ButtonInput<KeyCode>) -> std::collections::BTreeSet<source_ui::input::Key> {
    ui_keys(|code| native.just_pressed(code))
}

/// UI keys held this frame (for key repeat).
pub fn held_keys(
    native: &ButtonInput<KeyCode>,
) -> std::collections::BTreeSet<source_ui::input::Key> {
    ui_keys(|code| native.pressed(code))
}

fn ui_keys(
    mut down: impl FnMut(KeyCode) -> bool,
) -> std::collections::BTreeSet<source_ui::input::Key> {
    UI_KEYS
        .into_iter()
        .filter_map(|(code, key)| down(code).then_some(key))
        .collect()
}

/// Wheel steps of this frame; positive scrolls up. Pixel deltas (touchpads) count one step per
/// 40 pixels.
pub fn wheel_steps<'a>(events: impl Iterator<Item = &'a bevy::input::mouse::MouseWheel>) -> f32 {
    use bevy::input::mouse::MouseScrollUnit;
    events
        .map(|e| match e.unit {
            MouseScrollUnit::Line => e.y,
            MouseScrollUnit::Pixel => e.y / 40.,
        })
        .sum()
}

/// Keys and buttons pressed this frame as persisted binding names: the `KeyCode` name for keys
/// (`KeyW`, `SuperLeft`), the Source names `MOUSE1`..`MOUSE5` for buttons and
/// `MWHEELUP`/`MWHEELDOWN` for the wheel. Unidentified native keys are skipped.
/// Modifiers held, and whether this frame triggers retail editing shortcuts (Control, or Command on
/// macOS, without Alt, matching SDK `TextEntry` / `RichText`).
/// Typed text is dropped while Control or Cmd is held (shortcuts, not text).
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub command: bool,
    pub paste: bool,
    pub copy: bool,
    pub cut: bool,
    pub undo: bool,
    pub select_all: bool,
}

pub fn modifiers(native: &ButtonInput<KeyCode>) -> Modifiers {
    let ctrl = native.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let command = native.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight]);
    let alt = native.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let clipboard_modifier = (ctrl || (cfg!(target_os = "macos") && command)) && !alt;
    Modifiers {
        ctrl,
        shift: native.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        alt,
        command,
        paste: clipboard_modifier && native.just_pressed(KeyCode::KeyV),
        copy: clipboard_modifier && native.just_pressed(KeyCode::KeyC),
        cut: clipboard_modifier && native.just_pressed(KeyCode::KeyX),
        undo: clipboard_modifier && native.just_pressed(KeyCode::KeyZ),
        select_all: clipboard_modifier && native.just_pressed(KeyCode::KeyA),
    }
}

pub fn binding_keys(
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    wheel: f32,
) -> Vec<String> {
    let mut names: Vec<String> = keys
        .get_just_pressed()
        .map(|key| format!("{key:?}"))
        .filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric()))
        .collect();
    for (button, name) in [
        (MouseButton::Left, "MOUSE1"),
        (MouseButton::Right, "MOUSE2"),
        (MouseButton::Middle, "MOUSE3"),
        (MouseButton::Back, "MOUSE4"),
        (MouseButton::Forward, "MOUSE5"),
    ] {
        if buttons.just_pressed(button) {
            names.push(name.into());
        }
    }
    if wheel > 0. {
        names.push("MWHEELUP".into());
    } else if wheel < 0. {
        names.push("MWHEELDOWN".into());
    }
    names
}

#[cfg(test)]
mod binding_tests {
    use super::*;

    #[test]
    fn platform_clipboard_shortcuts_include_select_all() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(if cfg!(target_os = "macos") {
            KeyCode::SuperLeft
        } else {
            KeyCode::ControlLeft
        });
        keys.press(KeyCode::KeyA);
        assert!(modifiers(&keys).select_all);
        keys.release(KeyCode::KeyA);
        keys.press(KeyCode::KeyC);
        assert!(modifiers(&keys).copy);
        keys.release(KeyCode::KeyC);
        keys.press(KeyCode::KeyX);
        assert!(modifiers(&keys).cut);
        keys.release(KeyCode::KeyX);
        keys.press(KeyCode::KeyZ);
        assert!(modifiers(&keys).undo);
        keys.release(KeyCode::KeyZ);
        keys.press(KeyCode::KeyV);
        assert!(modifiers(&keys).paste);
        keys.press(KeyCode::AltLeft);
        assert!(!modifiers(&keys).paste, "Alt suppresses retail shortcuts");
    }

    #[test]
    fn pressed_inputs_become_binding_names() {
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::SuperLeft);
        keys.press(KeyCode::KeyW);
        let mut buttons = ButtonInput::<MouseButton>::default();
        buttons.press(MouseButton::Back);
        let mut names = binding_keys(&keys, &buttons, -1.);
        names.sort();
        assert_eq!(names, ["KeyW", "MOUSE4", "MWHEELDOWN", "SuperLeft"]);
        assert!(binding_keys(&ButtonInput::default(), &ButtonInput::default(), 0.).is_empty());
    }
}
