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
