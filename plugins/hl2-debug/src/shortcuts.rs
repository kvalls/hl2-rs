//! The commands behind the default developer keys, and which of them a key press may run.
use crate::commands::{Host, Request};
use hl2_ui::{
    config::Config,
    console::{Console, Effect},
};
use source_ui::console::command::{Arg, Outcome, Spec, parse};

/// What the default keys run, as `bind` stores it.
pub const OVERLAY: &str = "incrementvar debug_overlay 0 2 1";
pub const NOCLIP: &str = "debug_noclip";
pub const LOADOUT: &str = "debug_loadout";
pub const SPAWN_MENU: &str = "debug_spawn_menu";

/// Earlier builds saved the loadout key under this name, which was no console command.
const RETIRED_LOADOUT: &str = "loadout";

pub(super) const SPECS: [Spec<Console>; 4] = [
    Spec {
        name: "debug_overlay",
        help: "debug_overlay [0|1|2]: the developer overlay: none, one line at the top and bottom, or also the key hints (saved)",
        args: &[Arg::Values(&["0", "1", "2"])],
        run: debug_overlay,
        value: Some(|console| Some(crate::overlay::level(&console.config).to_string())),
        setting: None,
    },
    plain(
        NOCLIP,
        "debug_noclip: noclip without sv_cheats",
        |_, _, _| Ok(Some(Effect::Noclip)),
    ),
    plain(
        LOADOUT,
        "debug_loadout: impulse 101 (weapons, ammunition and the suit) without sv_cheats",
        |_, _, _| Ok(Some(Effect::Loadout)),
    ),
    plain(
        SPAWN_MENU,
        "debug_spawn_menu: open or close the NPC and prop spawn menu",
        |_, _, _| Ok(Some(Console::effect(Request::SpawnMenu))),
    ),
];

const fn plain(
    name: &'static str,
    help: &'static str,
    run: source_ui::console::command::Handler<Console>,
) -> Spec<Console> {
    Spec {
        name,
        help,
        args: &[],
        run,
        value: None,
        setting: None,
    }
}

/// Silent when it sets the level, like any variable: a key usually does.
fn debug_overlay(console: &mut Console, spec: &Spec<Console>, args: &[String]) -> Outcome<Effect> {
    match args {
        [] => {
            let level = crate::overlay::level(&console.config);
            console.log(format!("\"{}\" = \"{level}\"", spec.name));
            Ok(None)
        }
        [level] => match parse::<u8>(level) {
            Ok(level @ 0..=crate::overlay::HINTS) => {
                crate::overlay::save_level(console, level);
                Ok(Some(Console::effect(Request::DebugOverlay(level))))
            }
            _ => Err(spec.usage()),
        },
        _ => Err(spec.usage()),
    }
}

/// Moves a saved loadout key, also a cleared one, to the command that took its place.
pub(super) fn adopt_loadout_key(console: &mut Console) {
    let keys = &mut console.config.keys;
    if let Some(key) = keys.remove(RETIRED_LOADOUT) {
        keys.insert(LOADOUT.into(), key);
    }
}

/// The key bound to `command`, as the keyboard options show it.
pub(super) fn key_label(config: &Config, command: &str) -> Option<String> {
    let key = config.keys.get(command).filter(|key| !key.is_empty())?;
    Some(source_ui::keys::display_name(key))
}

/// What the game is doing when a key goes down.
#[derive(Clone, Copy, Debug)]
pub struct Situation {
    /// The keys control the game (`State::shortcuts_allowed`).
    pub controls: bool,
    /// A map is played: not paused, not between two maps.
    pub playing: bool,
}

/// Whether `command`'s key may run it. The overlay key works everywhere and the spawn menu's
/// closes the menu again, also while a text field has the keyboard: there only a function key
/// counts, since any other is typing.
pub fn may_run(config: &Config, command: &str, now: Situation) -> bool {
    let function_key = || {
        let key = config
            .keys
            .get(command)
            .and_then(|key| key.strip_prefix('F'));
        key.is_some_and(|number| number.parse::<u8>().is_ok())
    };
    match command {
        OVERLAY => now.controls || function_key(),
        SPAWN_MENU => now.playing && (now.controls || function_key()),
        _ => now.controls,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_tests::console;

    fn key(console: &Console, command: &str) -> Option<String> {
        console.config.keys.get(command).cloned()
    }

    #[test]
    fn the_default_keys_run_the_commands_and_can_be_rebound() {
        let mut console = console();
        for (label, command) in [
            ("F1", OVERLAY),
            ("F2", NOCLIP),
            ("F3", LOADOUT),
            ("F4", SPAWN_MENU),
        ] {
            assert_eq!(key(&console, command).as_deref(), Some(label));
            console.submit(&format!("bind {label}"));
            assert_eq!(
                console.shell.panel.output.back().unwrap().text,
                format!("\"{label}\" = \"{command}\"")
            );
        }
        console.submit("bind n debug_noclip; unbind F4");
        assert_eq!(key_label(&console.config, NOCLIP).as_deref(), Some("N"));
        assert_eq!(key_label(&console.config, SPAWN_MENU), None);
    }

    #[test]
    fn noclip_and_loadout_need_no_cheats() {
        let mut console = console();
        assert!(!console.cheats);
        assert!(console.submit("noclip; impulse 101").is_empty());
        assert_eq!(
            console.submit("debug_noclip; debug_loadout; debug_spawn_menu"),
            [
                Effect::Noclip,
                Effect::Loadout,
                Console::effect(Request::SpawnMenu)
            ]
        );
    }

    #[test]
    fn the_overlay_key_steps_through_the_levels_and_the_level_is_saved() {
        let mut console = console();
        for level in [1, 2, 0, 1] {
            assert_eq!(
                console.submit(OVERLAY),
                [Console::effect(Request::DebugOverlay(level))]
            );
            assert_eq!(crate::overlay::level(&console.config), level);
            assert_eq!(console.cvar_value("debug_overlay"), Some(level.to_string()));
        }
        assert!(console.submit("debug_overlay 3; debug_overlay").is_empty());
        assert_eq!(
            console.shell.panel.output.back().unwrap().text,
            "\"debug_overlay\" = \"1\""
        );
    }

    #[test]
    fn a_saved_loadout_key_moves_to_the_command() {
        for saved in ["F3", "KeyL", ""] {
            let mut console = Console::default();
            console.config.keys.insert("loadout".into(), saved.into());
            let mut extensions = hl2_ui::extensions::Extensions::default();
            crate::register(&mut extensions).unwrap();
            extensions.install(&mut console);
            assert_eq!(key(&console, "loadout"), None);
            assert_eq!(key(&console, LOADOUT).as_deref(), Some(saved));
        }
    }

    #[test]
    fn only_function_keys_count_while_something_else_has_the_keyboard() {
        let mut console = console();
        let typing = Situation {
            controls: false,
            playing: true,
        };
        let menu = Situation {
            controls: false,
            playing: false,
        };
        let allowed = |console: &Console, now| {
            [OVERLAY, NOCLIP, LOADOUT, SPAWN_MENU].map(|c| may_run(&console.config, c, now))
        };
        assert_eq!(allowed(&console, typing), [true, false, false, true]);
        assert_eq!(allowed(&console, menu), [true, false, false, false]);
        console.submit(&format!("bind o \"{OVERLAY}\"; bind p {SPAWN_MENU}"));
        assert_eq!(allowed(&console, typing), [false; 4]);
        let game = Situation {
            controls: true,
            playing: true,
        };
        assert_eq!(allowed(&console, game), [true; 4]);
    }
}
