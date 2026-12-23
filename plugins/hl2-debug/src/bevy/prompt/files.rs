//! What the agent is told: the fixed instruction, this game's commands, the player's words
//! with the snapshot's files, and what the console printed.
use crate::messages::store;
use crate::prompt;
use hl2_bevy::ui_host::Console;
use std::path::Path;

const INSTRUCTION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/prompt/instruction.md"
));
const COMMANDS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/prompt/commands.md"
));
/// Lines kept to find where new output starts.
const MARK: usize = 3;
/// The console as it was when the request was sent, in the snapshot's folder.
pub(super) const CONSOLE_LOG: &str = "console.log";
const LOG_LINES: usize = 200;
const LOG_LINE_BYTES: usize = 400;
/// What follows one of these on a line is taken for a secret.
const SECRET: [&str; 8] = [
    "password",
    "passwd",
    "token",
    "secret",
    "apikey",
    "api_key",
    "authorization",
    "bearer",
];

pub(super) fn instruction(console: &hl2_ui::console::Console) -> String {
    let mut text = format!("{INSTRUCTION}\n{COMMANDS}\n## Every command of this game\n\n");
    for spec in console.extensions.commands.iter() {
        if prompt::refusal(&[spec.name.to_owned()], |_| false).is_none() {
            text.push_str(spec.help);
            text.push('\n');
        }
    }
    text
}

pub(super) fn message(request: &str, folder: &Path) -> String {
    let mut text = format!("The player's request:\n{request}\n\nSnapshot taken as they sent it:\n");
    for (name, limit) in [
        // Together with the request they stay well inside one argument on every platform.
        (store::SUMMARY, 6 * 1024),
        (store::GEOMETRY, 8 * 1024),
        (store::ENTITIES, 4 * 1024),
        (store::NPCS, 2 * 1024),
    ] {
        if let Ok(file) = std::fs::read_to_string(folder.join(name)) {
            text.push_str(&format!("\n## {name}\n{}\n", shortened(file, limit)));
        }
    }
    text
}

pub(super) fn pictures(folder: &Path) -> Vec<Vec<u8>> {
    let files = [store::VIEW, store::UI_VIEW];
    files
        .iter()
        .filter_map(|name| std::fs::read(folder.join(name)).ok())
        .collect()
}

/// The console's last lines, oldest first, for the agent to read.
pub(super) fn console_log(ui: &Console) -> String {
    let lines = lines(ui).into_iter();
    let password = ui.source.remote.rcon_password.as_str();
    log_of(lines, password)
}

/// Repeated lines told once with their count, secrets taken out.
fn log_of<'a>(lines: impl Iterator<Item = &'a str>, password: &str) -> String {
    let mut told: Vec<(String, usize)> = Vec::new();
    for line in lines {
        let line = shortened(without_secrets(line, password), LOG_LINE_BYTES);
        let line = line.replace('\n', " ");
        match told.last_mut() {
            Some((last, times)) if *last == line => *times += 1,
            _ => told.push((line, 1)),
        }
    }
    let skipped = told.len().saturating_sub(LOG_LINES);
    let told = told.into_iter().skip(skipped);
    let told = told.map(|(line, times)| match times {
        1 => line + "\n",
        _ => format!("{line} (x{times})\n"),
    });
    told.collect()
}

fn without_secrets(line: &str, password: &str) -> String {
    let line = match password.is_empty() {
        true => line.to_owned(),
        false => line.replace(password, "[removed]"),
    };
    let lower = line.to_ascii_lowercase();
    let ends = SECRET
        .iter()
        .filter_map(|word| Some(lower.find(word)? + word.len()));
    match ends.min() {
        Some(end) if end < line.len() => format!("{} [removed]", &line[..end]),
        _ => line,
    }
}

/// `text` cut to `limit` bytes, saying so.
pub(super) fn shortened(mut text: String, limit: usize) -> String {
    if text.len() > limit {
        text.truncate(text.floor_char_boundary(limit));
        text.push_str("\n... (cut)");
    }
    text
}

/// The console's lines but for the chat and status ones: the status line stays at the bottom,
/// and no command's answer is one.
fn lines(ui: &Console) -> Vec<&str> {
    let output = ui.source.shell.panel.output.iter();
    let results = output.filter(|line| line.level != source_ui::console::panel::Level::ChatRemote);
    results.map(|line| line.text.as_str()).collect()
}

pub(super) fn mark(ui: &Console) -> Vec<String> {
    let lines = lines(ui);
    let start = lines.len().saturating_sub(MARK);
    lines[start..].iter().map(|&line| line.to_owned()).collect()
}

/// The lines printed after `mark`: the last 50 if it has scrolled away.
pub(super) fn since(ui: &Console, mark: &[String]) -> Vec<String> {
    let lines = lines(ui);
    let found = (mark.len()..=lines.len())
        .rev()
        .find(|&end| lines[end - mark.len()..end].iter().eq(mark));
    let start = found.unwrap_or(lines.len().saturating_sub(50));
    lines[start..].iter().map(|&line| line.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::{LOG_LINES, log_of};

    #[test]
    fn the_console_log_collapses_repeats_drops_secrets_and_keeps_the_newest() {
        let lines = [
            "] rcon_password hunter2",
            "Authorization: Bearer abc",
            "rcon said zq9 aloud",
            "again",
            "again",
            "done",
        ];
        let log = log_of(lines.into_iter(), "zq9");
        assert_eq!(
            log,
            "] rcon_password [removed]\nAuthorization [removed]\n\
             rcon said [removed] aloud\nagain (x2)\ndone\n"
        );
        let many: Vec<String> = (0..LOG_LINES + 5).map(|n| format!("line {n}")).collect();
        let log = log_of(many.iter().map(String::as_str), "");
        assert_eq!(log.lines().count(), LOG_LINES);
        assert!(log.starts_with("line 5\n"), "{log}");
    }
}
