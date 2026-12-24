//! `gameplay_console`: the console opens over the running game, below the F1 header, instead of
//! over the pause menu, so commands act on live play. The choice is saved.
use hl2_ui::console::{Console, Effect};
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
