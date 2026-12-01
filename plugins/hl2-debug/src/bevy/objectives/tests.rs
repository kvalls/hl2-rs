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
