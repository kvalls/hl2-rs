//! Key binding console commands: `bind`, `unbind`, and `unbindall`.

use super::{Outcome, Spec};
use crate::console::{Console, Effect};
use source_ui::keys::{binding_from_source, display_name};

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
            let binding = binding_from_source(key);
            clear_key_binding(console, &binding);
            console.config.keys.insert(cmd.to_owned(), binding);
            save_and_apply(console)
        }
        _ => Err(spec.usage()),
    }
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
}
