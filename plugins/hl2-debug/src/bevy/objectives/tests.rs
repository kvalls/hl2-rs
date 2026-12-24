//! Adapter tests: `objectives` through the console and the runtime extension's `effect`, plan
//! files read off the frame thread, finish actions on the host, and the idle path.
use super::{Objectives, profiling};
use crate::bevy::host::State;
use crate::objectives::Phase;
use hl2_bevy::extensions::{Context, RuntimeExtension};
use hl2_bevy::performance::status::{ProfilingSnapshot, RecorderState, StageRecorder};
use hl2_bevy::simulation::Simulation;
use hl2_bevy::ui_host::Console;
use std::time::Duration;

fn simulation() -> Simulation {
    let world = modkit_core::World::default();
    Simulation::new(&world, glam::Vec3::ZERO, 0., 0., false, vec![])
}

fn console() -> Console {
    let mut source = hl2_ui::console::Console::default();
    let mut extensions = hl2_ui::extensions::Extensions::default();
    crate::register(&mut extensions).unwrap();
    extensions.install(&mut source);
    Console::new(source)
}

/// Submits a console line and hands its effects to the plugin, as the host does.
fn submit(state: &mut State, sim: &mut Simulation, ui: &mut Console, line: &str) {
    for effect in ui.source.submit(line) {
        let hl2_ui::console::Effect::Extension(event) = effect else {
            panic!("unexpected effect for {line}");
        };
        let mut context = Context {
            simulation: sim,
            gameplay: None,
            console: Some(ui),
        };
        assert!(state.effect(&mut context, &event), "{line}");
    }
}

fn output(ui: &Console) -> String {
    ui.report()["output"].to_string()
}

const PLAN: &str = "{'id': 'smoke', 'title': 'Smoke', 'on_finish': 'auto_exit', 'sequence': [{'id': 'light', 'title': 'Press %impulse 100%', 'condition': {'flashlight': {'on': true}}}]}";

#[test]
fn objectives_pushes_reports_and_stops_a_plan_through_the_console() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    submit(&mut state, &mut sim, &mut ui, "objectives status");
    assert!(
        output(&ui).contains("objectives: no plan"),
        "{}",
        output(&ui)
    );
    submit(
        &mut state,
        &mut sim,
        &mut ui,
        &format!("objectives push \"{PLAN}\""),
    );
    assert!(
        output(&ui).contains("loaded \\\"Smoke\\\""),
        "{}",
        output(&ui)
    );
    let report = state.report().unwrap();
    assert_eq!(report["debug_objectives"]["phase"], "armed");
    assert_eq!(report["debug_objectives"]["tasks"][0]["id"], "light");
    submit(&mut state, &mut sim, &mut ui, "objectives skip");
    assert!(output(&ui).contains("has not started"), "{}", output(&ui));
    // Stopping finishes the session and applies `auto_exit`: the trace finishes and the game
    // quits, which takes the report's last snapshot with the finished session in it.
    submit(&mut state, &mut sim, &mut ui, "objectives stop");
    assert!(ui.quit_requested && sim.finish_trace);
    let report = state.report().unwrap();
    assert_eq!(report["debug_objectives"]["finish_reason"], "manual");
    let entries = &report["debug_objectives"]["timeline"]["entries"];
    assert_eq!(entries[0]["event"], "finish");
    submit(&mut state, &mut sim, &mut ui, "objectives clear");
    assert!(state.report().unwrap()["debug_objectives"].is_null());
}

#[test]
fn objectives_rejects_bad_usage_and_invalid_plans() {
    let (mut state, mut sim, mut ui) = (State::default(), simulation(), console());
    assert!(ui.source.submit("objectives load").is_empty());
    assert!(ui.source.submit("objectives frobnicate").is_empty());
    submit(
        &mut state,
        &mut sim,
        &mut ui,
        "objectives push \"{'id': 'x', 'title': 'X', 'sequence': [{}], 'parallel': [{}]}\"",
    );
    assert!(
        output(&ui).contains("found sequence and parallel"),
        "{}",
        output(&ui)
    );
    assert!(state.report().unwrap()["debug_objectives"].is_null());
}

#[test]
fn a_plan_file_loads_off_the_frame_thread_and_arms_on_a_later_frame() {
    let path = std::env::temp_dir().join(format!("hl2rs-objectives-{}.json", std::process::id()));
    std::fs::write(&path, PLAN.replace('\'', "\"")).unwrap();
    let (mut objectives, mut sim, mut ui) = (Objectives::default(), simulation(), console());
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Load(path.display().to_string()),
    );
    assert_eq!(objectives.runner.phase(), Phase::Idle);
    for _ in 0..500 {
        let mut context = Context {
            simulation: &mut sim,
            gameplay: None,
            console: Some(&mut ui),
        };
        objectives.input(&mut context);
        if objectives.pending.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    std::fs::remove_file(&path).unwrap();
    // Without gameplay the session stays armed.
    assert_eq!(objectives.runner.phase(), Phase::Armed);
    assert!(
        output(&ui).contains("loaded \\\"Smoke\\\""),
        "{}",
        output(&ui)
    );

    let missing = std::env::temp_dir().join("hl2rs-objectives-missing.json");
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Load(missing.display().to_string()),
    );
    while objectives
        .pending
        .as_ref()
        .is_some_and(|p| p.1.get().is_none())
    {
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut context = Context {
        simulation: &mut sim,
        gameplay: None,
        console: Some(&mut ui),
    };
    objectives.input(&mut context);
    assert!(output(&ui).contains("could not load"), "{}", output(&ui));
    assert_eq!(objectives.runner.phase(), Phase::Armed);
}

#[test]
fn an_idle_runner_does_no_frame_work() {
    let (mut objectives, mut sim, mut ui) = (Objectives::default(), simulation(), console());
    for _ in 0..3 {
        let mut context = Context {
            simulation: &mut sim,
            gameplay: None,
            console: Some(&mut ui),
        };
        objectives.input(&mut context);
    }
    assert_eq!(objectives.frame, 0);
    assert!(objectives.report().is_none());
}

#[test]
fn the_profiler_status_maps_to_the_runners_facts() {
    assert_eq!(
        profiling(None),
        crate::objectives::world::Profiling::default()
    );
    let snapshot = ProfilingSnapshot {
        stages: Some(StageRecorder {
            state: RecorderState::Recording,
            elapsed: Duration::from_secs(3),
            frames: 360,
        }),
        trace: None,
    };
    let facts = profiling(Some(snapshot));
    assert!(facts.stages_present && facts.stages_recording);
    assert_eq!(facts.stage_sample, Some(360));
    assert_eq!(facts.stage_elapsed, Duration::from_secs(3));
}

#[test]
fn standalone_plan_reuses_a_matching_gameplay_map_unless_forced() {
    for (fields, reload) in [
        (r#""map":"D1_TRAINSTATION_02","#, false),
        (
            r#""map":"D1_TRAINSTATION_02","map_force_reload":false,"#,
            false,
        ),
        (
            r#""map":"D1_TRAINSTATION_02","map_force_reload":true,"#,
            true,
        ),
        (r#""map_force_reload":true,"#, false),
    ] {
        let mut objectives = Objectives::default();
        let mut ui = console();
        let json = format!("{{{fields}{}", &PLAN[1..]).replace('\'', "\"");
        let plan = crate::objectives::Plan::parse(&json).unwrap();
        objectives.adopt(plan, &mut ui, Some("d1_trainstation_02"));
        assert_eq!(
            objectives.runner.phase(),
            if reload { Phase::Idle } else { Phase::Armed }
        );
        assert_eq!(
            ui.source.tick(0.),
            if reload {
                vec![hl2_ui::console::Effect::Map("D1_TRAINSTATION_02".into())]
            } else {
                vec![]
            },
        );
    }
}

#[test]
fn standalone_plan_loads_its_map_and_arms_once_the_map_finishes_loading() {
    let (mut objectives, mut sim, mut ui) = (Objectives::default(), simulation(), console());
    let with_map = |map: &str| format!("{{'map': '{map}', {}", &PLAN[1..]).replace('\'', "\"");
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Push(with_map("d1_trainstation_02")),
    );
    assert_eq!(objectives.runner.phase(), Phase::Idle);
    assert_eq!(
        ui.source.tick(0.),
        vec![hl2_ui::console::Effect::Map("d1_trainstation_02".into())]
    );

    // An old active plan stays until the replacement map unloads it, then the new plan arms.
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Push(PLAN.replace('\'', "\"")),
    );
    assert_eq!(objectives.runner.phase(), Phase::Armed);
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Push(with_map("d1_trainstation_02")),
    );
    let _ = ui.source.tick(0.);
    objectives.map_unloaded(&mut ui, Some("d1_trainstation_02"));
    assert_eq!(objectives.runner.phase(), Phase::Idle);
    objectives.map_loaded(&mut ui, &mut sim, "d1_trainstation_02", true);
    assert_eq!(objectives.runner.phase(), Phase::Armed);

    // A failed map load drops the awaiting plan rather than arming it.
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Clear,
    );
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Push(with_map("missing_map")),
    );
    let _ = ui.source.tick(0.);
    objectives.map_loaded(&mut ui, &mut sim, "missing_map", false);
    assert_eq!(objectives.runner.phase(), Phase::Idle);
    assert!(output(&ui).contains("did not load"), "{}", output(&ui));

    // A mid-plan node with `"map"` preserves the active session across that map reload, then unlocks.
    let multi = r#"{"id":"multi","title":"Multi","sequence":[
        {"id":"first","title":"First","condition":{"shots_fired":{"count":1}}},
        {"id":"second","title":"Second","map":"d1_trainstation_03","on_start":["echo arrived"],"condition":{"shots_fired":{"count":1}}}
    ]}"#;
    objectives.command(
        &mut sim,
        None,
        &mut ui,
        crate::objectives::command::Command::Push(multi.to_owned()),
    );
    let step = |objectives: &mut Objectives, ui: &mut Console, sim: &mut Simulation, shots: u64| {
        objectives.frame += 1;
        let now_stamp = objectives.stamp(None);
        let world = crate::objectives::world::WorldSnapshot {
            map: "d1_trainstation_02",
            live: true,
            eye: glam::Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            flashlight: false,
            active_weapon: "",
            owned_weapons: 0,
            counters: crate::objectives::world::Counters {
                shots,
                ..Default::default()
            },
            spawned: &[],
            kills: &[],
            fps: None,
            entities: &crate::objectives::world::NoEntities,
        };
        let profiling = crate::objectives::world::Profiling::default();
        objectives
            .runner
            .update(now_stamp, Some(&world), &profiling);
        objectives.drain(ui, sim, None);
    };
    step(&mut objectives, &mut ui, &mut sim, 0);
    step(&mut objectives, &mut ui, &mut sim, 1);
    assert_eq!(
        ui.source.tick(0.),
        vec![hl2_ui::console::Effect::Map("d1_trainstation_03".into())]
    );
    assert_eq!(objectives.runner.phase(), Phase::Paused);
    objectives.map_unloaded(&mut ui, Some("d1_trainstation_03"));
    assert_eq!(objectives.runner.phase(), Phase::Paused);
    objectives.map_loaded(&mut ui, &mut sim, "d1_trainstation_03", true);
    objectives.map_installed();
    step(&mut objectives, &mut ui, &mut sim, 1);
    let report = objectives.report().unwrap();
    assert_eq!(report["tasks"][1]["state"], "active");
    // Unloading to an unrelated map or menu clears the session as usual.
    objectives.map_unloaded(&mut ui, None);
    assert_eq!(objectives.runner.phase(), Phase::Idle);
}

#[test]
fn navigation_requires_a_running_plan_and_focused_gameplay_key_edge() {
    use super::{Command, navigation_key};
    use bevy::prelude::{ButtonInput, KeyCode};
    use hl2_bevy::extensions::Input;

    for (key, command) in [
        (KeyCode::Digit9, Command::Previous),
        (KeyCode::Digit0, Command::Skip(None)),
    ] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        let check = |keys: &ButtonInput<KeyCode>, phase, focused, cursor_grabbed| {
            navigation_key(
                phase,
                &Input {
                    keys,
                    buttons: &Default::default(),
                    focused,
                    cursor_grabbed,
                    aspect: 1.,
                    time: None,
                },
            )
        };
        for phase in [Phase::Idle, Phase::Armed, Phase::Paused, Phase::Finished] {
            assert_eq!(check(&keys, phase, true, true), None);
        }
        assert_eq!(check(&keys, Phase::Running, false, true), None);
        assert_eq!(check(&keys, Phase::Running, true, false), None);
        assert_eq!(check(&keys, Phase::Running, true, true), Some(command));
        keys.clear();
        assert_eq!(check(&keys, Phase::Running, true, true), None);
    }
}

#[test]
fn virtual_stamp_accumulates_scene_time_and_handles_map_resets() {
    let mut objectives = Objectives::default();
    assert_eq!(objectives.stamp(None).now, std::time::Duration::ZERO);
    // First scene timestamp establishes baseline without jumping.
    assert_eq!(objectives.stamp(Some(10.0)).now, std::time::Duration::ZERO);
    // Normal advance adds delta.
    assert_eq!(
        objectives.stamp(Some(12.5)).now,
        std::time::Duration::from_millis(2500)
    );
    // None or non-finite holds steady.
    assert_eq!(
        objectives.stamp(None).now,
        std::time::Duration::from_millis(2500)
    );
    assert_eq!(
        objectives.stamp(Some(f64::NAN)).now,
        std::time::Duration::from_millis(2500)
    );
    // A decrease (new map's restarted clock) counts from zero on the new map.
    assert_eq!(
        objectives.stamp(Some(0.5)).now,
        std::time::Duration::from_millis(3000)
    );
    assert_eq!(
        objectives.stamp(Some(1.0)).now,
        std::time::Duration::from_millis(3500)
    );
}
