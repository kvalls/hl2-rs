//! Console prefixes for plain chat and snapshots.
//! What follows it is sent as typed, before command tokenization, and stays out of the saved
//! history; a line with the `say_context ` erased is a command.
use crate::{messages, prompt};
use hl2_ui::console::Console;
use hl2_ui::extensions::{Extensions, LocalSubmit};

const OWNER: &str = "hl2-debug";
const MODES: [(&str, &str); 4] = [
    (OWNER, ""),
    ("hl2-debug plain chat", "say "),
    ("hl2-debug snapshot chat", "say_context "),
    ("hl2-debug prompt", "prompt "),
];

pub(super) fn install(extensions: &mut Extensions) -> Result<(), String> {
    extensions.set_local_submit(OWNER, Some(route as LocalSubmit))
}

pub(super) fn current(console: &Console) -> Option<usize> {
    MODES
        .iter()
        .position(|(owner, _)| console.extensions.has_local_submit(owner))
}

pub(super) fn configure(console: &mut Console, mode: Option<usize>) -> Result<(), String> {
    let current = current(console).ok_or("missing local chat handler")?;
    let selected = mode.unwrap_or(current);
    if mode.is_some() {
        let &(owner, prefix) = MODES.get(selected).ok_or("invalid chat mode")?;
        console
            .extensions
            .set_local_submit(MODES[current].0, None)?;
        console.extensions.set_local_submit(owner, Some(route))?;
        console.shell.panel.editor.set_prefill(prefix);
    }
    console.log(format!("chat_mode = {selected}"));
    Ok(())
}

fn route(console: &mut Console, line: &str) -> bool {
    // A typed `prompt` goes as written too.
    if let Some(text) = prompt::typed(line) {
        if let Some(effect) = prompt::start(console, text) {
            console.defer(effect);
        }
        return true;
    }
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
        console.submit_local("chat_mode 2");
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
        console.submit_local("chat_mode 3");
        assert_eq!(console.shell.panel.editor.text(), "prompt ");
        console.submit_local("chat_mode 0");
        // Typed by hand it works the same with the mode off.
        console.submit_local("say_context a; b");
        assert_eq!(sent(&mut console), [message("a; b")]);
    }

    /// `say` is retail's in either mode.
    #[test]
    fn say_is_untouched() {
        for mode in ["chat_mode 0", "chat_mode 1", "chat_mode 2"] {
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

    #[test]
    fn switching_prefix_preserves_a_draft_and_rejects_invalid_modes() {
        let mut console = console();
        console.submit("chat_mode 1");
        assert_eq!(console.shell.panel.editor.text(), "say ");
        console.shell.panel.editor.insert("draft");
        console.submit("chat_mode 2");
        assert_eq!(console.shell.panel.editor.text(), "say draft");
        console.submit("chat_mode 4");
        console.submit("chat_mode");
        assert_eq!(
            console.shell.panel.output.back().unwrap().text,
            "chat_mode = 2"
        );
    }

    #[test]
    fn bound_commands_open_with_an_unsent_prefix() {
        let mut console = console();
        for (mode, prefix) in [(1, "say "), (2, "say_context ")] {
            let command = format!("chat_mode {mode}; showconsole");
            console.submit(&format!(r#"bind F7 "{command}""#));
            assert_eq!(console.config.keys[&command], "F7");
            console.execute(&command);
            assert!(console.console_open());
            assert_eq!(console.shell.panel.editor.text(), prefix);
            assert!(sent(&mut console).is_empty());
            console.submit("hideconsole");
        }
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
        enter(&mut console, "chat_mode 2");
        enter(&mut console, "hello there");
        assert_eq!(sent(&mut console), [message("hello there")]);
        assert_eq!(console.shell.panel.editor.text(), "say_context ");
        console.shell.panel.editor.kill_to_start();
        enter(&mut console, "chat_mode 0");
        enter(&mut console, "echo hello");
        assert_eq!(
            console.take_changed_history().unwrap(),
            ["chat_mode 2", "chat_mode 0", "echo hello"],
            "a message is not saved"
        );
    }
}
