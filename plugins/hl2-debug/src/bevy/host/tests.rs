//! Developer state, tuning keys and hook behavior, driven through the runtime extension contract.
use super::State;
use super::input::{DebugTuningInput, process_debug_tuning_keys, select_viewmodel_debug_target};
use crate::bevy::input::{
    DebugRepeats, KeyAdjustRepeat, VIEWMODEL_ADJUST_KEYS, adjust_viewmodel_framing,
    reset_viewmodel_debug_weapon, viewmodel_adjust_step,
};
use crate::commands::Request;
use crate::viewmodel::ViewmodelDebug;
use bevy::prelude::{ButtonInput, KeyCode};
use hl2_bevy::extensions::{Context, RuntimeExtension};
use hl2_bevy::simulation::Simulation;
use hl2_bevy::ui_host::Console;
use hl2_ui::console::Mode;
use hl2_ui::extensions::{FramingProfiles, STANDARD_PROFILE};
use modkit_core::viewmodel::ViewmodelFraming;

/// Stands in for any contributor: hl2-debug only ever sees its profile ids.
#[derive(Debug)]
struct TestProfiles;
impl FramingProfiles for TestProfiles {
    fn profile_at(&self, aspect: f32) -> &'static str {
        if aspect < 1. {
            "narrow"
        } else {
            STANDARD_PROFILE
        }
    }
    fn endpoint(&self, weapon: &str, profile: &str) -> ViewmodelFraming {
        if profile == "narrow" {
            ViewmodelFraming {
                fov_offset: 0.,
                offset: [weapon.len() as f32, 0., 0.],
            }
        } else {
            ViewmodelFraming::ZERO
        }
    }
}

const ASPECT: f32 = 16. / 9.;

fn simulation() -> Simulation {
    Simulation::new(
        &modkit_core::World::default(),
        glam::Vec3::ZERO,
        0.,
        0.,
        false,
        vec![],
    )
}

/// A console with this plugin installed, as the application builds it.
fn console() -> Console {
    let mut source = hl2_ui::console::Console::default();
    let mut extensions = hl2_ui::extensions::Extensions::default();
    crate::register(&mut extensions).unwrap();
    extensions.install(&mut source);
    Console::new(source)
}

fn request(state: &mut State, sim: &mut Simulation, ui: &mut Console, request: Request) {
    let event = serde_json::to_value(request).unwrap();
    assert!(state.effect(
        &mut Context {
            simulation: sim,
            gameplay: None,
            console: Some(ui)
        },
        &event,
    ));
}

fn tune(
    state: &mut State,
    sim: &mut Simulation,
    ui: &mut Console,
    repeats: &mut DebugRepeats,
    keys: &ButtonInput<KeyCode>,
) {
    let input = DebugTuningInput {
        keys,
        time: Some(0.),
        aspect: ASPECT,
    };
    process_debug_tuning_keys(state, sim, None, Some(ui), input, repeats);
}

fn press(
    state: &mut State,
    sim: &mut Simulation,
    ui: &mut Console,
    repeats: &mut DebugRepeats,
    key: KeyCode,
) {
    let mut keys = ButtonInput::default();
    keys.press(key);
    tune(state, sim, ui, repeats, &keys);
}

fn held_keys(codes: &[KeyCode]) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::default();
    for &key in codes {
        keys.press(key);
        keys.clear_just_pressed(key);
    }
    keys
}

/// What the tuning step does the frame after `viewmodel_debug_mode 1`.
fn enable_viewmodel_debug(debug: &mut ViewmodelDebug, weapon: &str, aspect: f32) {
    debug.enabled = true;
    select_viewmodel_debug_target(
        debug,
        weapon,
        TestProfiles.profile_at(aspect),
        &TestProfiles,
    );
}

#[test]
fn tweak_mode_loads_the_selected_direct_profile() {
    let mut debug = ViewmodelDebug::default();
    enable_viewmodel_debug(&mut debug, "weapon_physcannon", 9. / 16.);
    assert!(debug.enabled);
    assert_eq!(debug.weapon, "weapon_physcannon");
    assert_eq!(debug.profile, Some("narrow"));
    assert_eq!(
        debug.framing,
        TestProfiles.endpoint("weapon_physcannon", "narrow")
    );

    debug = ViewmodelDebug::default();
    assert!(!debug.enabled);
    assert!(debug.edits.is_empty());
}

#[test]
fn viewmodel_debug_keeps_separate_weapon_and_aspect_edits_until_reset() {
    let mut debug = ViewmodelDebug::default();
    enable_viewmodel_debug(&mut debug, "weapon_physcannon", 9. / 16.);
    debug.framing.fov_offset = 1.25;
    select_viewmodel_debug_target(&mut debug, "weapon_pistol", "narrow", &TestProfiles);
    assert_eq!(
        debug.framing,
        TestProfiles.endpoint("weapon_pistol", "narrow")
    );
    debug.framing.offset[2] = -2.75;
    select_viewmodel_debug_target(&mut debug, "weapon_physcannon", "narrow", &TestProfiles);
    assert_eq!(debug.framing.fov_offset, 1.25);
    select_viewmodel_debug_target(
        &mut debug,
        "weapon_physcannon",
        STANDARD_PROFILE,
        &TestProfiles,
    );
    assert_eq!(debug.framing, ViewmodelFraming::default());
    select_viewmodel_debug_target(&mut debug, "weapon_pistol", "narrow", &TestProfiles);
    assert_eq!(debug.framing.offset[2], -2.75);

    debug = ViewmodelDebug::default();
    assert!(!debug.enabled);
    assert!(debug.edits.is_empty());
}

#[test]
fn viewmodel_debug_adjustment_keys_use_expected_axes_and_precision() {
    let mut framing = ViewmodelFraming {
        fov_offset: 0.0,
        offset: [0.0, 0.0, -11.5],
    };
    assert!(adjust_viewmodel_framing(
        &mut framing,
        &[
            KeyCode::BracketRight,
            KeyCode::Period,
            KeyCode::ArrowUp,
            KeyCode::ArrowLeft
        ],
        0.1
    ));
    assert_eq!(framing.fov_offset, 0.1);
    assert_eq!(framing.offset, [0.1, 0.1, -11.4]);

    assert!(adjust_viewmodel_framing(
        &mut framing,
        &[
            KeyCode::BracketLeft,
            KeyCode::Comma,
            KeyCode::ArrowDown,
            KeyCode::ArrowRight
        ],
        0.01
    ));
    assert_eq!(framing.fov_offset, 0.09);
    assert_eq!(framing.offset, [0.09, 0.09, -11.41]);
}

#[test]
fn viewmodel_adjust_step_follows_shift_and_alt() {
    assert_eq!(viewmodel_adjust_step(&held_keys(&[])), 0.1);
    assert_eq!(
        viewmodel_adjust_step(&held_keys(&[KeyCode::ShiftRight])),
        1.0
    );
    assert_eq!(viewmodel_adjust_step(&held_keys(&[KeyCode::AltLeft])), 0.01);
    assert_eq!(
        viewmodel_adjust_step(&held_keys(&[KeyCode::ShiftLeft, KeyCode::AltRight])),
        0.01
    );
}

#[test]
fn viewmodel_debug_adjust_keys_repeat_like_options_keyboard_arrows() {
    let mut repeat = KeyAdjustRepeat::default();
    let mut pressed = ButtonInput::default();
    pressed.press(KeyCode::ArrowUp);
    assert_eq!(
        repeat.update(&pressed, Some(0.0), VIEWMODEL_ADJUST_KEYS),
        vec![KeyCode::ArrowUp]
    );

    let held = held_keys(&[KeyCode::ArrowUp]);
    assert!(
        repeat
            .update(&held, Some(0.2), VIEWMODEL_ADJUST_KEYS)
            .is_empty()
    );
    assert_eq!(
        repeat.update(&held, Some(0.4), VIEWMODEL_ADJUST_KEYS),
        vec![KeyCode::ArrowUp]
    );
    assert!(
        repeat
            .update(&held, Some(0.44), VIEWMODEL_ADJUST_KEYS)
            .is_empty()
    );
    assert_eq!(
        repeat.update(&held, Some(0.45), VIEWMODEL_ADJUST_KEYS),
        vec![KeyCode::ArrowUp]
    );

    let mut both = held.clone();
    both.press(KeyCode::ArrowLeft);
    assert_eq!(
        repeat.update(&both, Some(0.5), VIEWMODEL_ADJUST_KEYS),
        vec![KeyCode::ArrowLeft]
    );
    both.clear_just_pressed(KeyCode::ArrowLeft);
    assert_eq!(
        repeat.update(&both, Some(0.9), VIEWMODEL_ADJUST_KEYS),
        vec![KeyCode::ArrowLeft]
    );
    assert!(
        repeat
            .update(&held, Some(1.0), VIEWMODEL_ADJUST_KEYS)
            .is_empty()
    );
}

#[test]
fn reset_zeroes_the_selected_weapon_profile_to_zero_offsets() {
    let mut debug = ViewmodelDebug::default();
    enable_viewmodel_debug(&mut debug, "weapon_physcannon", 9. / 16.);
    debug.framing.fov_offset = 1.5;
    debug.framing.offset = [2.0, -3.0, -4.0];
    debug.edits.insert(
        ("weapon_pistol".into(), "narrow"),
        ViewmodelFraming {
            fov_offset: 8.0,
            offset: [0.0, 0.0, -9.0],
        },
    );
    assert!(reset_viewmodel_debug_weapon(&mut debug));
    assert_eq!(debug.framing, ViewmodelFraming::ZERO);
    debug.edits.insert(
        (debug.weapon.clone(), debug.profile.unwrap()),
        debug.framing,
    );
    assert!(!reset_viewmodel_debug_weapon(&mut debug));
    select_viewmodel_debug_target(&mut debug, "weapon_pistol", "narrow", &TestProfiles);
    assert_eq!(debug.framing.fov_offset, 8.0);
    select_viewmodel_debug_target(&mut debug, "weapon_physcannon", "narrow", &TestProfiles);
    assert_eq!(debug.framing, ViewmodelFraming::ZERO);
}

#[test]
fn background_debug_keys_adjust_fov_and_opacity_in_paused_main_menu() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    let mut repeats = DebugRepeats::default();
    sim.background_level = true;
    sim.paused = true;
    state.background_debug.enabled = true;
    assert!(sim.paused());
    ui.source.presentation.capture_menu_navigation = true;
    let mut key = |state: &mut State, sim: &mut Simulation, ui: &mut Console, code: KeyCode| {
        press(state, sim, ui, &mut repeats, code);
    };

    // Period raises opacity by 1%.
    key(&mut state, &mut sim, &mut ui, KeyCode::Period);
    assert_eq!(state.background_debug.blur_opacity, 51);
    assert_eq!(ui.source.presentation.background_opacity, Some(51));

    // Quick background swaps.
    for (code, map, game) in [
        (KeyCode::Digit2, "ep1_background01", "episodic"),
        (KeyCode::Digit3, "ep2_background01", "ep2"),
        (KeyCode::Digit4, "background01", "lostcoast"),
        (KeyCode::Digit1, "background01", "hl2"),
    ] {
        key(&mut state, &mut sim, &mut ui, code);
        assert_eq!(ui.map_request.as_deref(), Some(map));
        assert_eq!(ui.map_request_game.as_deref(), Some(game));
        assert_eq!(state.background_debug.map_name, map);
    }

    // Brackets rotate through chapter backgrounds, wrapping at both ends, and leave opacity alone.
    key(&mut state, &mut sim, &mut ui, KeyCode::BracketLeft);
    assert_eq!(ui.map_request.as_deref(), Some("background01"));
    assert_eq!(ui.map_request_game.as_deref(), Some("lostcoast"));
    key(&mut state, &mut sim, &mut ui, KeyCode::BracketRight);
    assert_eq!(ui.map_request.as_deref(), Some("background01"));
    assert_eq!(ui.map_request_game.as_deref(), Some("hl2"));
    assert_eq!(state.background_debug.blur_opacity, 51);

    // Comma lowers opacity by 1%.
    key(&mut state, &mut sim, &mut ui, KeyCode::Comma);
    assert_eq!(state.background_debug.blur_opacity, 50);
    assert_eq!(ui.source.presentation.background_opacity, Some(50));

    // Left toggles 0, right toggles 100.
    for (code, expected) in [
        (KeyCode::ArrowLeft, 0),
        (KeyCode::ArrowLeft, 50),
        (KeyCode::ArrowRight, 100),
        (KeyCode::ArrowRight, 50),
    ] {
        key(&mut state, &mut sim, &mut ui, code);
        assert_eq!(state.background_debug.blur_opacity, expected);
    }

    // Up and down adjust FOV, 0 resets it.
    key(&mut state, &mut sim, &mut ui, KeyCode::ArrowUp);
    let raised = state.background_debug.fov.unwrap();
    key(&mut state, &mut sim, &mut ui, KeyCode::ArrowDown);
    assert!(state.background_debug.fov.unwrap() < raised);
    key(&mut state, &mut sim, &mut ui, KeyCode::Digit0);
    assert_eq!(state.background_debug.fov, None);

    // The open console keeps the keys.
    ui.source.set_mode(Mode::Console);
    key(&mut state, &mut sim, &mut ui, KeyCode::Comma);
    assert_eq!(state.background_debug.blur_opacity, 50);
}

#[test]
fn minus_toggles_once_per_press_only_in_background_debug_outside_console() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    let mut repeats = DebugRepeats::default();
    sim.background_level = true;
    state.background_debug.enabled = true;
    ui.source.canvas.resize(1280., 720.);
    ui.source.presentation.capture_menu_navigation = true;
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Minus);

    tune(&mut state, &mut sim, &mut ui, &mut repeats, &keys);
    assert!(crate::standard_background::forced(&ui.source.config.video));
    assert_eq!(state.background_debug.blur_texture_name, "background01");
    keys.clear();
    assert!(keys.pressed(KeyCode::Minus));
    tune(&mut state, &mut sim, &mut ui, &mut repeats, &keys);
    assert!(
        crate::standard_background::forced(&ui.source.config.video),
        "held key must not repeat"
    );
    keys.release(KeyCode::Minus);
    keys.press(KeyCode::Minus);
    tune(&mut state, &mut sim, &mut ui, &mut repeats, &keys);
    assert!(!crate::standard_background::forced(&ui.source.config.video));
    assert_eq!(
        state.background_debug.blur_texture_name,
        "background01_widescreen"
    );
    ui.source.set_mode(Mode::Console);
    keys.release(KeyCode::Minus);
    keys.press(KeyCode::Minus);
    tune(&mut state, &mut sim, &mut ui, &mut repeats, &keys);
    assert!(!crate::standard_background::forced(&ui.source.config.video));
    ui.source.set_mode(Mode::MainMenu);
    state.background_debug.enabled = false;
    tune(&mut state, &mut sim, &mut ui, &mut repeats, &keys);
    assert!(!crate::standard_background::forced(&ui.source.config.video));
}

#[test]
fn viewmodel_tweak_commands_follow_the_gameplay_map_state() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());

    request(&mut state, &mut sim, &mut ui, Request::ViewmodelTweakReset);
    assert!(!state.viewmodel_debug.reset_pending);
    sim.background_level = true;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(true),
    );
    assert!(!state.viewmodel_debug.enabled);
    sim.background_level = false;
    sim.loading = true;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(true),
    );
    assert!(!state.viewmodel_debug.enabled);
    sim.loading = false;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(true),
    );
    assert!(state.viewmodel_debug.enabled);
    request(&mut state, &mut sim, &mut ui, Request::ViewmodelTweakReset);
    assert!(state.viewmodel_debug.reset_pending);
    state.map_changed(&mut sim);
    assert!(!state.viewmodel_debug.enabled && !state.viewmodel_debug.reset_pending);
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(true),
    );
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(false),
    );
    assert!(!state.viewmodel_debug.enabled);
}

#[test]
fn background_and_viewmodel_debug_modes_mutually_exclusive() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());

    sim.background_level = true;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::BackgroundDebugMode(true),
    );
    assert!(state.background_debug.enabled);
    assert!(!state.viewmodel_debug.enabled);

    sim.background_level = false;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::ViewmodelDebugMode(true),
    );
    assert!(state.viewmodel_debug.enabled);
    assert!(!state.background_debug.enabled);

    sim.background_level = true;
    request(
        &mut state,
        &mut sim,
        &mut ui,
        Request::BackgroundDebugMode(true),
    );
    assert!(state.background_debug.enabled);
    assert!(!state.viewmodel_debug.enabled);
}

#[test]
fn artwork_changes_reset_temporary_fov_and_other_config_updates_keep_it() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    let apply = |state: &mut State, force: bool, ui: &mut Console, sim: &mut Simulation| {
        let mut config = ui.source.config.clone();
        config
            .video
            .extensions
            .set_bool(crate::standard_background::SETTING, force);
        sim.standard_background = force;
        state.config_changed(
            &mut Context {
                simulation: sim,
                gameplay: None,
                console: Some(ui),
            },
            &config,
        );
    };

    state.background_debug.fov = Some(65.);
    apply(&mut state, false, &mut ui, &mut sim);
    assert_eq!(
        state.background_debug.fov,
        Some(65.),
        "unrelated config update"
    );
    for force in [true, false, true, false] {
        state.background_debug.fov = Some(70.);
        apply(&mut state, force, &mut ui, &mut sim);
        assert_eq!(state.background_debug.fov, None, "artwork change");
        let expected = hl2_bevy::camera::background_fov(ASPECT, force).to_degrees();
        assert_eq!(state.background_debug.fov(expected), expected);
        state
            .background_debug
            .adjust_fov(&[KeyCode::ArrowUp], 1., expected);
        assert!((state.background_debug.fov(expected) - expected - 1.).abs() < 0.02);
    }
}

#[test]
fn forced_resize_uses_the_normal_projection_baseline() {
    let mut state = State::default();
    let mut ui = console();
    ui.source
        .config
        .video
        .extensions
        .set_bool(crate::standard_background::SETTING, true);
    state.background_debug.enabled = true;
    state.background_debug.last_aspect = Some(4. / 3.);
    crate::bevy::host::background::aspect_changed(
        &mut state.background_debug,
        32. / 9.,
        &mut ui.source,
    );
    let expected = hl2_bevy::camera::background_fov(32. / 9., true).to_degrees();
    assert_eq!(state.background_debug.fov, Some(expected));
    assert!(state.background_debug.lines(expected, true)[4].contains(&format!("{expected:.2}")));
}

#[test]
fn developer_shortcuts_follow_gameplay_input_gates() {
    let (mut state, mut sim) = (State::default(), simulation());
    let keys = ButtonInput::default();
    let buttons = ButtonInput::default();
    let input = |cursor_grabbed| hl2_bevy::extensions::Input {
        keys: &keys,
        buttons: &buttons,
        focused: true,
        cursor_grabbed,
        aspect: ASPECT,
        time: Some(0.),
    };
    assert!(state.shortcuts_allowed(&sim, &input(true)));
    assert!(!state.shortcuts_allowed(&sim, &input(false)), "free cursor");
    state.overlay.open = true;
    assert!(
        state.shortcuts_allowed(&sim, &input(false)),
        "F4 frees the cursor"
    );
    state.overlay.typing = true;
    assert!(!state.shortcuts_allowed(&sim, &input(true)), "typing");
    state.overlay.typing = false;
    sim.paused = true;
    assert!(!state.shortcuts_allowed(&sim, &input(true)), "paused");
    sim.paused = false;
    sim.transition = true;
    assert!(!state.shortcuts_allowed(&sim, &input(true)), "transition");
}

#[test]
fn the_saved_artwork_choice_does_not_count_as_a_change_at_startup() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    let mut config = ui.source.config.clone();
    config
        .video
        .extensions
        .set_bool(crate::standard_background::SETTING, true);
    state.startup(&config);
    state.background_debug.fov = Some(65.);
    state.config_changed(
        &mut Context {
            simulation: &mut sim,
            gameplay: None,
            console: Some(&mut ui),
        },
        &config,
    );
    assert_eq!(state.background_debug.fov, Some(65.));
}

#[test]
fn unknown_script_events_are_not_claimed() {
    let (mut state, mut sim) = (State::default(), simulation());
    assert!(state.script(&mut sim, &serde_json::json!({"developer_overlay": true})));
    assert_eq!(state.dev_overlay, crate::overlay::HINTS);
    assert!(state.script(&mut sim, &serde_json::json!({"developer_overlay": 1})));
    assert_eq!(state.dev_overlay, 1);
    assert!(!state.script(&mut sim, &serde_json::json!({"developer_overlay": 3})));
    assert!(!state.script(&mut sim, &serde_json::json!({"dev_overlay": true})));
    assert!(!state.script(&mut sim, &serde_json::json!({"developer_overlay": "yes"})));
}

#[test]
fn tuning_uses_the_profiles_the_selected_policy_offers() {
    let mut state = State::default();
    let value = ViewmodelFraming {
        fov_offset: 2.,
        offset: [0.; 3],
    };
    state.viewmodel_debug.enabled = true;
    state.viewmodel_debug.weapon = "weapon_rpg".to_owned();
    state.viewmodel_debug.profile = Some(STANDARD_PROFILE);
    state.viewmodel_debug.framing = value;
    let retail: &dyn FramingProfiles = hl2_ui::extensions::VideoPolicy::default()
        .0
        .framing_profiles();
    assert_eq!(state.framing(retail, "weapon_rpg", 9. / 16.), Some(value));
    assert_eq!(state.framing(retail, "weapon_pistol", 9. / 16.), None);
    assert_eq!(
        state.framing(&TestProfiles, "weapon_rpg", 9. / 16.),
        None,
        "another profile"
    );
}

#[test]
fn escape_cancels_selection_then_typing_then_the_panel_before_pause() {
    let mut state = State::default();
    assert!(
        !state.panel_takes_escape(false, false),
        "closed: reaches pause"
    );
    state.overlay.open = true;
    state.overlay.typing = true;
    assert!(
        !state.panel_takes_escape(false, true),
        "a selection goes first"
    );
    assert!(state.overlay.typing && state.overlay.open);
    assert!(
        !state.panel_takes_escape(true, false),
        "paused: the menu has it"
    );
    assert!(state.overlay.typing && state.overlay.open);
    assert!(state.panel_takes_escape(false, false), "typing first");
    assert!(!state.overlay.typing && state.overlay.open);
    assert!(state.panel_takes_escape(false, false), "then the panel");
    assert!(!state.overlay.open);
    assert!(!state.panel_takes_escape(false, false), "then pause");
}

#[test]
fn the_panel_claims_input_only_while_open_with_a_loaded_game() {
    let mut state = State::default();
    let claims = state.panel_claims(true);
    assert!(
        !claims.attacks && !claims.keyboard && !claims.pointer,
        "closed"
    );
    state.overlay.open = true;
    let claims = state.panel_claims(true);
    assert!(claims.attacks && claims.pointer && !claims.keyboard, "open");
    state.overlay.typing = true;
    assert!(state.panel_claims(true).keyboard, "typing");
    let claims = state.panel_claims(false);
    assert!(
        !claims.attacks && !claims.keyboard && !claims.pointer,
        "no game"
    );
}

#[test]
fn zero_resets_the_viewmodel_framing_on_press_only() {
    use crate::bevy::input::reset_key_pressed;
    for key in [KeyCode::Digit0, KeyCode::Numpad0] {
        let mut keys = ButtonInput::default();
        assert!(!reset_key_pressed(&keys));
        keys.press(key);
        assert!(reset_key_pressed(&keys));
        keys.clear_just_pressed(key);
        assert!(!reset_key_pressed(&keys), "holding does not repeat");
    }
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Digit1);
    assert!(!reset_key_pressed(&keys));
}

#[test]
fn adopt_finished_usable_populates_overlay_once_resolved() {
    let mut state = State::default();
    assert!(state.overlay.usable("npc_combine_s").is_empty());
    let listing = super::PropListing::default();
    state.usable_weapons = Some(listing.clone());
    state.adopt_finished_usable();
    assert!(state.usable_weapons.is_some());
    assert!(state.overlay.usable("npc_combine_s").is_empty());

    let mut usable = std::collections::BTreeMap::new();
    usable.insert(
        "npc_combine_s".to_owned(),
        vec![
            "weapon_smg1".to_owned(),
            "weapon_ar2".to_owned(),
            "weapon_shotgun".to_owned(),
        ],
    );
    listing.set(usable).unwrap();
    state.adopt_finished_usable();
    assert!(state.usable_weapons.is_none());
    assert_eq!(
        state.overlay.usable("npc_combine_s"),
        ["weapon_smg1", "weapon_ar2", "weapon_shotgun"]
    );
    assert!(state.overlay.usable("npc_metropolice").is_empty());
}

#[test]
fn loading_status_stays_active_until_spawn_log_grows() {
    let mut state = State::default();
    let mut spawn_log = vec![serde_json::json!({
        "message": "Created npc_combine_s (entity 1)"
    })];

    state.record_spawn_status(1, 1, "Loading npc_vortigaunt...");
    assert_eq!(
        state.loading_status,
        Some((1, "Loading npc_vortigaunt...".to_owned()))
    );
    assert_eq!(
        super::draw::footer_message(&mut state.loading_status, &spawn_log),
        Some("Loading npc_vortigaunt...")
    );
    assert!(state.loading_status.is_some());

    spawn_log.push(serde_json::json!({
        "message": "Created npc_vortigaunt (no weapon) at 0 0 0 yaw 0 (entity 2, 12 ms)"
    }));
    assert_eq!(
        super::draw::footer_message(&mut state.loading_status, &spawn_log),
        Some("Created npc_vortigaunt (no weapon) at 0 0 0 yaw 0 (entity 2, 12 ms)")
    );
    assert!(state.loading_status.is_none());

    state.record_spawn_status(2, 2, "Loading npc_dog...");
    assert!(state.loading_status.is_some());
    state.record_spawn_status(2, 3, "Created npc_metropolice (entity 3)");
    assert!(state.loading_status.is_none());
}

#[test]
fn typing_in_the_live_console_presses_no_developer_shortcut() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    ui.source.enable_live_console(true);
    ui.source.toggle();
    sim.input_claims.keyboard = true;
    let keys = held_keys(&[]);
    let input = hl2_bevy::extensions::Input {
        keys: &keys,
        buttons: &ButtonInput::default(),
        focused: true,
        cursor_grabbed: true,
        aspect: ASPECT,
        time: Some(0.),
    };
    assert!(!state.shortcuts_allowed(&sim, &input));
    sim.input_claims.keyboard = false;
    assert!(state.shortcuts_allowed(&sim, &input));

    // Escape is the console's, not the panel's.
    state.overlay.open = true;
    let mut escape = ButtonInput::default();
    escape.press(KeyCode::Escape);
    let cursor = bevy::window::CursorOptions::default();
    let frame = hl2_bevy::extensions::UiInput {
        keys: &escape,
        buttons: &ButtonInput::default(),
        text: "",
        wheel: 0.,
        delta: 0.,
        pointer: None,
        cursor: &cursor,
        selection_cancelled: false,
    };
    let mut context = Context {
        simulation: &mut sim,
        gameplay: None,
        console: Some(&mut ui),
    };
    state.ui_before(&mut context, &frame);
    assert!(!context.simulation.input_claims.escape);
    assert!(state.console_typing);

    // The console and the panel close each other: the one opened last stays.
    let ui = context.console.as_deref_mut().unwrap();
    state.keep_one_panel(ui);
    assert!(ui.source.console_shown() && !state.overlay.open);
    state.overlay.open = true;
    state.keep_one_panel(ui);
    assert!(!ui.source.console_shown() && state.overlay.open);
    ui.source.toggle();
    state.keep_one_panel(ui);
    assert!(ui.source.console_shown() && !state.overlay.open);
}

#[test]
fn the_developer_keys_run_as_bound_where_they_should() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    ui.source.set_mode(Mode::Gameplay);
    let mut game = hl2_bevy::gameplay::Gameplay::synthetic(modkit_core::World::default());
    let mut press = |state: &mut State, ui: &mut Console, key, cursor_grabbed| {
        sim.paused = ui.source.paused();
        sim.input_claims = hl2_bevy::extensions::InputClaims::default();
        let fly = sim.flying();
        let mut keys = ButtonInput::default();
        keys.press(key);
        let context = &mut Context {
            simulation: &mut sim,
            gameplay: Some(&mut game),
            console: Some(ui),
        };
        let input = hl2_bevy::extensions::Input {
            keys: &keys,
            buttons: &ButtonInput::default(),
            focused: true,
            cursor_grabbed,
            aspect: ASPECT,
            time: Some(0.),
        };
        state.input(context, &input);
        let ui = context.console.as_deref_mut().unwrap();
        let effects = ui.source.input(&Default::default());
        for effect in effects {
            match effect {
                hl2_ui::console::Effect::Extension(event) => {
                    assert!(state.effect(context, &event));
                }
                hl2_ui::console::Effect::Noclip => context.simulation.set_fly(!fly),
                other => panic!("{other:?}"),
            }
        }
        context.simulation.flying()
    };
    // The spawn menu opens, frees the cursor and closes on the same key; flight works beside it.
    press(&mut state, &mut ui, KeyCode::F4, true);
    assert!(state.overlay.open);
    assert!(press(&mut state, &mut ui, KeyCode::F2, false));
    state.overlay.typing = true;
    assert!(press(&mut state, &mut ui, KeyCode::F2, false), "typing");
    press(&mut state, &mut ui, KeyCode::F4, false);
    assert!(!state.overlay.open);

    // Paused, only the overlay key works.
    ui.source.set_mode(Mode::Pause);
    press(&mut state, &mut ui, KeyCode::F1, false);
    press(&mut state, &mut ui, KeyCode::F4, false);
    assert!(press(&mut state, &mut ui, KeyCode::F2, false));
    assert_eq!((state.dev_overlay, state.overlay.open), (1, false));

    // A new key takes over from the old one.
    ui.source.set_mode(Mode::Gameplay);
    ui.source
        .config
        .keys
        .insert("debug_noclip".into(), "KeyN".into());
    assert!(press(&mut state, &mut ui, KeyCode::F2, true));
    assert!(!press(&mut state, &mut ui, KeyCode::KeyN, true));
}

#[test]
fn the_spawn_menu_command_leaves_the_pause_menu() {
    let (mut state, sim, mut ui) = (State::default(), simulation(), console());
    ui.source.set_mode(Mode::Console);
    state.toggle_spawn_menu(&sim, &mut ui);
    assert!(state.overlay.open && ui.source.mode() == Mode::Gameplay);
    state.toggle_spawn_menu(&sim, &mut ui);
    assert!(!state.overlay.open);
}

#[test]
fn a_click_on_the_spawn_menu_takes_the_row_under_the_pointer() {
    use crate::spawn::{Column, PanelTarget};
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    ui.source.set_mode(Mode::Gameplay);
    let mut game = hl2_bevy::gameplay::Gameplay::synthetic(modkit_core::World::default());
    state.overlay.key(crate::spawn::OverlayKey::Toggle);
    let row = PanelTarget::Row(Column::Classes, 3);
    state.hits = vec![([1000., 900., 400., 40.], row)];
    let mut buttons = ButtonInput::default();
    buttons.press(bevy::prelude::MouseButton::Left);
    let before = state.overlay.panel(true, false).classes;
    for (pointer, takes) in [
        (Some(glam::vec2(600., 460.)), false),
        (None, false),
        (Some(glam::vec2(1200., 920.)), true),
    ] {
        let input = hl2_bevy::extensions::UiInput {
            keys: &ButtonInput::default(),
            buttons: &buttons,
            text: "",
            wheel: 0.,
            delta: 0.,
            pointer,
            cursor: &bevy::window::CursorOptions::default(),
            selection_cancelled: false,
        };
        let context = &mut Context {
            simulation: &mut sim,
            gameplay: Some(&mut game),
            console: Some(&mut ui),
        };
        state.after_ui(context, &input);
        let cursor_row = |rows: &[crate::spawn::PanelRow]| rows.iter().position(|r| r.cursor);
        let now = cursor_row(&state.overlay.panel(true, false).classes);
        assert_eq!(now != cursor_row(&before), takes, "{pointer:?}");
    }
}
