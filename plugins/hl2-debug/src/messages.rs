//! `say_context <text>`: a message to the debugging agent with a snapshot of the moment it was
//! sent, so that the agent looks at what the player meant and not at where the player is by the
//! time it reads. Each message has a number and a folder (`store`); `snapshot` is what goes into
//! it. The Bevy adapter copies the state on the frame and writes the files on a thread.
use crate::commands::{Host, Request};
use source_ui::console::command::{Arg, Outcome, Spec};
use std::path::Path;

pub mod snapshot;
pub mod store;

pub const COMMAND: &str = "say_context";
/// How a message's line starts; the session watcher knows it.
const LINE_START: &str = "Player to agent";
/// What a message without text says.
const SPOT: &str = "(spot marked)";

pub const fn spec<C: Host>() -> Spec<C> {
    Spec {
        name: COMMAND,
        help: "say_context [text]: send the debugging agent a message with a snapshot of what you see now; without text, mark the spot",
        args: &[Arg::Free],
        run: run::<C>,
        value: None,
        setting: None,
    }
}

fn run<C: Host>(_console: &mut C, _spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    Ok(Some(C::effect(Request::AgentMessage(args.join(" ")))))
}

/// The text of a typed `say_context` line as it was typed, quotes and semicolons too; `None` for
/// any other line.
pub fn typed(line: &str) -> Option<&str> {
    let line = line.trim();
    let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    first.eq_ignore_ascii_case(COMMAND).then(|| rest.trim())
}

/// The line the console shows and logs once the files are there:
/// `Player to agent #4: make this door wider [d1_trainstation_02, func_door 212] -> <folder>`.
pub fn line(text: &str, map: &str, aim: Option<&str>, saved: Result<(u32, &Path), &str>) -> String {
    let text = one_line(text);
    let text = if text.is_empty() { SPOT } else { &text };
    let place = [Some(map), aim].into_iter().flatten();
    let place = place.collect::<Vec<_>>().join(", ");
    match saved {
        Ok((number, folder)) => {
            format!(
                "{LINE_START} #{number}: {text} [{place}] -> {}",
                folder.display()
            )
        }
        Err(error) => format!(
            "{LINE_START}: {text} [{place}] (no snapshot: {})",
            one_line(error)
        ),
    }
}

/// One console line is one message.
fn one_line(text: &str) -> String {
    text.trim().replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_message_keeps_its_characters() {
        assert_eq!(
            typed(r#" SAY_CONTEXT  it's "this"; here "#),
            Some(r#"it's "this"; here"#)
        );
        assert_eq!(typed("say_context"), Some(""));
        assert_eq!(typed("say_contexts hi"), None);
        assert_eq!(typed("say hi"), None);
    }

    #[test]
    fn the_line_names_the_number_the_place_and_the_folder() {
        let folder = Path::new("/tmp/messages/0004");
        assert_eq!(
            line(
                "make this door wider",
                "d1_trainstation_02",
                Some("func_door 212"),
                Ok((4, folder))
            ),
            format!(
                "Player to agent #4: make this door wider [d1_trainstation_02, func_door 212] -> {}",
                folder.display()
            )
        );
        assert_eq!(
            line("", "d1_canals_06", None, Ok((5, folder))),
            format!(
                "Player to agent #5: (spot marked) [d1_canals_06] -> {}",
                folder.display()
            )
        );
        assert_eq!(
            line("two\nlines", "m", None, Err("disk\nfull")),
            "Player to agent: two lines [m] (no snapshot: disk full)"
        );
    }
}
