//! `gameplay_console`: the console opens over the running game, below the F1 header, instead of
//! over the pause menu, so commands act on live play. The choice is saved.
//! `show_gameplay_console` shows it, or its log alone, whatever that choice is.
use hl2_ui::console::{Console, Effect, LiveView, Mode};
use source_ui::console::command::{Arg, Outcome, Spec, boolean};

const SETTING: &str = "gameplay_console";

pub(super) const SPEC: Spec<Console> = Spec {
    name: SETTING,
    help: "gameplay_console [0|1]: in a loaded map, open the console over the running game without pausing it (saved)",
    args: &[Arg::Values(&["0", "1"])],
    run,
    value: Some(|console| Some(u8::from(console.live_console_enabled()).to_string())),
    setting: None,
};

pub(super) const SHOW: Spec<Console> = Spec {
    name: "show_gameplay_console",
    help: "show_gameplay_console [0|1|2]: over the running game, hide the console, show its log without taking input, or open all of it; gameplay_console does not matter",
    args: &[Arg::Values(&["0", "1", "2"])],
    run: show,
    value: Some(|console| Some(shown(console).to_owned())),
    setting: None,
};

/// The views by their argument.
const VIEWS: [(&str, LiveView); 3] = [
    ("0", LiveView::Hidden),
    ("1", LiveView::Log),
    ("2", LiveView::Open),
];

fn shown(console: &Console) -> &'static str {
    let view = console.live_console_view();
    let known = VIEWS.iter().find(|(_, listed)| *listed == view);
    known.map_or("0", |(value, _)| value)
}

fn show(console: &mut Console, spec: &Spec<Console>, args: &[String]) -> Outcome<Effect> {
    match args {
        [] => console.log(format!("\"{}\" = \"{}\"", spec.name, shown(console))),
        [value] => {
            let view = VIEWS.iter().find(|(listed, _)| listed == value);
            let (_, view) = *view.ok_or_else(|| spec.usage())?;
            if view != LiveView::Hidden {
                if console.has_background_context() {
                    return Err(format!("{} needs a loaded gameplay map", spec.name));
                }
                // Typed in the console over the pause menu, it goes back to the game.
                if console.paused() && console.from_player() {
                    console.set_mode(Mode::Gameplay);
                }
            }
            console.show_live_console(view);
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

/// Applies the saved choice at startup.
pub(super) fn restore(console: &mut Console) {
    let on = console.config.extensions.bool(SETTING).unwrap_or(false);
    console.enable_live_console(on);
}

fn run(console: &mut Console, spec: &Spec<Console>, args: &[String]) -> Outcome<Effect> {
    match args {
        [] => {}
        [value] => {
            let on = boolean(value).ok_or_else(|| spec.usage())?;
            let mut saved = console.config.clone();
            saved.extensions.set_bool(SETTING, on);
            saved
                .save()
                .map_err(|e| format!("{SETTING}: cannot save setting: {e}"))?;
            console.config = saved;
            console
                .options
                .sync_extension(|config| &mut config.extensions, SETTING, on);
            console.enable_live_console(on);
        }
        _ => return Err(spec.usage()),
    }
    let on = u8::from(console.live_console_enabled());
    console.log(format!("{SETTING} {on}"));
    Ok(None)
}

#[cfg(test)]
mod tests {
    use crate::ui_tests::console;

    #[test]
    fn it_is_off_by_default_and_the_saved_choice_comes_back() {
        let mut first = console();
        assert_eq!(first.cvar_value("gameplay_console").as_deref(), Some("0"));
        first.submit("gameplay_console 1");
        assert!(first.live_console_enabled());

        let mut second = console();
        second.config = first.config.clone();
        super::restore(&mut second);
        assert_eq!(second.cvar_value("gameplay_console").as_deref(), Some("1"));

        second.submit("gameplay_console 2");
        second.submit("gameplay_console");
        assert!(second.live_console_enabled(), "neither changes it");
        second.submit("gameplay_console 0");
        super::restore(&mut second);
        assert!(!second.live_console_enabled());
    }

    #[test]
    fn it_is_shown_whole_or_as_its_log_whatever_the_setting() {
        for setting in ["0", "1"] {
            let mut console = console();
            console.submit(&format!("gameplay_console {setting}"));
            for (value, visible, open) in [
                ("1", true, false),
                ("2", true, true),
                ("1", true, false),
                ("0", false, false),
                ("2", true, true),
                ("0", false, false),
            ] {
                console.submit(&format!("show_gameplay_console {value}"));
                assert_eq!(console.live_console_visible(), visible, "{value}");
                assert_eq!(console.live_console_open(), open, "{value}");
                let shown = console.cvar_value("show_gameplay_console");
                assert_eq!(shown.as_deref(), Some(value));
                assert!(!console.paused());
            }
            console.submit("show_gameplay_console 3");
            assert!(!console.live_console_visible());
            let saved = console.cvar_value("gameplay_console");
            assert_eq!(saved.as_deref(), Some(setting), "it changes no setting");
        }
    }

    #[test]
    fn typed_over_the_pause_menu_it_goes_back_to_the_game() {
        use hl2_ui::console::Mode;
        use source_ui::input::{Input, Key};
        for (value, paused) in [("0", true), ("1", false), ("2", false)] {
            let mut console = console();
            console.set_mode(Mode::Pause);
            console.toggle();
            assert!(console.console_open());
            console.input(&Input {
                text: format!("show_gameplay_console {value}"),
                keys: [Key::Enter].into_iter().collect(),
                ..Default::default()
            });
            assert_eq!(console.paused(), paused, "{value}");
            assert_eq!(console.live_console_visible(), !paused, "{value}");
        }
        let mut menu = console();
        menu.level_loaded(true);
        menu.submit("show_gameplay_console 2");
        assert_eq!(
            menu.cvar_value("show_gameplay_console").as_deref(),
            Some("0")
        );
    }

    #[test]
    fn a_bound_chat_command_opens_it_with_the_prefix() {
        let mut console = console();
        console.submit("gameplay_console 1");
        console.execute("chat_mode 2; showconsole");
        assert!(console.live_console_open() && !console.paused());
        assert_eq!(console.input_line(), "say_context ");
        console.submit("gameplay_console 0");
        assert!(!console.console_shown());
    }
}
