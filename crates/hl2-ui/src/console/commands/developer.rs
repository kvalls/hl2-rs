//! The developer console itself: help, output, filters and leaving.

use super::{Outcome, Spec};
use crate::console::{Console, Effect};
use source_ui::console::command::boolean;

/// `help <cvarname>`: the command's description, with the engine's usage and miss lines.
pub(super) fn help(console: &mut Console, _spec: &Spec, args: &[String]) -> Outcome {
    let [name] = args else {
        return Err("Usage:  help <cvarname>".into());
    };
    match console
        .commands()
        .iter()
        .find(|spec| spec.name.eq_ignore_ascii_case(name))
    {
        Some(spec) => console.log(spec.help),
        None => console.log(format!("help:  no cvar or command named {name}")),
    }
    Ok(None)
}

pub(super) fn find(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.len() != 1 {
        return Err(spec.usage());
    }
    list(console, args, |spec, query| {
        spec.help.to_ascii_lowercase().contains(query)
    })
}

/// Prints the help of every command that `matches` the query.
fn list(console: &mut Console, args: &[String], matches: fn(&Spec, &str) -> bool) -> Outcome {
    let query = args.first().map(|s| s.to_ascii_lowercase());
    let found: Vec<_> = console
        .commands()
        .iter()
        .filter(|spec| query.as_ref().is_none_or(|q| matches(spec, q)))
        .map(|spec| spec.help)
        .collect();
    if found.is_empty() {
        console.log("No implemented command matches.");
    }
    for help in found {
        console.log(help);
    }
    Ok(None)
}

pub(super) fn clear(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    console.shell.panel.clear_output();
    Ok(None)
}

pub(super) fn echo(console: &mut Console, _spec: &Spec, args: &[String]) -> Outcome {
    console.log(args.join(" "));
    Ok(None)
}

pub(super) fn toggleconsole(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    console.toggle();
    Ok(None)
}

/// `showconsole`: opens the console when it is closed (as `toggleconsole` would).
pub(super) fn showconsole(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    set_console_open(console, spec, args, true)
}

/// `hideconsole`: closes the console when it is open.
pub(super) fn hideconsole(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    set_console_open(console, spec, args, false)
}

fn set_console_open(console: &mut Console, spec: &Spec, args: &[String], open: bool) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    if console.console_open() != open {
        console.toggle_console_window();
    }
    Ok(None)
}

pub(super) fn quit(_console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    Ok(Some(Effect::Quit))
}

/// A console cvar: prints its value without an argument, or `set`s it and scrolls the output to
/// the bottom (the filter changes what is shown).
fn console_cvar(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
    set: impl FnOnce(&mut Console, &String) -> Result<(), String>,
) -> Outcome {
    match args {
        [] => {
            let value = console.cvar_value(spec.name).unwrap_or_default();
            console.log(format!("\"{}\" = \"{value}\"", spec.name));
        }
        [value] => {
            set(console, value)?;
            console.shell.panel.scroll = 0;
        }
        _ => return Err(spec.usage()),
    }
    Ok(None)
}

pub(super) fn con_filter_enable(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    console_cvar(console, spec, args, |console, value| {
        console.shell.panel.con_filter = value
            .parse::<u8>()
            .ok()
            .filter(|v| *v <= 2)
            .ok_or_else(|| spec.usage())?;
        Ok(())
    })
}

pub(super) fn con_filter_enable_value(console: &Console) -> Option<String> {
    Some(console.shell.panel.con_filter.to_string())
}

pub(super) fn con_filter_text(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    console_cvar(console, spec, args, |console, value| {
        console.shell.panel.con_filter_text = value.clone();
        Ok(())
    })
}

pub(super) fn con_filter_text_value(console: &Console) -> Option<String> {
    Some(console.shell.panel.con_filter_text.clone())
}

pub(super) fn con_timestamp(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    console_cvar(console, spec, args, |console, value| {
        console.shell.panel.con_timestamp = boolean(value).ok_or_else(|| spec.usage())?;
        Ok(())
    })
}

pub(super) fn con_timestamp_value(console: &Console) -> Option<String> {
    Some(u8::from(console.shell.panel.con_timestamp).to_string())
}

/// `cvarlist [prefix]`: lists implemented commands and cvars, optionally filtered by prefix.
pub(super) fn cvarlist(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if args.len() > 1 {
        return Err(spec.usage());
    }
    let prefix = args.first().map(|s| s.to_ascii_lowercase());
    let mut matching: Vec<_> = console
        .commands()
        .iter()
        .filter(|s| {
            prefix
                .as_ref()
                .is_none_or(|p| s.name.to_ascii_lowercase().starts_with(p))
        })
        .collect();
    matching.sort_by_key(|s| s.name);
    let lines: Vec<String> = matching
        .iter()
        .map(|s| {
            let value = console
                .cvar_value(s.name)
                .unwrap_or_else(|| "cmd".to_owned());
            let desc = s.help.split_once(": ").map_or(s.help, |(_, d)| d);
            format!("{:<28} : {:<10} : {desc}", s.name, value)
        })
        .collect();
    let count = lines.len();
    for line in lines {
        console.log(line);
    }
    console.log(format!("{count} total convars/concommands"));
    Ok(None)
}

/// `incrementvar <cvar> <min> <max> <delta>`: adds `delta` to numeric `cvar` and wraps within `[min, max]`.
pub(super) fn incrementvar(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let [name, min_s, max_s, delta_s] = args else {
        return Err(spec.usage());
    };
    let (Ok(min), Ok(max), Ok(delta)) = (
        min_s.parse::<f32>(),
        max_s.parse::<f32>(),
        delta_s.parse::<f32>(),
    ) else {
        return Err(spec.usage());
    };
    if !min.is_finite() || !max.is_finite() || !delta.is_finite() || min > max {
        return Err(spec.usage());
    }
    let Some(cur) = console
        .cvar_value(name)
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
    else {
        console.log(format!(
            "incrementvar: cvar {name} not found or not numeric"
        ));
        return Ok(None);
    };
    let mut next = cur + delta;
    if next > max {
        next = min;
    } else if next < min {
        next = max;
    }
    let formatted = if (next - next.round()).abs() < 1e-5 {
        format!("{}", next.round() as i64)
    } else {
        format!("{next}")
    };
    let effects = console.submit(&format!("{name} {formatted}"));
    console.deferred.extend(effects);
    Ok(None)
}

/// `toggle <cvar> [values...]`: cycle a cvar through its values (the engine command;
/// without values it flips between 0 and 1).
pub(super) fn toggle(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    let [name, rest @ ..] = args else {
        return Err(spec.usage());
    };
    let Some(current) = console.cvar_value(name) else {
        console.log(format!("toggle: cvar {name} not found"));
        return Ok(None);
    };
    let values: Vec<String> = if rest.is_empty() {
        vec!["0".to_string(), "1".to_string()]
    } else {
        rest.to_vec()
    };
    let next = match values.iter().position(|v| v == &current) {
        Some(index) => &values[(index + 1) % values.len()],
        None => &values[0],
    };
    let effects = console.submit(&format!("{name} {next}"));
    console.deferred.extend(effects);
    Ok(None)
}

/// `pause`: toggles pause between gameplay and the pause menu.
pub(super) fn pause(console: &mut Console, spec: &Spec, args: &[String]) -> Outcome {
    if !args.is_empty() {
        return Err(spec.usage());
    }
    if !console.background_level() && !console.is_loading() {
        use crate::console::Mode;
        match console.mode() {
            Mode::Gameplay => console.set_mode(Mode::Pause),
            Mode::Pause => console.set_mode(Mode::Gameplay),
            _ => {}
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cvarlist_filters_by_prefix_and_incrementvar_wraps() {
        let mut console = Console::default();
        console.submit("cvarlist sv_");
        let tail = console.shell.panel.output.back().unwrap().text.clone();
        assert!(tail.ends_with("total convars/concommands"));
        assert!(console
            .shell
            .panel
            .output
            .iter()
            .any(|l| l.text.contains("sv_cheats")));

        assert_eq!(console.cvar_value("sv_cheats").as_deref(), Some("0"));
        console.submit("incrementvar sv_cheats 0 1 1");
        assert_eq!(console.cvar_value("sv_cheats").as_deref(), Some("1"));
        console.submit("incrementvar sv_cheats 0 1 1");
        assert_eq!(console.cvar_value("sv_cheats").as_deref(), Some("0"));
    }

    #[test]
    fn toggle_cycles_values_and_defaults_to_zero_one() {
        let mut console = Console::default();
        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("0"));
        console.submit("toggle closecaption");
        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("1"));
        console.submit("toggle closecaption");
        assert_eq!(console.cvar_value("closecaption").as_deref(), Some("0"));

        console.submit("sensitivity 1");
        console.submit("toggle sensitivity 1.00 2.00 3.00");
        assert_eq!(console.cvar_value("sensitivity").as_deref(), Some("2.00"));
        console.submit("toggle sensitivity 1.00 2.00 3.00");
        assert_eq!(console.cvar_value("sensitivity").as_deref(), Some("3.00"));
        console.submit("toggle sensitivity 1.00 2.00 3.00");
        assert_eq!(console.cvar_value("sensitivity").as_deref(), Some("1.00"));
        // A current value outside the list starts from the first value.
        console.submit("toggle sensitivity 2.00 3.00");
        assert_eq!(console.cvar_value("sensitivity").as_deref(), Some("2.00"));

        console.submit("toggle nosuchcvar");
        assert!(console
            .shell
            .panel
            .output
            .iter()
            .any(|l| l.text.contains("toggle: cvar nosuchcvar not found")));
    }
}
