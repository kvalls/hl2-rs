use super::*;

fn lines(console: &Console) -> Vec<String> {
    console
        .shell
        .panel
        .output
        .iter()
        .map(|l| l.text.clone())
        .collect()
}

fn new_console() -> Console {
    let mut console = Console::default();
    console.shell.panel.clear_output();
    console
}

#[test]
fn wait_delays_rest_of_submission_by_ticks() {
    let mut console = new_console();
    console.execute("echo a; wait; echo b; wait 2; echo c");
    assert_eq!(lines(&console), ["a"]);
    console.tick(0.016);
    assert_eq!(lines(&console), ["a", "b"]);
    console.tick(0.032);
    assert_eq!(lines(&console), ["a", "b"]);
    console.tick(0.048);
    assert_eq!(lines(&console), ["a", "b", "c"]);
}

#[test]
fn wait_zero_and_non_numeric_run_same_tick() {
    let mut console = new_console();
    console.execute("echo a; wait 0; echo b; wait nope; echo c; wait -3; echo d");
    assert_eq!(lines(&console), ["a", "b", "c", "d"]);
}

#[test]
fn alias_lists_newest_first_replaces_and_shadows_commands() {
    let mut console = new_console();
    console.execute(r#"alias first "echo 1""#);
    console.execute(r#"alias second "echo 2""#);
    console.execute(r#"alias first "echo 1b""#);
    console.execute("alias");
    assert_eq!(
        lines(&console),
        [
            "Current alias commands:",
            "second : echo 2",
            "first : echo 1b",
        ]
    );

    let mut console = new_console();
    console.execute(r#"alias echo "say shadowed""#);
    console.execute("ECHO hi");
    assert_eq!(lines(&console), ["Player: shadowed"]);
}

#[test]
fn alias_enforces_name_length_and_reserved_names() {
    let mut console = new_console();
    let long = "a".repeat(32);
    console.execute(&format!("alias {long} \"echo x\""));
    console.execute("alias dsp_player \"echo x\"");
    console.execute("alias room_type \"echo x\"");
    assert_eq!(
        lines(&console),
        [
            "Alias name is too long",
            "Can't alias dsp_player",
            "Can't alias room_type",
        ]
    );
}

#[test]
fn alias_delayed_commands_queue_after_work_already_due_at_their_tick() {
    let mut console = new_console();
    console.execute(r#"alias sub "echo 1; wait; echo 2""#);
    console.execute("sub; wait; echo 3");
    assert_eq!(lines(&console), ["1"]);
    console.tick(0.016);
    // The caller queued "3" for the next tick before the alias queued "2" for it.
    assert_eq!(lines(&console), ["1", "3", "2"]);

    let mut console = new_console();
    console.execute(r#"alias sub "echo 1; wait; echo 2""#);
    console.execute("sub; echo 3");
    assert_eq!(lines(&console), ["1", "3"]);
    console.tick(0.016);
    assert_eq!(lines(&console), ["1", "3", "2"]);
}

#[test]
fn plus_and_minus_aliases_run_when_typed() {
    let mut console = new_console();
    console.execute(r#"alias +move "echo start""#);
    console.execute(r#"alias -move "echo stop""#);
    console.execute("+move; -move");
    assert_eq!(lines(&console), ["start", "stop"]);
}

#[test]
fn exec_holds_rest_of_line_until_read_lands_then_runs_script_first() {
    let mut console = new_console();
    let effects = console.execute("echo before; exec demo; echo after");
    assert_eq!(lines(&console), ["before"]);
    assert_eq!(
        effects,
        [Effect::Exec {
            request: "demo".into(),
            path: "cfg/demo.cfg".into(),
        }]
    );

    console.tick(0.016);
    assert_eq!(lines(&console), ["before"]);

    console.complete_exec(ExecRead::Ok(
        "# hash comment\necho line1; wait; echo line1_later // c\necho line2\n".into(),
    ));
    assert_eq!(lines(&console), ["before", "line1", "line2", "after"]);
    console.tick(0.032);
    assert_eq!(
        lines(&console),
        ["before", "line1", "line2", "after", "line1_later"]
    );
}

#[test]
fn other_lines_run_during_an_exec_read_and_waits_count_from_the_file() {
    let mut console = new_console();
    console.execute("exec demo; wait; echo after");
    // A line from elsewhere (typed, remote) is not held back by the read.
    console.execute("echo meanwhile");
    assert_eq!(lines(&console), ["meanwhile"]);
    // However many frames the read takes, command time stands still.
    console.tick(0.016);
    console.tick(0.032);
    assert_eq!(lines(&console), ["meanwhile"]);
    console.complete_exec(ExecRead::Ok("echo inside\n".into()));
    assert_eq!(lines(&console), ["meanwhile", "inside"]);
    console.tick(0.048);
    assert_eq!(lines(&console), ["meanwhile", "inside", "after"]);
}

#[test]
fn an_exec_during_a_read_queues_behind_it() {
    let mut console = new_console();
    let first = console.execute("exec one");
    assert_eq!(first.len(), 1);
    assert!(console.execute("exec two; echo after two").is_empty());
    let second = console.complete_exec(ExecRead::Ok("echo from one\n".into()));
    assert_eq!(
        second,
        [Effect::Exec {
            request: "two".into(),
            path: "cfg/two.cfg".into(),
        }]
    );
    console.complete_exec(ExecRead::Ok("echo from two\n".into()));
    assert_eq!(lines(&console), ["from one", "from two", "after two"]);
}

#[test]
fn an_unclosed_quote_ends_with_its_exec_line() {
    let mut console = new_console();
    console.execute("exec demo");
    console.complete_exec(ExecRead::Ok("echo \"open\necho next\n".into()));
    assert_eq!(lines(&console), ["open", "next"]);
}

#[test]
fn exec_takes_one_file_name() {
    let mut console = new_console();
    assert!(console.execute("exec settings GAME").is_empty());
    assert_eq!(lines(&console), ["exec <filename>: execute script file"]);
}

#[test]
fn exec_validates_paths_types_missing_and_oversized() {
    let mut console = new_console();
    assert!(console.execute("exec ../bad").is_empty());
    assert!(console.execute("exec a\\b").is_empty());
    assert!(console.execute("exec C:foo").is_empty());
    assert!(console.execute("exec run.exe").is_empty());
    assert!(console.execute("exec pak.vpk").is_empty());
    assert_eq!(
        lines(&console),
        [
            "exec ../bad: invalid path.",
            "exec a\\b: invalid path.",
            "exec C:foo: invalid path.",
            "exec cfg/run.exe: invalid file type.",
            "exec cfg/pak.vpk: invalid file type.",
        ]
    );

    let mut console = new_console();
    console.execute("exec autoexec.cfg");
    console.complete_exec(ExecRead::Missing);
    console.execute("exec joystick");
    console.complete_exec(ExecRead::Missing);
    console.execute("exec game.cfg");
    console.complete_exec(ExecRead::Missing);
    assert!(lines(&console).is_empty());

    console.execute("exec missing_file");
    console.complete_exec(ExecRead::Missing);
    console.execute("exec huge");
    console.complete_exec(ExecRead::TooLarge);
    assert_eq!(
        lines(&console),
        [
            "'missing_file' not present; not executing.",
            "exec cfg/huge.cfg: file size larger than 1 MB!",
        ]
    );
}

#[test]
fn nested_exec_tracks_depth_and_stops_at_limit() {
    let mut console = new_console();
    let mut effects = console.execute("exec depth0");
    for d in 1..=MAX_EXEC_DEPTH {
        assert_eq!(effects.len(), 1, "depth {d}");
        effects = console.complete_exec(ExecRead::Ok(format!("exec depth{d}")));
    }
    assert!(effects.is_empty());
    assert_eq!(
        lines(&console),
        ["exec: maximum nesting depth (32) exceeded."]
    );
}

#[test]
fn self_recursive_alias_hits_per_frame_cap_instead_of_hanging() {
    let mut console = new_console();
    console.execute(r#"alias spin "spin""#);
    console.execute("spin");
    assert_eq!(
        lines(&console),
        ["Command buffer limit exceeded; dropping remaining commands for this frame."]
    );
    // Queue is cleared for this tick; ticking next frame recovers cleanly.
    console.tick(0.016);
    console.execute("echo alive");
    assert_eq!(lines(&console).last().map(String::as_str), Some("alive"));
}

#[test]
fn a_command_the_remote_console_delays_still_runs_as_remote() {
    let mut console = new_console();
    console.remote.from_rcon = true;
    console.execute("wait; say later");
    console.remote.from_rcon = false;
    console.execute("say now");
    console.tick(0.016);
    let speaker = super::super::remote::RCON_SPEAKER;
    let player = super::super::remote::PLAYER_SPEAKER;
    assert_eq!(
        lines(&console),
        [format!("{player}: now"), format!("{speaker}: later")]
    );
    assert!(
        !console.remote.from_rcon,
        "the origin is restored after the tick"
    );
}

#[test]
fn a_delayed_remote_command_hands_its_effect_to_the_host_as_remote() {
    let mut console = new_console();
    console.remote.from_rcon = true;
    assert!(console.execute("wait; getpos").is_empty());
    console.remote.from_rcon = false;
    console.execute("wait; getpos");
    assert_eq!(
        console.tick(0.016),
        [Effect::Remote(Box::new(Effect::Getpos)), Effect::Getpos]
    );
}
