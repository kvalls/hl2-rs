//! `objectives`: loads, steers and inspects a session from the local console, `+` startup
//! commands and the remote console, which share one command table.
use crate::commands::{Host, Request};
use source_ui::console::command::{Arg, Outcome, Spec};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "value", rename_all = "snake_case")]
pub enum Command {
    /// Read a plan file (off the frame thread) and arm it.
    Load(String),
    /// A plan as inline JSON; the console tokenizer strips `"`, so it is written with `'`.
    Push(String),
    Start,
    Pause,
    Resume,
    /// Every active task, or one task or group by id.
    Skip(Option<String>),
    Previous,
    Stop,
    Clear,
    Status,
}

/// The operations, with what each does (the console's completion shows it).
const OPS: &[(&str, &str)] = &[
    ("load", "load <path>: read a plan file and arm it"),
    (
        "push",
        "push <json>: arm an inline plan, written with ' for \"",
    ),
    (
        "start",
        "start an armed plan on the next gameplay frame, or restart a finished one",
    ),
    ("pause", "pause the objective clock and the deadlines"),
    ("resume", "resume a paused plan"),
    (
        "skip",
        "skip [id]: close every active task, or one task or group, as skipped",
    ),
    (
        "previous",
        "reopen the preceding step of the active sequence",
    ),
    ("stop", "finish the plan now"),
    ("clear", "drop the plan and its card"),
    ("status", "print every step, group and task with its state"),
];

pub const fn spec<C: Host>() -> Spec<C> {
    Spec {
        name: "objectives",
        help: "objectives <load|push|start|pause|resume|skip|previous|stop|clear|status> [path|json|id]: run a timed objectives plan",
        args: &[Arg::Choices(OPS), Arg::Free],
        run,
        value: None,
        setting: None,
    }
}

fn run<C: Host>(_console: &mut C, spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    let command = parse(args).ok_or_else(|| spec.usage())?;
    Ok(Some(C::effect(Request::Objectives(command))))
}

pub fn parse(args: &[String]) -> Option<Command> {
    let (op, rest) = args.split_first()?;
    Some(match (op.to_ascii_lowercase().as_str(), rest) {
        ("load", [path]) => Command::Load(path.clone()),
        ("push", words) if !words.is_empty() => Command::Push(words.join(" ").replace('\'', "\"")),
        ("start", []) => Command::Start,
        ("pause", []) => Command::Pause,
        ("resume", []) => Command::Resume,
        ("previous", []) => Command::Previous,
        ("skip", []) => Command::Skip(None),
        ("skip", [id]) => Command::Skip(Some(id.clone())),
        ("stop", []) => Command::Stop,
        ("clear", []) => Command::Clear,
        ("status", []) => Command::Status,
        _ => return None,
    })
}
