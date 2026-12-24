//! `prompt <text>`: an installed command line agent carries out one request with console
//! commands. This is the portable part: the commands, who may start one, what the agent may not
//! run, how each agent is started ([`launch`]) and the protocol its tools speak ([`mcp`]).
//! `crate::bevy::prompt` runs it in the game.
use crate::commands::{Host, Request};
use hl2_ui::console::commands::{Spec, command};
use hl2_ui::console::{Console, Effect};
use source_ui::console::command::Arg;

pub mod launch;
pub mod mcp;

pub const COMMAND: &str = "prompt";
const AGENT_SETTING: &str = "prompt_agent";
const TIME_SETTING: &str = "prompt_time_limit";
const COUNT_SETTING: &str = "prompt_max_commands";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Agent {
    #[default]
    None,
    Claude,
    Opencode,
}

impl Agent {
    const ALL: [Self; 3] = [Self::None, Self::Claude, Self::Opencode];

    /// What `prompt_agent` takes, the program's name and the speaker of its answers.
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Claude => "claude",
            Self::Opencode => "opencode",
        }
    }

    pub const fn speaker(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Claude => "Claude",
            Self::Opencode => "OpenCode",
        }
    }
}

/// How long one request may take and how many commands it may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub seconds: u64,
    pub commands: u32,
}

pub fn agent(console: &Console) -> Agent {
    let stored = console.config.extensions.f32(AGENT_SETTING).unwrap_or(0.);
    let found = Agent::ALL.get(stored as usize);
    found.copied().unwrap_or_default()
}

pub fn limits(console: &Console) -> Limits {
    let stored = |key, default: f32| console.config.extensions.f32(key).unwrap_or(default);
    Limits {
        seconds: stored(TIME_SETTING, 600.).max(1.) as u64,
        commands: stored(COUNT_SETTING, 200.).max(0.) as u32,
    }
}

/// Commands the agent may not run: they end the game, outlast the request, get around this
/// list or write files. `prompt*` and `sv_rcon_*` go by their prefix.
const DENIED: [&str; 24] = [
    "quit",
    "exit",
    "debug_quit",
    "disconnect",
    "gamemenucommand",
    "exec",
    "alias",
    "bind",
    "bindtoggle",
    "unbind",
    "unbindall",
    "wait",
    "on_map_loaded",
    "objectives",
    "agent_rcon",
    "rcon_password",
    "hostport",
    "ip",
    "con_logfile",
    "chat_mode",
    "say_context",
    "map_background",
    "startupmenu",
    "playvideo_exitcommand",
];

fn denied_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    DENIED.contains(&name.as_str()) || name.starts_with("prompt") || name.starts_with("sv_rcon_")
}

/// Why the agent may not run this command (its name, then its arguments), if it may not.
/// `alias` says whether the player defined an alias of a name.
pub fn refusal(tokens: &[String], alias: impl Fn(&str) -> bool) -> Option<String> {
    let name = tokens.first()?;
    let argument = |i: usize| tokens.get(i).map(String::as_str).unwrap_or_default();
    let through = |i: usize| denied_name(argument(i));
    let blocked = denied_name(name)
        || alias(name)
        // They set a cvar by name.
        || (["toggle", "incrementvar"].iter().any(|v| name.eq_ignore_ascii_case(v)) && through(1))
        // `point_clientcommand` would run its parameter as a console line.
        || (name.eq_ignore_ascii_case("ent_fire") && argument(2).eq_ignore_ascii_case("command"));
    blocked.then(|| format!("Refused: `{name}` is not allowed from a prompt."))
}

/// The commands of a line from the agent, if it may run all of them and has `left` to spend.
pub fn admit(
    line: &str,
    left: u32,
    alias: impl Fn(&str) -> bool,
) -> Result<Vec<Vec<String>>, String> {
    let commands = source_ui::console::command::tokenize(line)?;
    if let Some(error) = commands.iter().find_map(|tokens| refusal(tokens, &alias)) {
        return Err(error);
    }
    if commands.len() > left as usize {
        return Err("The limit on commands is reached: answer the player now.".into());
    }
    Ok(commands)
}

/// The text of a typed `prompt` line as it was typed, quotes and semicolons too.
pub fn typed(line: &str) -> Option<&str> {
    let line = line.trim();
    let (first, rest) = line.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    (first.eq_ignore_ascii_case(COMMAND) && !rest.is_empty()).then_some(rest)
}

/// Asks the host to carry `text` out, or says why not.
pub(crate) fn start(console: &mut Console, text: &str) -> Option<Effect> {
    let player = console.from_player();
    if player {
        // Shown as chat is; the console keeps the line for this run only.
        console.say_local(text);
    }
    let token = if !player {
        "#HL2RS_Prompt_Local"
    } else if agent(console) == Agent::None {
        "#HL2RS_Prompt_Setup"
    } else {
        return Some(<Console as Host>::effect(Request::Prompt(text.to_owned())));
    };
    let line = console.resources().localization.text(token);
    console.log(line);
    None
}

pub const SPECS: [Spec; 5] = [
    command(
        COMMAND,
        "prompt <text>: the agent of prompt_agent does this with console commands; the text and a picture of the view go to its provider",
        &[Arg::Free],
        |console, spec, args| {
            if args.is_empty() {
                return Err(spec.usage());
            }
            Ok(start(console, &args.join(" ")))
        },
    ),
    command(
        "prompt_cancel",
        "prompt_cancel: stop the running prompt",
        &[],
        |_, _, _| Ok(Some(<Console as Host>::effect(Request::PromptCancel))),
    ),
    command(
        AGENT_SETTING,
        "prompt_agent <none|claude|opencode>: the installed program that carries out prompt",
        &[Arg::Values(&["none", "claude", "opencode"])],
        |console, spec, args| {
            if let Some(value) = args.first() {
                let chosen = Agent::ALL
                    .iter()
                    .position(|a| a.name().eq_ignore_ascii_case(value))
                    .ok_or_else(|| spec.usage())?;
                store(console, AGENT_SETTING, chosen as f32)?;
            }
            console.log(format!("{AGENT_SETTING} = {}", agent(console).name()));
            Ok(None)
        },
    ),
    command(
        TIME_SETTING,
        "prompt_time_limit <seconds>: how long a prompt may take",
        &[Arg::Free],
        |console, spec, args| {
            number(console, spec, args, TIME_SETTING)?;
            console.log(format!("{TIME_SETTING} = {}", limits(console).seconds));
            Ok(None)
        },
    ),
    command(
        COUNT_SETTING,
        "prompt_max_commands <count>: how many commands a prompt may run",
        &[Arg::Free],
        |console, spec, args| {
            number(console, spec, args, COUNT_SETTING)?;
            console.log(format!("{COUNT_SETTING} = {}", limits(console).commands));
            Ok(None)
        },
    ),
];

fn number(
    console: &mut Console,
    spec: &Spec,
    args: &[String],
    key: &'static str,
) -> Result<(), String> {
    let Some(value) = args.first() else {
        return Ok(());
    };
    let value = value.parse::<u32>().map_err(|_| spec.usage())?;
    store(console, key, value as f32)
}

/// Settings of the player, not of the agent: only they may change them.
fn store(console: &mut Console, key: &'static str, value: f32) -> Result<(), String> {
    console.config.extensions.set_f32(key, value);
    console
        .options
        .sync_extension_number(|config| &mut config.extensions, key, value);
    let _ = console.config.save();
    Ok(())
}

#[cfg(test)]
mod tests;
