use super::launch::{self, Run};
use super::{Agent, admit, agent, refusal};
use crate::commands::Request;
use crate::ui_tests::console;
use hl2_ui::console::{Console, Effect};

fn tokens(line: &str) -> Vec<String> {
    source_ui::console::command::tokenize(line)
        .unwrap()
        .remove(0)
}

fn prompted(effects: &[Effect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Extension(value) => match serde_json::from_value(value.clone()) {
                Ok(Request::Prompt(text)) => Some(text),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// What a line asked the host for, submitted by `how`.
fn sent(console: &mut Console, how: impl FnOnce(&mut Console) -> Vec<Effect>) -> Vec<String> {
    let mut effects = how(console);
    effects.extend(console.tick(0.));
    prompted(&effects)
}

#[test]
fn only_the_player_starts_a_prompt_and_only_with_an_agent() {
    let mut console = console();
    assert!(
        sent(&mut console, |c| c.submit_local("prompt hello")).is_empty(),
        "no agent"
    );
    console.submit_local("prompt_agent claude");
    assert_eq!(agent(&console), Agent::Claude);
    // Typed: as written, quotes and semicolons too.
    let line = r#"prompt make "this" brick; then $(rm -rf /) `x`"#;
    let typed = sent(&mut console, |c| c.submit_local(line));
    assert_eq!(typed, [r#"make "this" brick; then $(rm -rf /) `x`"#]);
    // It shows as chat does.
    let lines = console.shell.panel.shown_lines().into_iter();
    let said = lines.map(|(_, line)| console.shell.panel.shown_text(line));
    let said: Vec<_> = said.filter(|l| l.contains("Player: make")).collect();
    assert_eq!(said.len(), 1, "once: {said:?}");
    // A bound key.
    let key = sent(&mut console, |c| c.execute_player("prompt add a lamp"));
    assert_eq!(key, ["add a lamp"]);
    // An alias and a wait of the player's stay theirs.
    console.submit_local("alias pp \"wait; prompt later\"");
    assert_eq!(
        sent(&mut console, |c| {
            let mut effects = c.submit_local("pp");
            effects.extend(c.tick(0.1));
            effects
        }),
        ["later"]
    );
    // Scripts, startup lines, map logic (`submit`) and the remote console are refused.
    assert!(sent(&mut console, |c| c.execute("prompt x")).is_empty());
    assert!(sent(&mut console, |c| c.submit("prompt x")).is_empty());
    assert!(
        sent(&mut console, |c| {
            c.remote.from_rcon = true;
            let effects = c.execute_player("prompt x");
            c.remote.from_rcon = false;
            effects
        })
        .is_empty()
    );
}

#[test]
fn a_script_run_by_the_player_cannot_prompt() {
    let mut console = console();
    console.submit_local("prompt_agent claude");
    let effects = console.submit_local("exec paid");
    assert!(effects.iter().any(|e| matches!(e, Effect::Exec { .. })));
    let ran = console.complete_exec(hl2_ui::console::ExecRead::Ok("prompt x".into()));
    assert!(prompted(&ran).is_empty());
}

#[test]
fn commands_that_end_the_game_or_get_around_the_list_are_refused() {
    let alias = |name: &str| name == "mine";
    for line in [
        "quit",
        "QUIT",
        "exec a",
        "bind k quit",
        "alias a quit",
        "rcon_password x",
        "sv_rcon_log 0",
        "prompt again",
        "prompt_agent none",
        "gamemenucommand quit",
        "on_map_loaded quit",
        "wait 10",
        "toggle prompt_max_commands 1 2",
        "incrementvar hostport 1 2 1",
        "ent_fire x Command quit",
        "mine",
    ] {
        assert!(refusal(&tokens(line), alias).is_some(), "{line}");
    }
    for line in [
        "sv_cheats 1",
        "give weapon_smg1",
        "ent_create npc_citizen",
        "brush_paint look all brick/brickwall001a",
        "map_ext status",
        "ent_fire door Open",
    ] {
        assert!(refusal(&tokens(line), alias).is_none(), "{line}");
    }
}

#[test]
fn the_request_is_one_argument_and_the_token_is_not_in_the_command_line() {
    let run = Run {
        url: "http://127.0.0.1:1/mcp",
        token: "secret",
        instruction: "fixed",
        message: r#"--tools "x"; $(y)"#,
    };
    let folder = std::path::Path::new("folder");
    for agent in [Agent::Claude, Agent::Opencode] {
        let launch = launch::launch(agent, &run, folder).unwrap();
        assert_eq!(launch.args.last().unwrap(), r#"--tools "x"; $(y)"#);
        assert_eq!(launch.args[launch.args.len() - 2], "--");
        assert!(
            launch
                .args
                .iter()
                .all(|a| !a.to_string_lossy().contains("secret"))
        );
    }
    assert!(launch::launch(Agent::None, &run, folder).is_none());
}

#[test]
fn the_answer_is_read_from_what_each_agent_prints() {
    let claude = r#"{"type":"result","is_error":false,"result":"Done."}"#;
    assert_eq!(launch::answer(Agent::Claude, claude), Ok("Done.".into()));
    let failed = r#"{"is_error":true,"result":"Not signed in"}"#;
    assert_eq!(
        launch::answer(Agent::Claude, failed),
        Err("Not signed in".into())
    );
    let open = "{\"type\":\"text\",\"part\":{\"text\":\"first\"}}\n{\"type\":\"text\",\"part\":{\"text\":\"last\"}}";
    assert_eq!(launch::answer(Agent::Opencode, open), Ok("last".into()));
    assert!(launch::answer(Agent::Claude, "").is_err());
}

#[test]
fn a_line_runs_whole_or_not_at_all_and_within_the_limit() {
    let none = |_: &str| false;
    assert_eq!(admit("god; echo \"a;b\"", 2, none).unwrap().len(), 2);
    assert!(admit("god; quit", 9, none).is_err());
    assert!(admit("god; echo", 1, none).is_err());
}
