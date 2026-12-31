//! Bevy event adaptation for gameplay and character input.
//!
//! UI event handling lives in `ui`; this module only turns an already captured
//! keyboard/mouse frame into gameplay actions and a Source movement intent.
//!
//! Every gameplay action is read through its persisted binding (`Config::keys`): keyboard keys use
//! Bevy's `KeyCode` names, mouse buttons `MOUSE1`..`MOUSE5` and the wheel `MWHEELUP`/`MWHEELDOWN`,
//! exactly as the Options key capture writes them. An empty or unknown binding is unbound.

use hl2_ui::config::Config;
use modkit_core::movement::Input;
use std::{collections::HashMap, sync::LazyLock};

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

type InputDevices<'w> = (
    Res<'w, ButtonInput<KeyCode>>,
    Res<'w, ButtonInput<MouseButton>>,
    Res<'w, AccumulatedMouseMotion>,
    Option<Res<'w, bevy::input::mouse::AccumulatedMouseScroll>>,
    Option<Res<'w, crate::video::GameFrame>>,
);

/// A physical input a binding name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Key(KeyCode),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
}

/// Keys a binding may name. Binding names are the `Debug` spelling of `KeyCode`, which is what
/// the Options key capture stores, so the lookup table is generated from that spelling.
const BINDABLE_KEYS: &[KeyCode] = &[
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::F13,
    KeyCode::F14,
    KeyCode::F15,
    KeyCode::F16,
    KeyCode::F17,
    KeyCode::F18,
    KeyCode::F19,
    KeyCode::F20,
    KeyCode::F21,
    KeyCode::F22,
    KeyCode::F23,
    KeyCode::F24,
    KeyCode::Space,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
    KeyCode::Enter,
    KeyCode::Escape,
    KeyCode::Tab,
    KeyCode::Backspace,
    KeyCode::CapsLock,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Insert,
    KeyCode::Delete,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Pause,
    KeyCode::NumLock,
    KeyCode::ScrollLock,
    KeyCode::PrintScreen,
    KeyCode::ContextMenu,
    KeyCode::Backquote,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Backslash,
    KeyCode::IntlBackslash,
    KeyCode::Semicolon,
    KeyCode::Quote,
    KeyCode::Comma,
    KeyCode::Period,
    KeyCode::Slash,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadEnter,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadDivide,
    KeyCode::NumpadDecimal,
    KeyCode::NumpadEqual,
];

static KEYS_BY_NAME: LazyLock<HashMap<String, KeyCode>> = LazyLock::new(|| {
    BINDABLE_KEYS
        .iter()
        .map(|key| (format!("{key:?}"), *key))
        .collect()
});

/// Defaults used when no UI configuration exists (headless or tool runs).
static DEFAULTS: LazyLock<Config> = LazyLock::new(Config::default);

/// Adapts a persisted binding name to a Bevy input. `""` (explicitly unbound) and names this
/// host cannot press (joystick buttons, for example) return `None`.
pub fn parse_binding(name: &str) -> Option<Trigger> {
    let name = name.trim();
    let mouse = match name {
        "MOUSE1" => Some(MouseButton::Left),
        "MOUSE2" => Some(MouseButton::Right),
        "MOUSE3" => Some(MouseButton::Middle),
        "MOUSE4" => Some(MouseButton::Back),
        "MOUSE5" => Some(MouseButton::Forward),
        _ => None,
    };
    if let Some(button) = mouse {
        return Some(Trigger::Mouse(button));
    }
    match name {
        "" => None,
        "MWHEELUP" => Some(Trigger::WheelUp),
        "MWHEELDOWN" => Some(Trigger::WheelDown),
        // Spellings written by older configuration files.
        "Ctrl" => Some(Trigger::Key(KeyCode::ControlLeft)),
        "Shift" => Some(Trigger::Key(KeyCode::ShiftLeft)),
        "Alt" => Some(Trigger::Key(KeyCode::AltLeft)),
        "Up" => Some(Trigger::Key(KeyCode::ArrowUp)),
        "Down" => Some(Trigger::Key(KeyCode::ArrowDown)),
        "Left" => Some(Trigger::Key(KeyCode::ArrowLeft)),
        "Right" => Some(Trigger::Key(KeyCode::ArrowRight)),
        _ => KEYS_BY_NAME.get(name).copied().map(Trigger::Key),
    }
}

/// The input bound to `action`: the configured binding, or the default binding when the
/// configuration has no entry for it.
/// The weapon slot commands, slot 0 first.
const SLOTS: [&str; 6] = ["slot1", "slot2", "slot3", "slot4", "slot5", "slot6"];

fn trigger(action: &str, config: Option<&Config>) -> Option<Trigger> {
    let default = DEFAULTS.keys.get(action).map_or("", String::as_str);
    parse_binding(hl2_ui::input::binding(config, action, default))
}

/// One frame of keyboard, mouse-button and wheel state.
struct Devices<'a> {
    keys: &'a ButtonInput<KeyCode>,
    buttons: &'a ButtonInput<MouseButton>,
    /// Vertical wheel movement this frame; positive is away from the user (`MWHEELUP`).
    wheel: f32,
}

impl Devices<'_> {
    /// The movement keys; the maximum speed and the ground come from the simulation, step by step.
    fn movement(&self, cfg: Option<&Config>, jump_suppressed: bool) -> Input {
        let pressed = |action: &str| self.pressed(action, cfg);
        let axis = |ahead: &str, back: &str| f32::from(pressed(ahead)) - f32::from(pressed(back));
        Input {
            forward: axis("+forward", "+back"),
            side: axis("+moveright", "+moveleft"),
            up: axis("+moveup", "+movedown"),
            jump: pressed("+jump") && !jump_suppressed,
            crouch: pressed("+duck"),
            sprint: pressed("+speed"),
            slow: pressed("+walk"),
            ..Input::default()
        }
    }

    fn pressed(&self, action: &str, config: Option<&Config>) -> bool {
        match trigger(action, config) {
            Some(Trigger::Key(key)) => self.keys.pressed(key),
            Some(Trigger::Mouse(button)) => self.buttons.pressed(button),
            Some(trigger) => self.wheel_moved(trigger),
            None => false,
        }
    }

    fn just_pressed(&self, action: &str, config: Option<&Config>) -> bool {
        match trigger(action, config) {
            Some(Trigger::Key(key)) => self.keys.just_pressed(key),
            Some(Trigger::Mouse(button)) => self.buttons.just_pressed(button),
            Some(trigger) => self.wheel_moved(trigger),
            None => false,
        }
    }

    /// A wheel step is a single-frame press, like Source's `MWHEELUP`/`MWHEELDOWN` key events.
    fn wheel_moved(&self, trigger: Trigger) -> bool {
        match trigger {
            Trigger::WheelUp => self.wheel > 0.,
            Trigger::WheelDown => self.wheel < 0.,
            _ => false,
        }
    }
}

/// Both attacks reach the weapon unless an extension claimed them.
fn route_attacks(
    game: &mut crate::gameplay::Gameplay,
    devices: &Devices,
    cfg: Option<&Config>,
    claimed: bool,
) {
    game.buttons(
        devices.pressed("+attack", cfg) && !claimed,
        devices.pressed("+attack2", cfg) && !claimed,
    );
}

/// A claimed pointer leaves the view still, unless the right button holds it for looking.
fn mouse_look_allowed(claimed: bool, buttons: &ButtonInput<MouseButton>) -> bool {
    !claimed || buttons.pressed(MouseButton::Right)
}

/// A claimed pointer keeps the wheel for what claimed it: no binding (`invprev`, `invnext`) fires.
fn free_wheel(claimed: bool, delta: f32) -> f32 {
    if claimed { 0. } else { delta }
}

fn held_devices<'a>(
    keys: &'a ButtonInput<KeyCode>,
    buttons: &'a ButtonInput<MouseButton>,
) -> Devices<'a> {
    Devices {
        keys,
        buttons,
        wheel: 0.,
    }
}

pub fn action_just_pressed(
    action: &str,
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    config: Option<&Config>,
) -> bool {
    held_devices(keys, buttons).just_pressed(action, config)
}
/// Whether the input bound to a held action is down (keyboard and mouse buttons).
pub(crate) fn action_pressed(
    action: &str,
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    config: Option<&Config>,
) -> bool {
    held_devices(keys, buttons).pressed(action, config)
}

/// Other single-press bindings use the console buffer. Built-in gameplay actions
/// already have dedicated routing, including held input and selection, and plugin
/// bindings are read by the plugins that declare them.
fn route_command_keys(ui: &mut hl2_ui::console::Console, devices: &Devices<'_>) {
    if ui.paused()
        || (devices.keys.get_just_pressed().next().is_none()
            && devices.buttons.get_just_pressed().next().is_none()
            && devices.wheel == 0.)
    {
        return;
    }
    let commands: Vec<_> = ui
        .config
        .keys
        .iter()
        .filter(|(cmd, binding)| {
            !binding.is_empty()
                && !cmd.starts_with('+')
                && *cmd != "phys_swap"
                && !DEFAULTS.keys.contains_key(*cmd)
                && !ui.extensions.bindings.iter().any(|(owned, _)| owned == cmd)
                && devices.just_pressed(cmd, Some(&ui.config))
        })
        .map(|(cmd, _)| cmd.clone())
        .collect();
    for command in commands {
        for effect in ui.execute_player(&command) {
            ui.defer(effect);
        }
    }
}

fn route_action_keys(
    game: &mut crate::gameplay::Gameplay,
    devices: &Devices<'_>,
    cfg: Option<&Config>,
) {
    use crate::gameplay::Action;
    for (name, action) in [
        ("+use", Action::Use),
        ("+reload", Action::Reload),
        ("lastinv", Action::Previous),
        ("phys_swap", Action::PhysSwap),
        ("invprev", Action::Wheel { delta: -1 }),
        ("invnext", Action::Wheel { delta: 1 }),
    ] {
        if devices.just_pressed(name, cfg) {
            game.actions.push(action);
        }
    }
    let pressed = |(_, name): &(usize, &str)| devices.just_pressed(name, cfg);
    let slots = SLOTS.iter().copied().enumerate().filter(pressed);
    game.actions
        .extend(slots.map(|(slot, _)| Action::Slot { slot }));
}

/// Sensitivity scale factor while FOV is zoomed (`CViewRender::GetHudFOVAdjust` /
/// `zoom_sensitivity_ratio = 1.0`).
fn zoom_sensitivity_scale(game: Option<&crate::gameplay::Gameplay>) -> f32 {
    let Some(game) = game else {
        return 1.;
    };
    let default_fov = game.inventory.fov.default_fov;
    let active_fov = game.inventory.view_fov(game.scene.time);
    if default_fov <= 0. || (active_fov - default_fov).abs() <= 0.01 {
        return 1.;
    }
    (active_fov / default_fov).clamp(0.05, 1.)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn controls(
    (keys, buttons, mouse, scroll, _frame): InputDevices,
    windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
    mut sim: ResMut<crate::simulation::Simulation>,
    mut game: Option<ResMut<crate::gameplay::Gameplay>>,
    ui: Option<ResMut<crate::ui_host::Console>>,
    mut mouse_filter: Local<hl2_ui::input::MouseFilter>,
    real_time: Option<Res<Time<Real>>>,
) {
    let mut ui = ui;
    sim.input_claims = crate::extensions::InputClaims::of_console(ui.as_deref());
    let input = crate::extensions::Input {
        keys: &keys,
        buttons: &buttons,
        focused: windows.single().is_ok_and(|(window, _)| window.focused),
        cursor_grabbed: windows
            .single()
            .is_ok_and(|(_, cursor)| cursor.grab_mode != CursorGrabMode::None),
        aspect: crate::video::frame_aspect(_frame.as_deref()),
        time: real_time.as_deref().map(Time::elapsed_secs_f64),
    };
    sim.extensions_input(game.as_deref_mut(), ui.as_deref_mut(), &input);
    // CGameRules::Think reads `skill` every frame, and weapon selection reads
    // `hud_fastswitch` on each key, so changed settings apply at once.
    if let (Some(game), Some(ui)) = (game.as_deref_mut(), ui.as_deref()) {
        game.set_skill(ui.source.config.gameplay.skill);
        game.selection.fast_switch = ui.source.config.keyboard.fast_switch;
    }
    let Ok((_window, cursor)) = windows.single() else {
        return;
    };
    if sim.scripted() {
        return;
    }
    let overlay_open = sim.input_claims.attacks;
    let typing = sim.input_claims.keyboard;
    let wheel = free_wheel(overlay_open, scroll.as_deref().map_or(0., |s| s.delta.y));
    let (pause_pressed, jpeg_pressed) = {
        let devices = Devices {
            keys: &keys,
            buttons: &buttons,
            wheel,
        };
        if input.focused
            && input.cursor_grabbed
            && !typing
            && !overlay_open
            && !sim.paused()
            && !sim.transition
            && let Some(ui) = ui.as_deref_mut()
        {
            route_command_keys(&mut ui.source, &devices);
        }
        let cfg = ui.as_ref().map(|u| &u.source.config);
        let pause_pressed =
            !typing && !sim.loading && !sim.transition && devices.just_pressed("pause", cfg);
        let jpeg_pressed = !typing && devices.just_pressed("jpeg", cfg);
        // A jump can also begin after an idle frame under the loading cover.
        sim.jump_suppressed = (sim.loading || sim.jump_suppressed) && devices.pressed("+jump", cfg);
        if let Some(game) = game.as_deref_mut() {
            route_attacks(game, &devices, cfg, overlay_open);
        }
        sim.input = Input::default();
        if sim.paused()
            || sim.transition
            || (cursor.grab_mode == CursorGrabMode::None && !overlay_open)
        {
            if let Some(game) = game.as_deref_mut() {
                game.consume_attacks();
                game.zoom_held = false;
            }
            (pause_pressed, jpeg_pressed)
        } else {
            apply_active_controls(
                &devices,
                cfg,
                (overlay_open, typing),
                (&mouse, &mut mouse_filter),
                &mut sim,
                game.as_deref_mut(),
                real_time.as_deref().map_or(0., Time::delta_secs),
            );
            (pause_pressed, jpeg_pressed)
        }
    };
    if let Some(ui) = ui.as_deref_mut() {
        if jpeg_pressed {
            ui.screenshot_requested = true;
        }
        if pause_pressed && !ui.source.background_level() {
            use hl2_ui::console::Mode;
            match ui.source.mode() {
                Mode::Gameplay => ui.source.set_mode(Mode::Pause),
                Mode::Pause => ui.source.set_mode(Mode::Gameplay),
                _ => {}
            }
        }
    }
}

/// Retail keyboard-look rates (`cl_yawspeed`/`cl_pitchspeed`, in_main.cpp).
const CL_YAWSPEED: f32 = 210.0;
const CL_PITCHSPEED: f32 = 225.0;

fn apply_active_controls(
    devices: &Devices<'_>,
    cfg: Option<&Config>,
    (overlay_open, typing): (bool, bool),
    (mouse, mouse_filter): (&AccumulatedMouseMotion, &mut hl2_ui::input::MouseFilter),
    sim: &mut crate::simulation::Simulation,
    mut game: Option<&mut crate::gameplay::Gameplay>,
    dt: f32,
) {
    if let Some(game) = game.as_deref_mut() {
        if !typing {
            route_action_keys(game, devices, cfg);
            game.use_held = devices.pressed("+use", cfg) || sim.console_use;
            game.zoom_held = devices.pressed("+zoom", cfg);
            sim.flashlight_toggles += u32::from(devices.just_pressed("impulse 100", cfg));
            sim.commander_toggles += u32::from(devices.just_pressed("impulse 50", cfg));
        } else {
            game.use_held = false;
            game.zoom_held = false;
        }
    }
    if typing {
        if let Some(game) = game.as_deref_mut() {
            game.use_held = false;
        }
        return;
    }
    // +klook routes forward/back into keyboard pitch. Until cl_mouselook is modeled,
    // holding it also selects keyboard look here.
    let klook = devices.pressed("+klook", cfg);
    if mouse_look_allowed(overlay_open, devices.buttons) && !klook {
        let settings = cfg.map_or(&DEFAULTS.mouse, |c| &c.mouse);
        let [dx, dy] = mouse_filter.apply([mouse.delta.x, mouse.delta.y], settings);
        let radians = hl2_ui::input::MOUSE_DEGREES_PER_COUNT.to_radians()
            * zoom_sensitivity_scale(game.as_deref());
        sim.yaw -= dx * radians;
        let pitch_sign = if settings.invert { -1.0 } else { 1.0 };
        sim.pitch = (sim.pitch - dy * radians * pitch_sign).clamp(-1.55, 1.55);
    }
    let turn = f32::from(devices.pressed("+right", cfg)) - f32::from(devices.pressed("+left", cfg));
    let keys = devices.movement(cfg, sim.jump_suppressed);
    let forward = keys.forward;
    let look = f32::from(devices.pressed("+lookup", cfg))
        - f32::from(devices.pressed("+lookdown", cfg))
        + if klook { forward } else { 0. };
    let strafe = devices.pressed("+strafe", cfg);
    if !strafe {
        sim.yaw -= turn * CL_YAWSPEED.to_radians() * dt;
    }
    sim.pitch = (sim.pitch + look * CL_PITCHSPEED.to_radians() * dt).clamp(-1.55, 1.55);
    sim.input = Input {
        forward: if klook { 0. } else { forward },
        side: (keys.side + if strafe { turn } else { 0. }).clamp(-1., 1.),
        yaw: sim.yaw,
        ..keys
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use source_ui::keys::NAMED_KEYS;

    /// Claims the attacks through the contract, as any contributor would.
    struct ClaimAttacks(bool);
    impl crate::extensions::RuntimeExtension for ClaimAttacks {
        fn input(
            &mut self,
            context: &mut crate::extensions::Context<'_>,
            _input: &crate::extensions::Input<'_>,
        ) {
            context.simulation.input_claims.attacks |= self.0;
        }
    }

    fn secondary_after_input(claim: bool) -> bool {
        let keys = ButtonInput::<KeyCode>::default();
        let mut buttons = ButtonInput::<MouseButton>::default();
        buttons.press(MouseButton::Right);
        let mut game = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let mut sim = crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        sim.extensions.push(Box::new(ClaimAttacks(claim)));
        sim.extensions_input(
            None,
            None,
            &crate::extensions::Input {
                keys: &keys,
                buttons: &buttons,
                focused: true,
                cursor_grabbed: true,
                aspect: 16. / 9.,
                time: None,
            },
        );
        let devices = Devices {
            keys: &keys,
            buttons: &buttons,
            wheel: 0.,
        };
        route_attacks(&mut game, &devices, None, sim.input_claims.attacks);
        game.queued_secondary
    }

    #[test]
    fn secondary_attack_reaches_the_weapon_unless_claimed_and_returns_afterwards() {
        assert!(secondary_after_input(false), "no claim");
        assert!(!secondary_after_input(true), "claimed");
        assert!(secondary_after_input(false), "claim released");
    }

    #[test]
    fn a_claimed_pointer_only_looks_while_the_right_button_is_held() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        assert!(mouse_look_allowed(false, &buttons));
        assert!(!mouse_look_allowed(true, &buttons));
        buttons.press(MouseButton::Right);
        assert!(mouse_look_allowed(true, &buttons));
    }

    #[test]
    fn every_name_the_options_page_can_store_parses() {
        for (name, _) in NAMED_KEYS {
            assert!(
                matches!(parse_binding(name), Some(Trigger::Key(_))),
                "{name} should be a key"
            );
        }
        for c in 'A'..='Z' {
            assert!(parse_binding(&format!("Key{c}")).is_some());
        }
        for d in 0..=9 {
            assert!(parse_binding(&format!("Digit{d}")).is_some());
        }
        for f in 1..=12 {
            assert!(parse_binding(&format!("F{f}")).is_some());
        }
        assert_eq!(
            parse_binding("MOUSE4"),
            Some(Trigger::Mouse(MouseButton::Back))
        );
        assert_eq!(parse_binding("MWHEELDOWN"), Some(Trigger::WheelDown));
        assert_eq!(
            parse_binding("Ctrl"),
            Some(Trigger::Key(KeyCode::ControlLeft))
        );
        assert_eq!(parse_binding(source_ui::keys::UNBOUND), None);
        assert_eq!(parse_binding("JOY1"), None);
    }

    #[test]
    fn custom_binding_runs_once_in_gameplay_and_stops_after_unbind() {
        let mut ui = hl2_ui::console::Console::default();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::F8);
        let run = |ui: &mut hl2_ui::console::Console, keys: &ButtonInput<KeyCode>| {
            route_command_keys(
                ui,
                &Devices {
                    keys,
                    buttons: &Default::default(),
                    wheel: 0.,
                },
            );
        };
        ui.config
            .keys
            .insert("cvarlist toggle_zoom".into(), "F8".into());
        ui.set_mode(hl2_ui::console::Mode::Console);
        run(&mut ui, &keys);
        ui.set_mode(hl2_ui::console::Mode::Gameplay);
        let output = |ui: &hl2_ui::console::Console| {
            ui.shell
                .panel
                .output
                .iter()
                .filter(|line| line.text.contains("toggle_zoom"))
                .count()
        };
        assert_eq!(output(&ui), 0);
        run(&mut ui, &keys);
        let printed = output(&ui);
        assert!(printed > 0);
        keys.clear();
        run(&mut ui, &keys);
        keys.release(KeyCode::F8);
        keys.press(KeyCode::F8);
        ui.config
            .keys
            .get_mut("cvarlist toggle_zoom")
            .unwrap()
            .clear();
        run(&mut ui, &keys);
        assert_eq!(output(&ui), printed);
    }

    #[test]
    fn plugin_bindings_stay_with_their_plugin() {
        let mut ui = hl2_ui::console::Console::default();
        ui.extensions.bindings.push(("loadout", "F3"));
        ui.config.keys.insert("loadout".into(), "F3".into());
        ui.set_mode(hl2_ui::console::Mode::Gameplay);
        let before = ui.shell.panel.output.len();
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::F3);
        route_command_keys(
            &mut ui,
            &Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            },
        );
        assert_eq!(ui.shell.panel.output.len(), before);
    }

    #[test]
    fn squad_key_is_routed_once_even_after_rebinding() {
        let mut ui = hl2_ui::console::Console::default();
        ui.set_mode(hl2_ui::console::Mode::Gameplay);
        let mut game = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        let mut sim = crate::simulation::Simulation::new(
            &game.world,
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );
        for (index, key) in [KeyCode::KeyC, KeyCode::KeyG].into_iter().enumerate() {
            if index == 1 {
                ui.config.keys.insert("impulse 50".into(), "KeyG".into());
            }
            let mut keys = ButtonInput::default();
            keys.press(key);
            let devices = Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            };
            route_command_keys(&mut ui, &devices);
            assert!(
                !ui.input(&Default::default())
                    .iter()
                    .any(|e| matches!(e, hl2_ui::console::Effect::Commander))
            );
            apply_active_controls(
                &devices,
                Some(&ui.config),
                (false, false),
                (&Default::default(), &mut Default::default()),
                &mut sim,
                Some(&mut game),
                0.015,
            );
            assert_eq!(sim.commander_toggles, index as u32 + 1);
        }
    }

    #[test]
    fn closecaption_bound_to_a_key_toggles_the_stored_cvar() {
        let mut ui = hl2_ui::console::Console::default();
        ui.config
            .keys
            .insert("toggle closecaption".into(), "F4".into());
        ui.set_mode(hl2_ui::console::Mode::Gameplay);
        assert_eq!(ui.config.audio.captions, hl2_ui::config::Captions::None);
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::F4);
        route_command_keys(
            &mut ui,
            &Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            },
        );
        assert_eq!(
            ui.config.audio.captions,
            hl2_ui::config::Captions::ClosedCaptions,
            "key press toggles captions on"
        );
        keys.release(KeyCode::F4);
        keys.press(KeyCode::F4);
        route_command_keys(
            &mut ui,
            &Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            },
        );
        assert_eq!(
            ui.config.audio.captions,
            hl2_ui::config::Captions::None,
            "second press toggles them off"
        );
    }

    #[test]
    fn bindtoggle_key_press_flips_the_bound_cvar() {
        let mut ui = hl2_ui::console::Console::default();
        ui.submit("BindToggle f4 closecaption");
        ui.set_mode(hl2_ui::console::Mode::Gameplay);
        assert_eq!(ui.config.audio.captions, hl2_ui::config::Captions::None);
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::F4);
        route_command_keys(
            &mut ui,
            &Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            },
        );
        assert_eq!(
            ui.config.audio.captions,
            hl2_ui::config::Captions::ClosedCaptions
        );
        keys.release(KeyCode::F4);
        keys.press(KeyCode::F4);
        route_command_keys(
            &mut ui,
            &Devices {
                keys: &keys,
                buttons: &Default::default(),
                wheel: 0.,
            },
        );
        assert_eq!(ui.config.audio.captions, hl2_ui::config::Captions::None);
    }

    #[test]
    fn every_default_binding_parses() {
        for (action, name) in &DEFAULTS.keys {
            assert!(parse_binding(name).is_some(), "{action} -> {name}");
        }
    }

    #[test]
    fn a_claimed_pointer_keeps_the_wheel_from_the_weapon_bindings() {
        let keys = ButtonInput::<KeyCode>::default();
        let buttons = ButtonInput::<MouseButton>::default();
        let wheel_up = |claimed| Devices {
            keys: &keys,
            buttons: &buttons,
            wheel: free_wheel(claimed, 1.),
        };
        assert!(wheel_up(false).just_pressed("invprev", None));
        assert!(!wheel_up(true).just_pressed("invprev", None));
    }

    #[test]
    fn bindings_follow_the_configuration_including_mouse_and_unbound_actions() {
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut buttons = ButtonInput::<MouseButton>::default();
        let mut config = Config::default();
        config.keys.insert("+attack".into(), "KeyF".into());
        config.keys.insert("+jump".into(), "MOUSE2".into());
        config.keys.insert("+forward".into(), String::new());
        keys.press(KeyCode::KeyF);
        keys.press(KeyCode::KeyW);
        buttons.press(MouseButton::Right);
        let devices = Devices {
            keys: &keys,
            buttons: &buttons,
            wheel: 1.,
        };
        let cfg = Some(&config);
        assert!(devices.pressed("+attack", cfg));
        assert!(devices.pressed("+jump", cfg));
        assert!(!devices.pressed("+forward", cfg), "explicitly unbound");
        assert!(devices.just_pressed("invprev", cfg), "wheel up");
        assert!(!devices.just_pressed("invnext", cfg));
        assert!(
            devices.pressed("+forward", None),
            "defaults without a config"
        );
    }

    #[test]
    fn keyboard_look_turns_pitches_and_strafes_and_klook_suppresses_mouse() {
        let mut config = Config::default();
        for (action, key) in [
            ("+right", "ArrowRight"),
            ("+left", "ArrowLeft"),
            ("+lookup", "ArrowUp"),
            ("+lookdown", "ArrowDown"),
            ("+strafe", "KeyX"),
            ("+klook", "KeyV"),
            ("+moveup", "KeyE"),
            ("+movedown", "KeyQ"),
        ] {
            config.keys.insert(action.into(), key.into());
        }
        let mut keys = ButtonInput::<KeyCode>::default();
        let buttons = ButtonInput::<MouseButton>::default();
        let mouse = AccumulatedMouseMotion { delta: Vec2::ZERO };
        let mut mouse_filter = hl2_ui::input::MouseFilter::default();
        let mut sim = crate::simulation::Simulation::new(
            &modkit_core::World::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        );

        keys.press(KeyCode::ArrowRight);
        keys.press(KeyCode::ArrowUp);
        apply_active_controls(
            &Devices {
                keys: &keys,
                buttons: &buttons,
                wheel: 0.,
            },
            Some(&config),
            (false, false),
            (&mouse, &mut mouse_filter),
            &mut sim,
            None,
            0.1,
        );
        assert!(
            (sim.yaw - (-CL_YAWSPEED.to_radians() * 0.1)).abs() < 1e-5,
            "yaw {}",
            sim.yaw
        );
        assert!(
            (sim.pitch - CL_PITCHSPEED.to_radians() * 0.1).abs() < 1e-5,
            "pitch {}",
            sim.pitch
        );

        keys = ButtonInput::default();
        keys.press(KeyCode::ArrowRight);
        keys.press(KeyCode::KeyX);
        keys.press(KeyCode::KeyE);
        keys.press(KeyCode::KeyQ);
        let yaw_before = sim.yaw;
        apply_active_controls(
            &Devices {
                keys: &keys,
                buttons: &buttons,
                wheel: 0.,
            },
            Some(&config),
            (false, false),
            (&mouse, &mut mouse_filter),
            &mut sim,
            None,
            0.1,
        );
        assert_eq!(sim.yaw, yaw_before, "+strafe arrows must not turn");
        assert_eq!(sim.input.side, 1.);
        assert_eq!(sim.input.up, 0., "both cancel");

        keys = ButtonInput::default();
        keys.press(KeyCode::KeyV);
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::ArrowRight);
        let pitch_before = sim.pitch;
        let mouse = AccumulatedMouseMotion {
            delta: Vec2::new(100., 0.),
        };
        apply_active_controls(
            &Devices {
                keys: &keys,
                buttons: &buttons,
                wheel: 0.,
            },
            Some(&config),
            (false, false),
            (&mouse, &mut mouse_filter),
            &mut sim,
            None,
            0.1,
        );
        assert!(
            (sim.yaw - (yaw_before - CL_YAWSPEED.to_radians() * 0.1)).abs() < 1e-5,
            "+klook must suppress mouse look, yaw {}",
            sim.yaw
        );
        assert_eq!(sim.input.forward, 0.);
        assert!((sim.pitch - pitch_before - CL_PITCHSPEED.to_radians() * 0.1).abs() < 1e-5);
    }

    #[test]
    fn suit_zoom_binding_and_sensitivity_scale_match_retail_defaults() {
        let mut keys = ButtonInput::<KeyCode>::default();
        let buttons = ButtonInput::<MouseButton>::default();
        keys.press(KeyCode::KeyZ);
        let devices = Devices {
            keys: &keys,
            buttons: &buttons,
            wheel: 0.,
        };
        assert!(devices.pressed("+zoom", None));

        let mut game = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        assert_eq!(zoom_sensitivity_scale(Some(&game)), 1.);
        game.inventory.suit = true;
        game.scene.time = 10.;
        assert!(game.inventory.start_suit_zoom(10.));
        game.scene.time = 10.4;
        assert!((zoom_sensitivity_scale(Some(&game)) - 25. / 75.).abs() < 1e-4);
    }

    #[test]
    fn phys_swap_toggles_between_gravity_gun_and_previous_weapon() {
        let mut game = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
        game.weapons.insert(
            "weapon_pistol".into(),
            hl2_simulation::gameplay::Weapon {
                class: "weapon_pistol".into(),
                ..Default::default()
            },
        );
        game.weapons.insert(
            "weapon_physcannon".into(),
            hl2_simulation::gameplay::Weapon {
                class: "weapon_physcannon".into(),
                ..Default::default()
            },
        );
        game.inventory
            .give("weapon_pistol", &game.weapons, game.scene.time);
        game.inventory
            .grant_without_switch("weapon_physcannon", &game.weapons);
        assert_eq!(game.inventory.active, "weapon_pistol");

        let mut physics = hl2_simulation::physics::Physics::default();
        let player = modkit_core::movement::Player::new(glam::Vec3::ZERO);
        game.actions.push(crate::gameplay::Action::PhysSwap);
        game.tick(
            &mut physics,
            &player,
            glam::Vec3::ZERO,
            glam::Vec3::X,
            false,
        );
        assert_eq!(game.inventory.active, "weapon_physcannon");

        game.actions.push(crate::gameplay::Action::PhysSwap);
        game.tick(
            &mut physics,
            &player,
            glam::Vec3::ZERO,
            glam::Vec3::X,
            false,
        );
        assert_eq!(game.inventory.active, "weapon_pistol");
    }
}
