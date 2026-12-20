//! Key binding console commands: `bind`, `bindtoggle`, `unbind`, and `unbindall`.

use super::{Outcome, Spec};
use crate::console::{Console, Effect};
use source_ui::keys::{binding_from_source, display_name};

const BINDTOGGLE_SYNTAX_ERROR: &str = "BindToggle <key> <cvar>: invalid syntax specified";

fn clear_key_binding(console: &mut Console, binding: &str) {
    for value in console.config.keys.values_mut() {
        if *value == binding {
            value.clear();
        }
    }
}

fn save_and_apply(console: &Console) -> Outcome {
    let _ = console.config.save();
    Ok(Some(Effect::ApplyConfig(Box::new(console.config.clone()))))
}

fn bind_command(console: &mut Console, key: &str, cmd: &str) -> Outcome {
    let binding = binding_from_source(key);
    clear_key_binding(console, &binding);
    console.config.keys.insert(cmd.to_owned(), binding);
    save_and_apply(console)
}

/// `bind <key> [command]`: queries what `key` runs or binds it to `command`.
pub(super) fn bind(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    match args {
        [key] => {
            let binding = binding_from_source(key);
            let label = display_name(&binding);
            let found = console
                .config
                .keys
                .iter()
                .find(|(_, v)| *v == &binding && !v.is_empty())
                .map(|(cmd, _)| cmd.as_str());
            match found {
                Some(cmd) => console.log(format!("\"{label}\" = \"{cmd}\"")),
                None => console.log(format!("\"{label}\" is not bound")),
            }
            Ok(None)
        }
        [key, command] => {
            let cmd = command.trim();
            if cmd.is_empty() {
                return Err(spec.usage());
            }
            bind_command(console, key, cmd)
        }
        _ => Err(spec.usage()),
    }
}

/// `bindtoggle <key> <cvar>`: binds `key` to `incrementvar <cvar> 0 1 1`.
pub(super) fn bindtoggle(console: &mut Console, _spec: &Spec, args: &[String]) -> Outcome {
    let [key, cvar] = args else {
        return Err(BINDTOGGLE_SYNTAX_ERROR.into());
    };
    let (key, cvar) = (key.trim(), cvar.trim());
    if key.is_empty()
        || cvar.is_empty()
        || cvar
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | ';'))
    {
        return Err(BINDTOGGLE_SYNTAX_ERROR.into());
    }
    bind_command(console, key, &format!("incrementvar {cvar} 0 1 1"))
}

/// `unbind <key>`: removes any action bound to `key`.
pub(super) fn unbind(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let [key] = args else {
        return Err(spec.usage());
    };
    let binding = binding_from_source(key);
    clear_key_binding(console, &binding);
    save_and_apply(console)
}

/// `unbindall`: clears all key bindings.
pub(super) fn unbindall(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    for value in console.config.keys.values_mut() {
        value.clear();
    }
    save_and_apply(console)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_settings_env() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("hl2rs_binds_test_{}.json", std::process::id()))
    }

    #[test]
    fn bind_queries_rebinds_unbinds_and_unbinds_all() {
        let _path = temp_settings_env();
        let mut console = Console::default();
        assert_eq!(console.submit("bind z"), vec![]);
        assert_eq!(
            console.shell.panel.output.back().map(|l| l.text.as_str()),
            Some("\"Z\" = \"+zoom\"")
        );

        let effects = console.submit("bind f \"+use\"");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert_eq!(
            console.config.keys.get("+use").map(String::as_str),
            Some("KeyF")
        );
        assert_eq!(
            console.config.keys.get("impulse 100").map(String::as_str),
            Some(""),
            "previous KeyF binding cleared so migrate will not restore it over KeyF"
        );

        let effects = console.submit("bind g \"phys_swap\"");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert_eq!(
            console.config.keys.get("phys_swap").map(String::as_str),
            Some("KeyG")
        );

        let effects = console.submit("unbind g");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        console.submit("bind g");
        assert_eq!(
            console.shell.panel.output.back().map(|l| l.text.as_str()),
            Some("\"G\" is not bound")
        );

        let effects = console.submit("unbindall");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert!(console.config.keys.values().all(|v| v.is_empty()));
    }

    #[test]
    fn bindtoggle_binds_incrementvar_and_checks_syntax() {
        let _path = temp_settings_env();
        let mut console = Console::default();
        let effects = console.submit("BindToggle f closecaption");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert_eq!(
            console
                .config
                .keys
                .get("incrementvar closecaption 0 1 1")
                .map(String::as_str),
            Some("KeyF")
        );
        assert_eq!(
            console.config.keys.get("impulse 100").map(String::as_str),
            Some("")
        );

        console.submit("bind f");
        assert_eq!(
            console.shell.panel.output.back().map(|l| l.text.as_str()),
            Some("\"F\" = \"incrementvar closecaption 0 1 1\"")
        );

        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("0"));
        console.submit("incrementvar closecaption 0 1 1");
        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("1"));
        console.submit("incrementvar closecaption 0 1 1");
        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("0"));

        let effects = console.submit("BindToggle \";\" sv_cheats");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert_eq!(
            console
                .config
                .keys
                .get("incrementvar sv_cheats 0 1 1")
                .map(String::as_str),
            Some(";")
        );
        let effects = console.submit("BindToggle SEMICOLON sv_cheats");
        assert!(matches!(effects.as_slice(), [Effect::ApplyConfig(_)]));
        assert_eq!(
            console
                .config
                .keys
                .get("incrementvar sv_cheats 0 1 1")
                .map(String::as_str),
            Some("Semicolon")
        );

        let before = console.config.keys.clone();
        for bad in [
            "bindtoggle",
            "BindToggle f",
            "bindtoggle f closecaption extra",
            "bindtoggle \"\" closecaption",
            "bindtoggle f \"\"",
            "bindtoggle f \"closecaption; quit\"",
        ] {
            let effects = console.submit(bad);
            assert!(effects.is_empty(), "{bad}");
            assert_eq!(
                console.shell.panel.output.back().map(|l| l.text.as_str()),
                Some(BINDTOGGLE_SYNTAX_ERROR),
                "{bad}"
            );
            assert_eq!(console.config.keys, before, "{bad}");
        }

        let help = crate::console::complete::arg_help("bindtoggle f ").unwrap();
        assert_eq!(help.args, ["<key>", "<cvar>"]);
        assert_eq!(help.current, Some(1));
        let completion =
            crate::console::complete::candidates("bindtoggle f closecap", &Default::default());
        assert_eq!(
            completion.items.first().map(|item| item.text.as_str()),
            Some("closecaption")
        );
    }
}
