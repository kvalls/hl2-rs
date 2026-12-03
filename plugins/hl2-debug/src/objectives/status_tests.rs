use super::super::hud_text;
use super::super::plan::Plan;
use super::super::runner::{Outcome, Runner};
use super::super::world::{Counters, NoEntities, Profiling, Stamp, WorldSnapshot};
use super::test_words;
use glam::Vec3;
use std::time::{Duration, Instant};

const TIMED_GROUP: &str = r#"{"title":"Drill","id":"draft_test","continue_on_failure":true,"sequence":[{
    "id":"drill", "title":"drill","deadline_s":40,"on_timeout":"stop","parallel":[{
        "id":"shoot","title":"Finish the drill","progress_label":"practice rounds",
        "condition":{"shots_fired":{"count":5}},"deadline_s":60
    },{
        "id":"bonus","title":"Bonus","condition":{"shots_fired":{"count":8}},"optional":true
    }]
}]}"#;

fn frame(runner: &mut Runner, start: Instant, seconds: u64, shots: u64) -> Instant {
    let now = start + Duration::from_secs(seconds);
    let world = WorldSnapshot {
        live: true,
        eye: Vec3::ZERO,
        yaw: 0.,
        pitch: 0.,
        flashlight: false,
        active_weapon: "",
        owned_weapons: 0,
        counters: Counters {
            shots,
            ..Counters::default()
        },
        spawned: &[],
        kills: &[],
        fps: None,
        entities: &NoEntities,
        map: "d1_trainstation_02",
    };
    runner.update(
        Stamp {
            now,
            unix_seconds: seconds as f64,
            frame: seconds,
        },
        Some(&world),
        &Profiling::default(),
    );
    now
}

#[test]
fn status_keeps_task_progress_and_time_at_completion() {
    let mut runner = Runner::default();
    let plan = Plan::parse(TIMED_GROUP).unwrap();
    let serialized = serde_json::to_string(&plan).unwrap();
    assert_eq!(Plan::parse(&serialized).unwrap(), plan);
    runner.load(plan);
    let start = Instant::now();
    frame(&mut runner, start, 0, 0);
    let now = frame(&mut runner, start, 33, 2);
    assert_eq!(
        runner.session().unwrap().status_lines(now)[2],
        "     - shoot — Finish the drill: in progress (2/5 practice rounds, 00:00:07/00:00:40 left)"
    );
    frame(&mut runner, start, 37, 5);
    let now = frame(&mut runner, start, 62, 8);
    let session = runner.session().unwrap();
    assert_eq!(
        session.status_lines(now)[2],
        "     - shoot — Finish the drill: done (5/5 practice rounds, 00:00:03/00:00:40 remained)"
    );
    assert_eq!(session.header(now).outcome, Some(Outcome::Completed));
    assert_eq!(
        session.final_tasks().collect::<Vec<_>>(),
        [(0, Outcome::Completed)]
    );
}

#[test]
fn group_timeout_keeps_the_task_result_for_the_finished_card() {
    let mut runner = Runner::default();
    runner.load(Plan::parse(TIMED_GROUP).unwrap());
    let start = Instant::now();
    frame(&mut runner, start, 0, 0);
    frame(&mut runner, start, 38, 3);
    let now = frame(&mut runner, start, 40, 3);
    let session = runner.session().unwrap();
    assert_eq!(
        session.status_lines(now)[2],
        "     - shoot — Finish the drill: failed (3/5 practice rounds, 00:00:40 timeout)"
    );
    let header = session.header(now);
    assert_eq!(header.outcome, Some(Outcome::TimedOut));
    assert_eq!(
        session.final_tasks().collect::<Vec<_>>(),
        [(0, Outcome::TimedOut)]
    );
    let mut text = String::new();
    assert_eq!(
        hud_text::header(&mut text, &test_words(), &header),
        hud_text::Urgency::Critical
    );
    assert_eq!(text, "Timed out");
    assert!(
        runner
            .outputs()
            .unwrap()
            .unsuccessful
            .contains(&(0, Outcome::TimedOut))
    );
}

#[test]
fn a_required_failure_that_advances_still_leaves_the_plan_incomplete() {
    let mut runner = Runner::default();
    let plan = r#"{"title":"Drill","id":"draft_test","continue_on_failure":true,"sequence":[{
        "id":"shoot","title":"Finish the drill","condition":{"shots_fired":{"count":5}},
        "fail_if":{"shots_fired":{"count":3}}
    }]}"#;
    runner.load(Plan::parse(plan).unwrap());
    let start = Instant::now();
    frame(&mut runner, start, 0, 0);
    let now = frame(&mut runner, start, 3, 3);
    let session = runner.session().unwrap();
    assert_eq!(session.header(now).outcome, Some(Outcome::Incomplete));
    assert_eq!(
        session.final_tasks().collect::<Vec<_>>(),
        [(0, Outcome::Failed)]
    );
    assert_eq!(
        session.status_lines(now)[1],
        "1. shoot — Finish the drill: failed (3/5, 00:00:03)"
    );
    assert_eq!(
        runner.outputs().unwrap().unsuccessful,
        [(0, Outcome::Failed)]
    );
}

#[test]
fn an_unmet_group_threshold_leaves_the_plan_incomplete() {
    let mut runner = Runner::default();
    let plan = r#"{"title":"Drill","id":"draft_test","continue_on_failure":true,"sequence":[{
        "id":"drill", "title":"drill","deadline_s":1,"min_completed":1,"parallel":[{
            "id":"shoot","title":"Finish the drill","optional":true,
            "condition":{"shots_fired":{"count":5}}
        }]
    }]}"#;
    runner.load(Plan::parse(plan).unwrap());
    let start = Instant::now();
    frame(&mut runner, start, 0, 0);
    let now = frame(&mut runner, start, 1, 0);
    let session = runner.session().unwrap();
    assert_eq!(session.header(now).outcome, Some(Outcome::Incomplete));
    assert_eq!(session.final_tasks().count(), 0);
}

#[test]
fn blank_or_multiline_progress_labels_are_refused() {
    for bad in ["   ", r"two\nlines"] {
        let plan = TIMED_GROUP.replace("practice rounds", bad);
        assert!(Plan::parse(&plan).unwrap_err().contains("progress_label"));
    }
}
