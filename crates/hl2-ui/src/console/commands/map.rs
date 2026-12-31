//! Maps and the campaign: loading maps, the main menu and its background map, skill and save
//! data.

use super::{Outcome, Spec};
use crate::console::{Console, Effect, Mode};
use source_ui::console::command::{flag, parse, Invalid};

fn parse_map_name(spec: &Spec, args: &[String], cmd: &str) -> Result<String, String> {
    if args.len() != 1 {
        return Err(spec.usage());
    }
    let map = args[0].strip_suffix(".bsp").unwrap_or(&args[0]);
    if map.is_empty()
        || map.len() > 128
        || !map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(format!("{cmd}: use a simple installed map name"));
    }
    Ok(map.to_owned())
}

pub(super) fn map(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    Ok(Some(Effect::Map(parse_map_name(spec, args, "map")?)))
}

pub(super) fn changelevel(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    Ok(Some(Effect::Map(parse_map_name(
        spec,
        args,
        "changelevel",
    )?)))
}

pub(super) fn map_background(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.len() != 1 {
        return Err(spec.usage());
    }
    let map = args[0].strip_suffix(".bsp").unwrap_or(&args[0]);
    if map.is_empty()
        || map.len() > 128
        || !map.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("map_background: use a simple installed map name".into());
    }
    let current = console.loaded_map.as_ref().map(|m| m.game.as_str());
    let background = console.game_map(map, current);
    // For this run only: the engine stores no background choice (the stored one is the chapter
    // background the menus pick, as retail derives it from the unlocked chapters).
    if console.is_loading() && !console.background_level {
        return Ok(None);
    }
    console.start_background_loading(&background.game, &background.map);
    Ok(Some(Effect::MainMenuMap(background)))
}

pub(super) fn skill_value(console: &Console) -> Option<String> {
    Some(console.config.gameplay.skill.to_string())
}

pub(super) fn set_skill(console: &mut Console, arg: &str) -> Result<(), Invalid> {
    let skill = parse::<u8>(arg)?;
    if !(1..=3).contains(&skill) {
        return Err(Invalid::Usage);
    }
    console.config.gameplay.skill = skill;
    Ok(())
}

pub(super) fn commentary_value(console: &Console) -> Option<String> {
    Some(
        if console.config.gameplay.commentary {
            "1"
        } else {
            "0"
        }
        .into(),
    )
}

pub(super) fn set_commentary(console: &mut Console, arg: &str) -> Result<(), Invalid> {
    console.config.gameplay.commentary = flag(arg)?;
    Ok(())
}

pub(super) fn migrate_episodic_data(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    console.log("migrate_episodic_data: save data migration is not implemented in this build");
    Ok(None)
}

/// `gamemenucommand <command>`: a game menu command as a menu entry runs it.
pub(super) fn gamemenucommand(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.is_empty() {
        return Err(spec.usage());
    }
    let effects = console.game_menu_command(&args.join(" "));
    console.deferred.extend(effects);
    Ok(None)
}

/// `startupmenu [force]`: the engine's initial-menu command, which maps send through
/// `point_clientcommand` when the game ends (`d3_breen_01`, the credits map). Unless a level
/// is loading it disconnects and opens the main menu over the background map. `force` only
/// skips the developer-mode check, which this console has no cvar for.
pub(super) fn startupmenu(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.len() > 1
        || args
            .first()
            .is_some_and(|a| !a.eq_ignore_ascii_case("force"))
    {
        return Err(spec.usage());
    }
    if console.is_loading() {
        return Ok(None);
    }
    Ok(console.return_to_main_menu())
}

/// `gameui_activate`: shows the pause menu over a game (the main menu is already shown).
pub(super) fn gameui_activate(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    if console.mode() == Mode::Gameplay && !console.background_level() {
        console.set_mode(Mode::Pause);
    }
    Ok(None)
}

/// `gameui_hide`: back to the game, closing the menus (not over a menu background level).
pub(super) fn gameui_hide(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    if !console.background_level() {
        console.set_mode(Mode::Gameplay);
    }
    Ok(None)
}

#[cfg(test)]
mod game_ui_tests {
    use crate::console::{Console, Mode};

    #[test]
    fn startupmenu_leaves_the_game_for_the_main_menu() {
        // d3_breen_01 and the credits map end the game with `startupmenu force`.
        let mut console = Console::default();
        assert_eq!(console.mode(), Mode::Gameplay);
        console.submit("startupmenu force");
        assert_eq!(console.mode(), Mode::MainMenu);
        console.set_mode(Mode::Gameplay);
        console.submit("startupmenu now");
        assert_eq!(console.mode(), Mode::Gameplay, "usage error");
    }

    #[test]
    fn showconsole_and_hideconsole_open_and_close_without_toggling() {
        let mut console = Console::default();
        console.submit("showconsole");
        assert!(console.console_open());
        console.submit("showconsole");
        assert!(console.console_open(), "a second showconsole keeps it open");
        console.submit("hideconsole");
        assert!(!console.console_open());
        console.submit("hideconsole");
        assert!(!console.console_open());
    }

    #[test]
    fn game_ui_commands_open_the_pause_menu_and_options_and_close_them() {
        let mut console = Console::default();
        assert_eq!(console.mode(), Mode::Gameplay);
        console.submit("gameui_activate");
        assert_eq!(console.mode(), Mode::Pause);
        console.submit("gamemenucommand OpenOptionsDialog");
        assert_eq!(console.mode(), Mode::Options);
        console.submit("gameui_hide");
        assert_eq!(console.mode(), Mode::Gameplay);
        console.submit("gamemenucommand OpenOptionsDialog");
        assert_eq!(console.mode(), Mode::Options);
    }

    #[test]
    fn startup_commands_wait_for_the_first_level_and_their_menus_stay_open() {
        let mut console = Console::default();
        console.queue_startup_commands(vec![
            "gamemenucommand OpenOptionsDialog".into(),
            "toggleconsole".into(),
        ]);
        assert!(console.startup_pending());
        assert_eq!(console.mode(), Mode::Gameplay);
        console.level_loaded(false);
        assert!(!console.startup_pending());
        assert_eq!(console.mode(), Mode::Console);
        assert_eq!(
            console.open_windows(),
            [
                crate::console::Window::Options,
                crate::console::Window::Console
            ]
        );
    }

    #[test]
    fn only_a_matching_background_failure_releases_startup_commands() {
        let mut console = Console::default();
        console.start_background_loading("hl2", "background01");
        console.queue_startup_commands(vec!["showconsole".into()]);
        console.background_load_failed_for_map("other", "background01", "stale");
        assert!(console.is_background_loading() && console.startup_pending());
        assert!(!console.console_open());
        console.background_load_failed_for_map("hl2", "background01", "decode failed");
        assert!(!console.is_background_loading() && !console.startup_pending());
        assert!(console.console_open());
    }

    #[test]
    fn escape_after_a_failed_first_background_cannot_enter_an_empty_world() {
        for worker_started in [true, false] {
            let mut console = Console::default();
            console.start_background_loading("hl2", "background01");
            if worker_started {
                console.background_load_failed_for_map("hl2", "background01", "decode failed");
            } else {
                console.loading_failed("worker unavailable");
            }
            assert!(console.loaded_map.is_none());
            assert!(!console.is_loading());
            console.escape_pressed();
            console.escape_released();
            assert_eq!(console.mode(), Mode::MainMenu);
        }
    }

    #[test]
    fn a_bad_first_map_leaves_no_game_to_resume() {
        let mut console = Console::default();
        console.start_loading_for_game("hl2", "missing");
        console.loading_failed("missing map");
        assert!(console.paused());
        console.escape();
        assert!(!console.modal_dialog_open());
        console.escape();
        console.submit("gameui_hide");
        assert_eq!(console.mode(), Mode::MainMenu);
        assert!(console.loaded_map.is_none());
    }

    #[test]
    fn a_failed_level_change_keeps_gameplay_paused_until_a_retry_succeeds() {
        let mut console = Console::default();
        console.level_loaded_for_map("hl2", "current", false);
        console.start_level_change("hl2", "next");
        console.loading_failed("decode failed");
        assert!(console.modal_dialog_open() && !console.is_loading());
        assert!(console.paused());
        console.escape();
        assert!(!console.modal_dialog_open() && console.paused());
        assert_eq!(console.loaded_map.as_ref().unwrap().map, "current");
        console.start_loading_for_game("hl2", "next");
        console.level_loaded_for_map("hl2", "next", false);
        assert!(!console.modal_dialog_open() && !console.paused());
        assert_eq!(console.loaded_map.as_ref().unwrap().map, "next");
    }

    #[test]
    fn a_level_change_draws_no_loading_screen_until_it_fails() {
        let mut console = Console::default();
        console.canvas.resize(1280., 720.);
        console.start_level_change("hl2", "d1_trainstation_05");
        assert!(console.is_level_change() && console.is_loading());
        assert!(console.modal_dialog_open(), "no key reaches the menu");
        console.draw(0.);
        assert!(console.canvas.drain().is_empty(), "the picture stands");
        console.loading_failed("no such map");
        assert!(!console.is_level_change());
        console.draw(0.);
        assert!(!console.canvas.drain().is_empty(), "the error is shown");
    }

    #[test]
    fn map_command_emits_effect_without_opening_loading_dialog() {
        let mut console = Console::default();
        console.toggle();
        let effects = console.submit("map d1_t");
        assert_eq!(effects, vec![crate::console::Effect::Map("d1_t".into())]);
        assert!(console.loading_dialog.is_none());
        assert!(!console.is_loading());
    }
}
