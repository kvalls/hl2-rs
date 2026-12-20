//! Typed `say_context` lines, and chat mode, which starts each new console line with `say_context `.
//! What follows it is sent as typed, before command tokenization, and stays out of the saved
//! history; a line with the `say_context ` erased is a command.
use crate::messages;
use hl2_ui::console::Console;
use hl2_ui::extensions::{Extensions, LocalSubmit};

const OWNER: &str = "hl2-debug";
/// Holds the same route while chat mode is on, so the mode needs no state of its own.
const CHAT_OWNER: &str = "hl2-debug chat mode";
const PREFILL: &str = "say_context ";

pub(super) fn install(extensions: &mut Extensions) -> Result<(), String> {
    extensions.set_local_submit(OWNER, Some(route as LocalSubmit))
}

pub(super) fn configure(console: &mut Console, enabled: Option<bool>) -> Result<(), String> {
    let owner = |on: bool| if on { CHAT_OWNER } else { OWNER };
    let on = console.extensions.has_local_submit(CHAT_OWNER);
    if let Some(enabled) = enabled {
        console.extensions.set_local_submit(owner(on), None)?;
        let handler = Some(route as LocalSubmit);
        console
            .extensions
            .set_local_submit(owner(enabled), handler)?;
        let prefill = if enabled { PREFILL } else { "" };
        console.shell.panel.editor.set_prefill(prefill);
    }
    let enabled = u8::from(console.extensions.has_local_submit(CHAT_OWNER));
    console.log(format!("chat_mode = {enabled}"));
    Ok(())
}

fn route(console: &mut Console, line: &str) -> bool {
    let Some(text) = messages::typed(line) else {
        return false;
    };
    let effect = <Console as crate::commands::Host>::effect(
        crate::commands::Request::AgentMessage(text.to_owned()),
    );
    console.defer(effect);
    true
}

#[cfg(test)]
mod tests {
    use crate::commands::Request;
    use crate::ui_tests::console;
    use hl2_ui::console::{Console, Effect};

    fn message(text: &str) -> Effect {
        Effect::Extension(serde_json::to_value(Request::AgentMessage(text.into())).unwrap())
    }

    /// What the host is asked for with the next tick.
    fn sent(console: &mut Console) -> Vec<Effect> {
        let effects = console.tick(0.);
        let ours = |e: &Effect| matches!(e, Effect::Extension(_));
        effects.into_iter().filter(ours).collect()
    }

    #[test]
    fn chat_mode_sends_messages_as_typed_and_runs_the_rest() {
        let mut console = console();
        console.submit_local("chat_mode 1");
        assert_eq!(console.shell.panel.editor.text(), "say_context ");
        console.submit_local(r#"say_context it's 'this'; "here""#);
        assert_eq!(sent(&mut console), [message(r#"it's 'this'; "here""#)]);
        assert!(sent(&mut console).is_empty(), "sent once");
        console.submit_local("say_context");
        assert_eq!(sent(&mut console), [message("")], "marks the spot");
        console.submit_local("sv_cheats 1");
        assert!(console.cheats);
        console.submit_local("chat_mode 0; sv_cheats 0");
        assert!(!console.cheats);
        assert_eq!(console.shell.panel.editor.text(), "");
        // Typed by hand it works the same with the mode off.
        console.submit_local("say_context a; b");
        assert_eq!(sent(&mut console), [message("a; b")]);
    }

    /// `say` is retail's in either mode.
    #[test]
    fn say_is_untouched() {
        for mode in ["chat_mode 0", "chat_mode 1"] {
            let mut console = console();
            console.submit_local(mode);
            console.shell.panel.keep_printed(true);
            console.submit_local("say hello");
            assert!(sent(&mut console).is_empty());
            let printed = console.shell.panel.take_printed();
            assert_eq!(printed.last().unwrap().text, "Player: hello");
        }
    }

    /// A bound key or RCON runs it as an ordinary command.
    #[test]
    fn the_command_sends_a_message() {
        let mut console = console();
        assert_eq!(console.execute("say_context"), [message("")]);
        assert_eq!(
            console.execute("say_context wider door"),
            [message("wider door")]
        );
    }

    /// Typed through the panel: a message goes after the prefill, a command after erasing it.
    #[test]
    fn each_line_starts_with_say_context_and_messages_are_not_saved() {
        use source_ui::input::{Input, Key};
        let mut console = console();
        console.toggle();
        let enter = |console: &mut Console, line: &str| {
            console.input(&Input {
                text: line.into(),
                keys: [Key::Enter].into_iter().collect(),
                ..Default::default()
            });
        };
        enter(&mut console, "chat_mode 1");
        enter(&mut console, "hello there");
        assert_eq!(sent(&mut console), [message("hello there")]);
        assert_eq!(console.shell.panel.editor.text(), "say_context ");
        console.shell.panel.editor.kill_to_start();
        enter(&mut console, "chat_mode 0");
        enter(&mut console, "echo hello");
        assert_eq!(
            console.take_changed_history().unwrap(),
            ["chat_mode 1", "chat_mode 0", "echo hello"],
            "a message is not saved"
        );
    }
}
