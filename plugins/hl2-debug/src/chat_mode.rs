//! Chat mode: each new console line starts with `say `. What follows it is sent as typed, before
//! command tokenization; a line with the `say ` erased is a command.
use hl2_ui::console::Console;
use hl2_ui::console::remote::PLAYER_SPEAKER;
use hl2_ui::extensions::LocalSubmit;
use source_ui::console::panel::Level;

const OWNER: &str = "hl2-debug";
const PREFILL: &str = "say ";

pub(super) fn configure(console: &mut Console, enabled: Option<bool>) -> Result<(), String> {
    if let Some(enabled) = enabled {
        let handler = enabled.then_some(route as LocalSubmit);
        console.extensions.set_local_submit(OWNER, handler)?;
        let prefill = if enabled { PREFILL } else { "" };
        console.shell.panel.editor.set_prefill(prefill);
    }
    let enabled = u8::from(console.extensions.has_local_submit(OWNER));
    console.log(format!("chat_mode = {enabled}"));
    Ok(())
}

fn route(console: &mut Console, line: &str) -> bool {
    let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    if !first.eq_ignore_ascii_case(PREFILL.trim_end()) {
        return false;
    }
    let line = rest.trim();
    if line.is_empty() {
        return true;
    }
    console.shell.panel.print_with_log_text(
        &console.canvas,
        Level::ChatLocal,
        format!("{PLAYER_SPEAKER}: {line}"),
        || format!("{PLAYER_SPEAKER} (chat mode): {line}"),
    );
    true
}

#[cfg(test)]
mod tests {
    use crate::ui_tests::console;

    #[test]
    fn chat_mode_sends_say_lines_as_typed_and_runs_the_rest() {
        let mut console = console();
        let last = |console: &hl2_ui::console::Console| {
            console.shell.panel.output.back().unwrap().text.clone()
        };
        console.submit_local("chat_mode 1");
        assert_eq!(console.shell.panel.editor.text(), "say ");
        console.shell.panel.keep_printed(true);
        console.submit_local(r#"say it's 'hello'; "world"#);
        assert_eq!(last(&console), r#"Player: it's 'hello'; "world"#);
        assert_eq!(
            console.shell.panel.take_printed()[0].text,
            r#"Player (chat mode): it's 'hello'; "world"#
        );
        // Nothing to say is not sent.
        console.submit_local("say");
        assert!(console.shell.panel.take_printed().is_empty());
        console.submit_local("sv_cheats 1");
        assert!(console.cheats);
        console.submit_local("chat_mode 0; sv_cheats 0");
        assert!(!console.cheats);
        assert_eq!(console.shell.panel.editor.text(), "");
        console.shell.panel.take_printed();
        console.submit_local("say hello");
        assert_eq!(console.shell.panel.take_printed()[0].text, "Player: hello");
    }

    /// Typed through the panel: a message goes after the `say `, a command after erasing it.
    #[test]
    fn each_line_starts_with_say_and_messages_are_not_saved() {
        use source_ui::input::{Input, Key};
        let mut console = console();
        console.toggle();
        let enter = |console: &mut hl2_ui::console::Console, line: &str| {
            console.input(&Input {
                text: line.into(),
                keys: [Key::Enter].into_iter().collect(),
                ..Default::default()
            });
        };
        enter(&mut console, "chat_mode 1");
        enter(&mut console, "hello there");
        assert_eq!(
            console.shell.panel.output.back().unwrap().text,
            "Player: hello there"
        );
        assert_eq!(console.shell.panel.editor.text(), "say ");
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
