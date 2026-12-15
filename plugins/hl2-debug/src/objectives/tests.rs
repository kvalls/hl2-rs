//! Portable runner tests: plans, both clocks, baselines, edges, deadlines, the graph, skips,
//! the timeline, commands and the card text. A fake world and a hand-driven clock stand in for
//! the host.
use super::command::{Command, parse};
use super::condition::Progress;
use super::hud_text;
use super::plan::{OnFinish, Plan, StartMode};
use super::runner::{FinishReason, Phase, Runner};
use super::timeline::Event;
use super::world::{
    CounterFold, Counters, EntityPoses, EntityRef, Pose, Profiling, RawCounters, Stamp, TraceFacts,
    WorldSnapshot,
};
use glam::{Quat, Vec3};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Poses {
    boss_killer: Option<&'static str>,
    poses: BTreeMap<String, Pose>,
    alive: BTreeMap<String, usize>,
    /// `(id, parent class, centre, held)` for each live remain.
    remains: Vec<(usize, &'static str, Vec3, bool)>,
}
impl EntityPoses for Poses {
    fn killed_by(&self, victim: &str, attacker: &str) -> bool {
        victim == "mh_boss" && self.boss_killer == Some(attacker)
    }
    fn for_each_remain(&self, parent_classname: &str, visit: &mut dyn FnMut(usize, Vec3, bool)) {
        for (id, parent, centre, held) in &self.remains {
            if parent.eq_ignore_ascii_case(parent_classname) {
                visit(*id, *centre, *held);
            }
        }
    }
    fn pose(&self, entity: EntityRef<'_>) -> Option<Pose> {
        match entity {
            EntityRef::Name(name) => self.poses.get(name).copied(),
            EntityRef::Id(id) => self.poses.get(&id.to_string()).copied(),
        }
    }
    fn alive_count(&self, classname: Option<&str>, targetname: Option<&str>) -> usize {
        if let Some(name) = targetname {
            return self.alive.get(name).copied().unwrap_or(0);
        }
        match classname {
            Some(class) => self
                .alive
                .iter()
                .filter(|(c, _)| c.eq_ignore_ascii_case(class))
                .map(|(_, count)| *count)
                .sum(),
            None => self.alive.values().sum(),
        }
    }
}

/// A fake world, a hand-driven clock and the profiler facts.
struct Rig {
    runner: Runner,
    base: Instant,
    seconds: f64,
    frame: u64,
    live: bool,
    loading: bool,
    eye: Vec3,
    yaw: f32,
    flashlight: bool,
    weapon: String,
    counters: Counters,
    spawned: Vec<String>,
    kills: Vec<(String, String)>,
    fps: Option<f64>,
    poses: Poses,
    profiling: Profiling,
}
impl Rig {
    fn new(plan: &str) -> Self {
        let mut runner = Runner::default();
        runner.load(Plan::parse(plan).expect("plan"));
        Self {
            runner,
            base: Instant::now(),
            seconds: 0.,
            frame: 0,
            live: true,
            loading: false,
            eye: Vec3::ZERO,
            yaw: 0.,
            flashlight: false,
            weapon: String::new(),
            counters: Counters::default(),
            spawned: vec![],
            kills: vec![],
            fps: None,
            poses: Poses::default(),
            profiling: Profiling::default(),
        }
    }
    fn stamp(&self) -> Stamp {
        Stamp {
            now: self.base + Duration::from_secs_f64(self.seconds),
            unix_seconds: 1_000_000. + self.seconds,
            frame: self.frame,
        }
    }
    /// Advances `dt` seconds, then runs one frame.
    fn frame(&mut self, dt: f64) {
        self.frame_on(dt, "d1_trainstation_02");
    }
    fn frame_on(&mut self, dt: f64, map: &str) {
        self.seconds += dt;
        self.frame += 1;
        let stamp = self.stamp();
        let world = WorldSnapshot {
            map,
            live: self.live,
            eye: self.eye,
            yaw: self.yaw,
            pitch: 0.,
            flashlight: self.flashlight,
            active_weapon: &self.weapon,
            owned_weapons: 2,
            counters: self.counters,
            spawned: &self.spawned,
            kills: &self.kills,
            fps: self.fps,
            entities: &self.poses,
        };
        let world = (!self.loading).then_some(&world);
        self.runner.update(stamp, world, &self.profiling);
    }
    fn frames(&mut self, count: usize, dt: f64) {
        for _ in 0..count {
            self.frame(dt);
        }
    }
    fn now(&self) -> Instant {
        self.stamp().now
    }
    fn phase(&self) -> Phase {
        self.runner.phase()
    }
    fn state(&self, id: &str) -> serde_json::Value {
        let report = self.runner.session().unwrap().report(self.now());
        let tasks = report["tasks"].as_array().unwrap().clone();
        tasks
            .into_iter()
            .find(|t| t["id"] == id)
            .unwrap_or_else(|| panic!("task {id}"))["state"]
            .clone()
    }
    fn active_ids(&self) -> Vec<String> {
        let session = self.runner.session().unwrap();
        let now = self.now();
        session
            .active_tasks(now)
            .map(|t| session.task(t.index).id.clone())
            .collect()
    }
    fn events(&self) -> Vec<(Event, Option<String>)> {
        let report = self.runner.session().unwrap().report(self.now());
        report["timeline"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    serde_json::from_value(e["event"].clone()).unwrap(),
                    e["id"].as_str().map(str::to_owned),
                )
            })
            .collect()
    }
    fn active_seconds(&self) -> f64 {
        self.runner
            .session()
            .unwrap()
            .active_elapsed(self.now())
            .as_secs_f64()
    }
}

impl<'de> serde::Deserialize<'de> for Event {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(match name.as_str() {
            "start" => Event::Start,
            "pause" => Event::Pause,
            "resume" => Event::Resume,
            "unlock" => Event::Unlock,
            "complete" => Event::Complete,
            "timeout" => Event::Timeout,
            "fail" => Event::Fail,
            "skip" => Event::Skip,
            "previous" => Event::Previous,
            "respawn" => Event::Respawn,
            "drop" => Event::Drop,
            "incomplete" => Event::Incomplete,
            _ => Event::Finish,
        })
    }
}

const SEQUENCE: &str = r#"{"title": "Seq", "id":"draft_test","continue_on_failure":true,"sequence": [
    {"id": "light", "title": "Press %impulse 100%", "condition": {"flashlight": {"on": true}}},
    {"id": "shoot", "title": "Fire %+attack%", "condition": {"shots_fired": {"count": 3}}}
]}"#;

#[test]
fn every_predicate_round_trips_through_json() {
    let text = r#"{"title": "All", "session_deadline_s": 60, "trace_budget_mb": 512,
      "start_mode": "after_profile_warmup", "on_finish": "auto_exit", "id":"draft_test","continue_on_failure":true,"sequence": [
      {"id": "a", "title": "A", "on_start": ["impulse 101"], "on_complete": ["echo a"],
       "deadline_s": 5, "on_timeout": "stop", "on_fail": "stop",
       "fail_if": {"not": {"weapon_equipped": {"class": "weapon_smg1"}}},
       "condition": {"all": [
         {"reach": {"pos": [1, 2, 3], "radius": 64, "yaw": 90, "pitch": -10, "angle_tol": 20}},
         {"hold": {"seconds": 2, "while": {"any": [{"loadout_owned": {"min_count": 2}}]}}},
         {"flashlight": {"on": true, "require_change": true}},
         {"shots_fired": {"count": 1}},
         {"projectile_spawned": {"count": 1, "kind": "grenade", "by_player": false}},
         {"gibs_created": {"count": 1}}, {"launch_impact": {"count": 1}},
         {"entity_spawned": {"count": 1, "classname": "npc_zombie"}},
         {"entity_moved": {"targetname": "door", "min_angle": 30}},
         {"entity_moved": {"entity": 42, "min_dist": 8}}]}},
      {"id": "g", "title": "Group",  "min_completed": 1, "deadline_s": 9,
       "parallel": [{"id": "b", "title": "B", "optional": true,
                  "condition": {"hold": {"seconds": 1}}}]}]}"#;
    let plan = Plan::parse(text).unwrap();
    assert_eq!(plan.start_mode, StartMode::AfterProfileWarmup);
    assert_eq!(plan.on_finish, OnFinish::AutoExit);
    let again = Plan::parse(&serde_json::to_string(&plan).unwrap()).unwrap();
    assert_eq!(plan, again);
}

#[test]
fn invalid_plans_are_rejected_with_a_reason() {
    let task = |id: &str, extra: &str| {
        format!(
            r#"{{"id": "{id}", "title": "x", {extra} "condition": {{"hold": {{"seconds": 1}}}}}}"#
        )
    };
    let plan = |steps: String| {
        format!(
            r#"{{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{steps}]}}"#
        )
    };
    let cases = [
        (plan(String::new()), "found none"),
        (r#"{"title":"Old draft","steps":[]}"#.into(), "found none"),
        (plan(format!("{},{}", task("a", ""), task("A", ""))), "duplicate"),
        (plan(r#"{"id":"g", "title":"g", "parallel": []}"#.into()), "found none"),
        (
            plan(format!(r#"{{"id":"g", "title":"g", "parallel": [{}]}}"#, task("a", r#""optional": true,"#))),
            "only optional",
        ),
        (
            plan(format!(r#"{{"id":"g", "title":"g", "parallel": [{}]}}"#, task("a", r#""after": [],"#))),
            "unknown field",
        ),
        (
            plan(r#"{"id": "a", "title": "x", "condition": {"entity_moved": {"min_dist": 1}}}"#.into()),
            "exactly one",
        ),
        (
            plan(r#"{"id": "a", "title": "x", "condition": {"reach": {"pos": [0,0,0], "radius": 0}}}"#.into()),
            "positive radius",
        ),
        (plan(task("a", r#""deadline_s": -1,"#)), "positive"),
        (plan(task("a", r#""bogus": 1,"#)), "unknown field"),
    ];
    for (text, reason) in cases {
        let error = Plan::parse(&text).expect_err(&text);
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn empty_arrays_are_ignored_and_conflicting_shapes_name_the_node() {
    let leaf = serde_json::json!({"id":"leaf","title":"Leaf","sequence":[],"parallel":[],
        "condition":{"flashlight":{"on":true}}});
    let mut rig = Rig::new(&leaf.to_string());
    rig.frame(0.);
    assert_eq!(rig.active_ids(), ["leaf"]);
    assert_eq!(rig.runner.session().unwrap().header(rig.now()).steps, 1);
    let valid = serde_json::json!({"id":"root","title":"Root","parallel":[],"sequence":[
        {"id":"batch","title":"Batch","sequence":[],"parallel":[leaf]}]});
    let plan = Plan::parse(&valid.to_string()).unwrap();
    let canonical = serde_json::to_value(&plan).unwrap();
    assert!(canonical.get("parallel").is_none());
    assert!(canonical["sequence"][0].get("sequence").is_none());
    let mut conflicting = valid.clone();
    conflicting["sequence"][0]["sequence"] = serde_json::json!([leaf]);
    let error = Plan::parse(&conflicting.to_string()).unwrap_err();
    assert!(error.contains(r#"$.sequence[0] (id "batch")"#));
    assert!(error.contains("found sequence and parallel"));
    let mut conflicting = valid;
    conflicting["sequence"][0]["condition"] = leaf["condition"].clone();
    assert!(
        Plan::parse(&conflicting.to_string())
            .unwrap_err()
            .contains("found condition and parallel")
    );
}

#[test]
fn root_group_hooks_use_the_same_sequence_rules_as_nested_groups() {
    let text = r#"{"id":"plot","title":"Plot","continue_on_failure":true,
        "on_start":["begin plot"],"on_failed":["plot incomplete"],"sequence":[
      {"id":"first","title":"First","deadline_s":1,"condition":{"hold":{"seconds":5}}},
      {"id":"second","title":"Second","condition":{"flashlight":{"on":true}}}
    ]}"#;
    let mut rig = Rig::new(text);
    rig.frame(0.);
    assert_eq!(rig.runner.outputs().unwrap().commands, ["begin plot"]);
    rig.frame(1.);
    assert_eq!(rig.state("first"), "timed_out");
    assert_eq!(rig.active_ids(), ["second"]);
    rig.flashlight = true;
    rig.frame(0.1);
    assert_eq!(rig.phase(), Phase::Finished);
    assert_eq!(
        rig.runner.outputs().unwrap().commands,
        ["begin plot", "plot incomplete"]
    );

    let critical = text.replace(r#""deadline_s":1"#, r#""deadline_s":1,"on_timeout":"stop""#);
    let mut rig = Rig::new(&critical);
    rig.frame(0.);
    rig.frame(1.);
    assert_eq!(
        rig.runner.session().unwrap().finish_reason(),
        Some(FinishReason::Stopped)
    );
    assert_eq!(rig.state("second"), "locked");
    assert_eq!(rig.runner.outputs().unwrap().commands, ["begin plot"]);
}

#[test]
fn a_sequence_unlocks_the_next_task_after_each_completion() {
    let mut rig = Rig::new(SEQUENCE);
    assert_eq!(rig.phase(), Phase::Armed);
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Running);
    assert_eq!(rig.active_ids(), ["light"]);
    rig.flashlight = true;
    rig.frame(0.016);
    assert_eq!(rig.state("light"), "completed");
    assert_eq!(rig.active_ids(), ["shoot"]);
    let outputs = rig.runner.outputs().unwrap();
    assert_eq!(outputs.completed, [0]);
    rig.counters.shots += 3;
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Finished);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.finish_reason(), Some(FinishReason::Completed));
    assert_eq!(
        rig.runner.outputs().unwrap().finish,
        Some(OnFinish::KeepOpen)
    );
}

#[test]
fn objective_time_stops_while_paused_or_loading_but_the_session_clock_runs() {
    let mut rig = Rig::new(SEQUENCE);
    rig.frame(1.);
    rig.frame(1.);
    assert!((rig.active_seconds() - 1.).abs() < 1e-9);
    rig.live = false;
    rig.frame(5.);
    rig.frame(5.);
    assert_eq!(rig.phase(), Phase::Paused);
    rig.loading = true;
    rig.frame(5.);
    rig.loading = false;
    rig.live = true;
    rig.frame(1.);
    rig.frame(2.);
    // 1 s before the pause, the pause frame folds its span (5 s, which elapsed while live was
    // last seen true), then 2 s after the resume.
    assert!(
        (rig.active_seconds() - 8.).abs() < 1e-9,
        "{}",
        rig.active_seconds()
    );
    let session = rig.runner.session().unwrap();
    assert!((session.session_elapsed(rig.now()).as_secs_f64() - 19.).abs() < 1e-9);
    let events: Vec<Event> = rig.events().into_iter().map(|e| e.0).collect();
    assert_eq!(
        events,
        [
            Event::Start,
            Event::Unlock,
            Event::Unlock,
            Event::Pause,
            Event::Resume
        ]
    );
}

#[test]
fn a_user_pause_stops_objective_time_until_resumed() {
    let mut rig = Rig::new(SEQUENCE);
    rig.frame(0.5);
    rig.runner.set_paused(true).unwrap();
    rig.frame(1.);
    rig.frame(10.);
    assert_eq!(rig.phase(), Phase::Paused);
    rig.runner.set_paused(false).unwrap();
    rig.frame(1.);
    rig.frame(1.);
    assert!(
        (rig.active_seconds() - 2.).abs() < 1e-9,
        "{}",
        rig.active_seconds()
    );
}

#[test]
fn start_modes_wait_for_gameplay_the_profile_warm_up_or_a_command() {
    let mut rig = Rig::new(SEQUENCE);
    rig.live = false;
    rig.frame(1.);
    assert_eq!(rig.phase(), Phase::Armed);
    rig.live = true;
    rig.frame(1.);
    assert_eq!(rig.phase(), Phase::Running);

    let warm = SEQUENCE.replace(
        r#""title": "Seq","#,
        r#""title": "Seq", "start_mode": "after_profile_warmup","#,
    );
    let mut rig = Rig::new(&warm);
    rig.profiling.stages_present = true;
    rig.frames(5, 0.016);
    assert_eq!(rig.phase(), Phase::Armed);
    rig.profiling.stages_recording = true;
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Running);
    // Without a profiler it starts with gameplay.
    let mut rig = Rig::new(&warm);
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Running);

    let manual = SEQUENCE.replace(
        r#""title": "Seq","#,
        r#""title": "Seq", "start_mode": "manual","#,
    );
    let mut rig = Rig::new(&manual);
    rig.frames(3, 0.016);
    assert_eq!(rig.phase(), Phase::Armed);
    rig.runner.start().unwrap();
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Running);
    assert!(rig.runner.start().is_err());
}

#[test]
fn counters_compare_against_the_baseline_taken_when_the_task_unlocks() {
    let mut rig = Rig::new(SEQUENCE);
    rig.counters.shots = 50;
    rig.frame(0.016);
    rig.counters.shots = 60;
    rig.flashlight = true;
    rig.frame(0.016);
    // `shoot` unlocked at 60 shots: the 60 before it do not count.
    rig.counters.shots = 62;
    rig.frame(0.016);
    assert_eq!(rig.state("shoot"), "active");
    rig.counters.shots = 63;
    rig.frame(0.016);
    assert_eq!(rig.state("shoot"), "completed");
}

#[test]
fn require_change_needs_a_toggle_but_a_level_check_accepts_the_current_state() {
    let plan = |change: bool| {
        format!(
            r#"{{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{{"id": "f", "title": "f",
            "condition": {{"flashlight": {{"on": true, "require_change": {change}}}}}}}]}}"#
        )
    };
    let mut rig = Rig::new(&plan(false));
    rig.flashlight = true;
    rig.frames(2, 0.016);
    assert_eq!(rig.state("f"), "completed");

    let mut rig = Rig::new(&plan(true));
    rig.flashlight = true;
    rig.frames(3, 0.016);
    assert_eq!(rig.state("f"), "active");
    rig.flashlight = false;
    rig.frame(0.016);
    assert_eq!(rig.state("f"), "active");
    rig.flashlight = true;
    rig.frame(0.016);
    assert_eq!(rig.state("f"), "completed");
}

#[test]
fn a_hold_counts_objective_time_while_its_condition_holds_and_resets_when_it_breaks() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "h", "title": "hold",
        "condition": {"hold": {"seconds": 5, "while":
          {"reach": {"pos": [0, 0, 0], "radius": 32, "yaw": 90, "angle_tol": 10}}}}}]}"#,
    );
    rig.yaw = 95.;
    rig.frame(0.016);
    rig.frames(3, 1.);
    rig.yaw = 120.;
    rig.frame(1.);
    assert_eq!(rig.state("h"), "active");
    rig.yaw = -265.;
    rig.frames(4, 1.);
    // A pause neither counts nor resets the hold. The frame that notices it folds its own
    // span (0.5 s here; one render frame in play), then nothing counts until the resume.
    rig.live = false;
    rig.frame(0.5);
    rig.frames(3, 10.);
    rig.live = true;
    rig.frame(0.5);
    assert_eq!(rig.state("h"), "active");
    let session = rig.runner.session().unwrap();
    let task = session.active_tasks(rig.now()).next().unwrap();
    let Progress::Held { seconds, of } = task.progress else {
        panic!("{:?}", task.progress)
    };
    assert!((seconds - 3.5).abs() < 1e-6 && of == 5., "{seconds}");
    rig.frame(1.);
    assert_eq!(rig.state("h"), "active");
    rig.frame(0.5);
    assert_eq!(rig.state("h"), "completed");
}

#[test]
fn a_missed_deadline_advances_by_default_and_stops_the_session_under_stop() {
    let plan = |policy: &str| {
        format!(
            r#"{{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [
            {{"id": "a", "title": "a", "deadline_s": 2, "on_timeout": "{policy}",
              "condition": {{"shots_fired": {{"count": 1}}}}}},
            {{"id": "b", "title": "b", "condition": {{"shots_fired": {{"count": 1}}}}}}]}}"#
        )
    };
    let mut rig = Rig::new(&plan("advance"));
    rig.frame(0.016);
    rig.live = false;
    rig.frames(2, 5.);
    assert_eq!(rig.state("a"), "active");
    rig.live = true;
    rig.frames(3, 1.);
    assert_eq!(rig.state("a"), "timed_out");
    assert_eq!(rig.active_ids(), ["b"]);

    let mut rig = Rig::new(&plan("stop"));
    rig.frames(4, 1.);
    assert_eq!(rig.phase(), Phase::Finished);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.finish_reason(), Some(FinishReason::Stopped));
    assert_eq!(rig.state("b"), "locked");
}

#[test]
fn fail_if_fails_a_task() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "a", "title": "a",
        "fail_if": {"weapon_equipped": {"class": "weapon_crowbar"}},
        "condition": {"shots_fired": {"count": 1}}}]}"#,
    );
    rig.frame(0.016);
    rig.weapon = "WEAPON_CROWBAR".into();
    rig.frame(0.016);
    assert_eq!(rig.state("a"), "failed");
    assert_eq!(rig.phase(), Phase::Finished);
}

#[test]
fn the_session_deadline_runs_on_wall_time_through_pauses() {
    let text = SEQUENCE.replace(
        r#""title": "Seq","#,
        r#""title": "Seq", "session_deadline_s": 10, "on_finish": "finish_trace","#,
    );
    let mut rig = Rig::new(&text);
    rig.frame(0.016);
    rig.live = false;
    rig.frames(2, 4.);
    assert_eq!(rig.phase(), Phase::Paused);
    rig.frame(4.);
    assert_eq!(rig.phase(), Phase::Finished);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.finish_reason(), Some(FinishReason::SessionTimeout));
    assert_eq!(
        rig.runner.outputs().unwrap().finish,
        Some(OnFinish::FinishTrace)
    );
}

#[test]
fn the_trace_budget_or_the_hosts_size_limit_ends_the_session() {
    let text = SEQUENCE.replace(
        r#""title": "Seq","#,
        r#""title": "Seq", "trace_budget_mb": 1,"#,
    );
    let mut rig = Rig::new(&text);
    let trace = |bytes: u64, finished: bool| TraceFacts {
        recording: !finished,
        finished,
        elapsed: Duration::from_secs(1),
        bytes: Some(bytes),
    };
    rig.profiling.trace = Some(trace(1000, false));
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Running);
    rig.profiling.trace = Some(trace(1024 * 1024, false));
    rig.frame(0.016);
    let reason = rig.runner.session().unwrap().finish_reason();
    assert_eq!(reason, Some(FinishReason::DiskLimit));

    let mut rig = Rig::new(SEQUENCE);
    rig.profiling.trace = Some(trace(10, false));
    rig.frame(0.016);
    rig.profiling.trace = Some(trace(10, true));
    rig.frame(0.016);
    let reason = rig.runner.session().unwrap().finish_reason();
    assert_eq!(reason, Some(FinishReason::DiskLimit));
}

const GROUPS: &str = r#"{"title": "Groups", "id":"draft_test","continue_on_failure":true,"sequence": [
    {"id": "warmup", "title": "Warm up", "parallel": [
        {"id": "light", "title": "light", "condition": {"flashlight": {"on": true}}},
        {"id": "smg", "title": "smg", "condition": {"weapon_equipped": {"class": "weapon_smg1"}}},
        {"id": "bonus", "title": "bonus", "optional": true, "condition": {"gibs_created": {"count": 1}}}]},
    {"id": "frag", "title": "frag", "condition": {"projectile_spawned": {"count": 1, "kind": "grenade"}}}
]}"#;

#[test]
fn a_parallel_group_unlocks_the_next_step_once_its_required_tasks_close() {
    let mut rig = Rig::new(GROUPS);
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["light", "smg", "bonus"]);
    rig.weapon = "weapon_smg1".into();
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["light", "bonus"]);
    rig.flashlight = true;
    rig.frame(0.016);
    // Both required tasks completed: the optional one is dropped and the frag unlocks.
    assert_eq!(rig.state("bonus"), "dropped");
    assert_eq!(rig.active_ids(), ["frag"]);
    assert_eq!(
        rig.runner.session().unwrap().status_lines(rig.now()),
        [
            "objectives: Groups · running · 2/4 done · 0:00",
            "1. warmup (group) — Warm up: done",
            "     - light — light: done (00:00:00)",
            "     - smg — smg: done (00:00:00)",
            "     - bonus — bonus (optional): dropped (0/1, 00:00:00)",
            "2. frag — frag: in progress (00:00:00)",
        ]
    );
    let report = rig.runner.session().unwrap().report(rig.now());
    assert_eq!(report["groups"][0]["state"], "completed");
    rig.counters.player_launches[0] = 1;
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Finished);
    let header = rig.runner.session().unwrap().header(rig.now());
    assert_eq!(
        (header.completed, header.closed, header.total),
        (3, 4, 4),
        "the dropped optional task is closed but not done"
    );
}

#[test]
fn min_completed_closes_a_group_early_and_an_unmet_rule_is_incomplete() {
    let text = GROUPS.replace(
        r#""title": "Warm up","#,
        r#""title": "Warm up", "min_completed": 2,"#,
    );
    let mut rig = Rig::new(&text);
    rig.frame(0.016);
    rig.counters.gibs = 1;
    rig.weapon = "weapon_smg1".into();
    rig.frame(0.016);
    assert_eq!(rig.state("light"), "dropped");
    assert_eq!(rig.active_ids(), ["frag"]);

    let mut rig = Rig::new(GROUPS);
    rig.frame(0.016);
    rig.runner.skip(Some("light"), rig.stamp()).unwrap();
    rig.weapon = "weapon_smg1".into();
    rig.frame(0.016);
    let report = rig.runner.session().unwrap().report(rig.now());
    assert_eq!(report["groups"][0]["state"], "incomplete");
    assert_eq!(rig.active_ids(), ["frag"]);
}

#[test]
fn closing_a_sequential_group_also_closes_pending_tasks_without_running_their_hooks() {
    let plan = r#"{"title":"Sequence","id":"draft_test","continue_on_failure":true,"sequence":[
        {"id":"group", "title":"group","deadline_s":1,"sequence":[
            {"id":"first","title":"First","condition":{"hold":{"seconds":5}}},
            {"id":"second","title":"Second","condition":{"hold":{"seconds":5}},
             "on_start":["started"],"on_timed_out":["timed out"]}
        ]}
    ]}"#;
    for skip in [true, false] {
        let mut rig = Rig::new(plan);
        rig.frame(0.1);
        assert_eq!(rig.state("first"), "active");
        assert_eq!(rig.state("second"), "locked");
        if skip {
            assert_eq!(rig.runner.skip(Some("group"), rig.stamp()).unwrap(), 1);
        }
        rig.frame(1.1);
        assert_eq!(
            rig.state("second"),
            if skip { "skipped" } else { "timed_out" }
        );
        assert!(rig.runner.outputs().unwrap().commands.is_empty());
        assert_eq!(rig.runner.phase(), Phase::Finished);
    }
}

#[test]
fn a_group_deadline_times_out_its_open_tasks() {
    let text = GROUPS.replace(
        r#""title": "Warm up","#,
        r#""title": "Warm up", "deadline_s": 3,"#,
    );
    let mut rig = Rig::new(&text);
    rig.frame(0.016);
    rig.frames(4, 1.);
    assert_eq!(rig.state("light"), "timed_out");
    assert_eq!(rig.state("bonus"), "timed_out");
    let report = rig.runner.session().unwrap().report(rig.now());
    assert_eq!(report["groups"][0]["state"], "timed_out");
    assert_eq!(rig.active_ids(), ["frag"]);
}

#[test]
fn nested_groups_keep_steps_and_run_order() {
    let text = r#"{"title":"Nested","id":"draft_test","continue_on_failure":true,"sequence":[
      {"id":"stage", "title":"stage","on_start":["stage start"],"sequence":[
        {"id":"parallel", "title":"parallel","on_start":["parallel start"],"on_complete":["parallel done"],"parallel":[
          {"id":"light","title":"Light","condition":{"flashlight":{"on":true}}},
          {"id":"inner", "title":"inner","parallel":[
            {"id":"shot","title":"Shot","condition":{"shots_fired":{"count":1}}}
          ]}
        ]},
        {"id":"last","title":"Last","on_start":["last start"],"condition":{"shots_fired":{"count":1}}}
      ]},
      {"id":"next","title":"Next","condition":{"hold":{"seconds":1}}}
    ]}"#;
    let plan = Plan::parse(text).unwrap();
    assert_eq!(
        plan,
        Plan::parse(&serde_json::to_string(&plan).unwrap()).unwrap()
    );
    let mut rig = Rig::new(text);
    rig.frame(0.);
    assert_eq!(rig.active_ids(), ["light", "shot"]);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.header(rig.now()).steps, 2);
    assert_eq!(session.step_row(1).unwrap().total, 3);
    assert!(
        session
            .status_lines(rig.now())
            .iter()
            .any(|line| line.starts_with("       - inner (group)"))
    );
    rig.flashlight = true;
    rig.counters.shots = 1;
    rig.frame(0.1);
    assert_eq!(rig.active_ids(), ["last"]);
    assert_eq!(
        rig.runner.outputs().unwrap().commands,
        [
            "stage start",
            "parallel start",
            "parallel done",
            "last start"
        ]
    );
    let report = rig.runner.session().unwrap().report(rig.now());
    assert_eq!(report["groups"][2]["group"], "parallel");
    assert_eq!(report["tasks"][1]["group"], "inner");
    rig.frame(0.1);
    assert_eq!(
        rig.active_ids(),
        ["last"],
        "its shot baseline is independent"
    );
    rig.counters.shots = 2;
    rig.frame(0.1);
    assert_eq!(rig.active_ids(), ["next"]);
}

#[test]
fn nested_plan_validation_checks_depth_ids_and_dependencies() {
    let mut root = serde_json::json!({
        "id": "leaf", "title": "Leaf", "condition": {"hold": {"seconds": 1}}
    });
    for level in 0..16 {
        root = serde_json::json!({"id": format!("group_{level}"), "title":"Group", "parallel": [root]});
    }
    let parse = |root: &serde_json::Value| {
        Plan::parse(&serde_json::json!({"title":"Nested", "id":"draft_test","continue_on_failure":true,"sequence":[root]}).to_string())
    };
    assert!(parse(&root).is_ok());
    let deeper = serde_json::json!({"id":"too_deep", "title":"too_deep", "parallel":[root]});
    assert!(parse(&deeper).unwrap_err().contains("group levels"));
    root["parallel"][0]["id"] = "GROUP_15".into();
    assert!(parse(&root).unwrap_err().contains("duplicate id"));
    root["parallel"][0]["after"] = serde_json::json!([]);
    assert!(parse(&root).unwrap_err().contains("unknown field"));
}

#[test]
fn nested_group_skip_and_ancestor_timeout_close_the_subtree() {
    let text = r#"{"title":"Nested","id":"draft_test","continue_on_failure":true,"sequence":[
      {"id":"stage", "title":"stage","deadline_s":5,"parallel":[
        {"id":"inner", "title":"inner","on_timed_out":["inner timeout"],"sequence":[
          {"id":"first","title":"First","deadline_s":30,"condition":{"hold":{"seconds":20}}},
          {"id":"pending", "title":"pending","on_start":["pending start"],"on_timed_out":["pending timeout"],
           "parallel":[{"id":"second","title":"Second","condition":{"hold":{"seconds":1}}}]}
        ]}
      ]}
    ]}"#;
    for skip in [true, false] {
        let mut rig = Rig::new(text);
        rig.frame(0.);
        let row = rig
            .runner
            .session()
            .unwrap()
            .active_tasks(rig.now())
            .next()
            .unwrap();
        assert_eq!(row.remaining, Some(Duration::from_secs(5)));
        if skip {
            assert_eq!(rig.runner.skip(Some("inner"), rig.stamp()).unwrap(), 1);
        }
        rig.frame(5.);
        let report = rig.runner.session().unwrap().report(rig.now());
        let expected = if skip { "skipped" } else { "timed_out" };
        assert_eq!(rig.state("first"), expected);
        assert_eq!(rig.state("second"), expected);
        assert_eq!(report["groups"][2]["state"], expected);
        assert_eq!(
            rig.runner.outputs().unwrap().commands,
            if skip { vec![] } else { vec!["inner timeout"] }
        );
    }
}

#[test]
fn a_nested_optional_group_drops_as_one_child() {
    let text = r#"{"title":"Nested","id":"draft_test","continue_on_failure":true,"sequence":[
      {"id":"stage", "title":"stage","min_completed":1,"parallel":[
        {"id":"bonus", "title":"bonus","optional":true,"parallel":[
          {"id":"slow","title":"Slow","condition":{"hold":{"seconds":20}}}
        ]},
        {"id":"light","title":"Light","condition":{"flashlight":{"on":true}}}
      ]}
    ]}"#;
    let mut rig = Rig::new(text);
    rig.frame(0.);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.step_tasks(1, rig.now(), true).count(), 1);
    rig.flashlight = true;
    rig.frame(0.1);
    let session = rig.runner.session().unwrap();
    assert_eq!(
        session.header(rig.now()).outcome,
        Some(super::runner::Outcome::Completed)
    );
    assert_eq!(session.report(rig.now())["groups"][1]["state"], "dropped");
    assert_eq!(rig.state("slow"), "dropped");
}

#[test]
fn a_graph_runs_independent_branches_in_parallel() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [
        {"id":"batch","title":"Batch","parallel":[
            {"id": "a", "title": "a", "condition": {"shots_fired": {"count": 1}}},
            {"id": "b", "title": "b", "condition": {"gibs_created": {"count": 1}}}
        ]},
        {"id": "c", "title": "c", "condition": {"launch_impact": {"count": 1}}}]}"#,
    );
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["a", "b"]);
    rig.counters.shots = 1;
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["b"]);
    rig.counters.gibs = 1;
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["c"]);
}

#[test]
fn combinators_compose_predicates() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "a", "title": "a", "condition": {"all": [
        {"any": [{"shots_fired": {"count": 1}}, {"gibs_created": {"count": 1}}]},
        {"not": {"flashlight": {"on": true}}}]}}]}"#,
    );
    rig.flashlight = true;
    rig.counters.gibs = 1;
    rig.frame(0.016);
    rig.counters.gibs = 2;
    rig.frame(0.016);
    assert_eq!(rig.state("a"), "active");
    rig.flashlight = false;
    rig.frame(0.016);
    assert_eq!(rig.state("a"), "completed");
}

#[test]
fn spawned_entities_and_moved_entities_compare_with_the_unlock_state() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [
        {"id": "z", "title": "z", "condition": {"entity_spawned": {"count": 2, "classname": "npc_zombie"}}},
        {"id": "door", "title": "door", "condition": {"entity_moved": {"targetname": "door", "min_angle": 30}}},
        {"id": "lift", "title": "lift", "condition": {"entity_moved": {"entity": 7, "min_dist": 16}}}]}"#,
    );
    rig.spawned.push("npc_zombie".into());
    let pose = Pose {
        origin: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };
    rig.poses.poses.insert("door".into(), pose);
    rig.poses.poses.insert("7".into(), pose);
    rig.frame(0.016);
    rig.spawned
        .extend(["npc_citizen".into(), "NPC_Zombie".into()]);
    rig.frame(0.016);
    assert_eq!(rig.state("z"), "active");
    rig.spawned.push("npc_zombie".into());
    rig.frame(0.016);
    assert_eq!(rig.state("z"), "completed");
    rig.frame(0.016);
    rig.poses.poses.get_mut("door").unwrap().rotation = Quat::from_rotation_z(20f32.to_radians());
    rig.frame(0.016);
    assert_eq!(rig.state("door"), "active");
    rig.poses.poses.get_mut("door").unwrap().rotation = Quat::from_rotation_z(35f32.to_radians());
    rig.frame(0.016);
    assert_eq!(rig.state("door"), "completed");
    rig.frame(0.016);
    rig.poses.poses.get_mut("7").unwrap().origin = Vec3::new(0., 0., 20.);
    rig.frame(0.016);
    assert_eq!(rig.state("lift"), "completed");
}

#[test]
fn skip_closes_every_active_task_one_task_or_a_group() {
    let mut rig = Rig::new(GROUPS);
    assert!(rig.runner.skip(None, rig.stamp()).is_err());
    rig.frame(0.016);
    assert!(rig.runner.skip(Some("frag"), rig.stamp()).is_err());
    assert_eq!(rig.runner.skip(Some("WARMUP"), rig.stamp()), Ok(3));
    rig.frame(0.016);
    let report = rig.runner.session().unwrap().report(rig.now());
    assert_eq!(report["groups"][0]["state"], "skipped");
    assert_eq!(rig.active_ids(), ["frag"]);
    assert_eq!(rig.runner.skip(None, rig.stamp()), Ok(1));
    rig.frame(0.016);
    assert_eq!(rig.phase(), Phase::Finished);
}

#[test]
fn stop_clear_and_restart_follow_the_lifecycle() {
    let mut rig = Rig::new(SEQUENCE);
    rig.frame(0.016);
    rig.runner.stop(rig.stamp()).unwrap();
    assert_eq!(rig.phase(), Phase::Finished);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.finish_reason(), Some(FinishReason::Manual));
    assert!(rig.runner.stop(rig.stamp()).is_err());
    rig.runner.start().unwrap();
    assert_eq!(rig.phase(), Phase::Armed);
    rig.frame(0.016);
    assert_eq!(rig.active_ids(), ["light"]);
    rig.runner.clear();
    assert_eq!(rig.phase(), Phase::Idle);
    assert!(rig.runner.start().is_err());
}

#[test]
fn every_transition_is_stamped_with_the_report_join_keys() {
    let mut rig = Rig::new(SEQUENCE);
    rig.profiling.stage_sample = Some(42);
    rig.frame(0.5);
    rig.flashlight = true;
    rig.frame(0.5);
    let report = rig.runner.session().unwrap().report(rig.now());
    let entries = report["timeline"]["entries"].as_array().unwrap();
    let complete = entries.iter().find(|e| e["event"] == "complete").unwrap();
    assert_eq!(complete["id"], "light");
    assert_eq!(complete["frame"], 2);
    assert_eq!(complete["stage_sample"], 42);
    assert_eq!(complete["unix_seconds"], 1_000_001.);
    assert_eq!(complete["session_s"], 0.5);
    assert_eq!(complete["active_s"], 0.5);
    assert_eq!(
        rig.events(),
        [
            (Event::Start, None),
            (Event::Unlock, Some("draft_test".into())),
            (Event::Unlock, Some("light".into())),
            (Event::Complete, Some("light".into())),
            (Event::Unlock, Some("shoot".into())),
        ]
    );
    let tasks = report["tasks"].as_array().unwrap();
    assert_eq!(tasks[0]["open_s"], 0.5);
    assert_eq!(tasks[1]["state"], "active");
}

#[test]
fn on_start_and_on_complete_commands_are_handed_to_the_host() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "a", "title": "a", "on_start": ["impulse 101"],
        "on_complete": ["echo done", "noclip"], "condition": {"shots_fired": {"count": 1}}}]}"#,
    );
    rig.frame(0.016);
    let outputs = rig.runner.outputs().unwrap();
    assert_eq!(outputs.commands, ["impulse 101"]);
    outputs.commands.clear();
    rig.counters.shots = 1;
    rig.frame(0.016);
    let outputs = rig.runner.outputs().unwrap();
    assert_eq!(outputs.commands, ["echo done", "noclip"]);
    assert!(
        outputs
            .log
            .iter()
            .any(|l| l.contains("finished \"t\" (completed)"))
    );
}

#[test]
fn counter_folding_survives_map_loads_that_reset_raw_counters() {
    let mut fold = CounterFold::default();
    let raw = |shots, gibs| RawCounters {
        shots,
        gibs,
        ..RawCounters::default()
    };
    fold.fold(raw(10, 3));
    assert_eq!(fold.totals.shots, 0);
    fold.fold(raw(15, 5));
    fold.fold(raw(2, 1));
    fold.fold(raw(4, 1));
    assert_eq!((fold.totals.shots, fold.totals.gibs), (5 + 2 + 2, 2 + 1));
    fold.add_player_launches([1, 0, 2, 0]);
    assert_eq!(fold.totals.player_launches, [1, 0, 2, 0]);
}

#[test]
fn objectives_parses_each_operation() {
    let words = |line: &str| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(
        parse(&words("load plans/a.json")),
        Some(Command::Load("plans/a.json".into()))
    );
    assert_eq!(parse(&words("SKIP")), Some(Command::Skip(None)));
    assert_eq!(
        parse(&words("skip door")),
        Some(Command::Skip(Some("door".into())))
    );
    assert_eq!(
        parse(&words("push {'title': 'x'}")),
        Some(Command::Push(r#"{"title": "x"}"#.into()))
    );
    for op in ["start", "pause", "resume", "stop", "clear", "status"] {
        assert!(parse(&words(op)).is_some(), "{op}");
    }
    assert_eq!(parse(&words("load")), None);
    assert_eq!(parse(&words("start now")), None);
    assert_eq!(parse(&[]), None);
}

#[test]
fn the_card_text_shows_the_header_capture_budget_and_progress() {
    let words = hud_text::Words::resolve(|token| {
        hud_text::PLACEHOLDERS
            .iter()
            .find(|(t, _)| *t == &token[1..])
            .unwrap()
            .1
            .to_owned()
    });
    let mut rig = Rig::new(&SEQUENCE.replace(
        r#""title": "Seq","#,
        r#""title": "Seq", "session_deadline_s": 60,"#,
    ));
    let mut out = String::new();
    let header = rig.runner.session().unwrap().header(rig.now());
    hud_text::header(&mut out, &words, &header);
    assert_eq!(out, "Step 1 of 2 · waiting for gameplay");
    assert_eq!(hud_text::title(&words, "Seq"), "Seq");
    assert_eq!(
        hud_text::title(&words, " "),
        "Objectives",
        "an untitled plan"
    );
    rig.frame(0.);
    rig.frame(52.);
    let header = rig.runner.session().unwrap().header(rig.now());
    let urgency = hud_text::header(&mut out, &words, &header);
    assert_eq!(out, "Step 1 of 2 · 0:52 / 1:00");
    assert_eq!(urgency, hud_text::Urgency::Warning);
    rig.runner.set_paused(true).unwrap();
    rig.frame(6.);
    let header = rig.runner.session().unwrap().header(rig.now());
    assert_eq!(
        hud_text::header(&mut out, &words, &header),
        hud_text::Urgency::Critical
    );
    assert_eq!(out, "Step 1 of 2 · 0:58 / 1:00 · Paused");

    let profiling = Profiling {
        trace: Some(TraceFacts {
            recording: true,
            finished: false,
            elapsed: Duration::from_secs(24),
            bytes: Some(410 * 1024 * 1024),
        }),
        ..Profiling::default()
    };
    hud_text::recording(
        &mut out,
        &words,
        &profiling,
        Some(Duration::from_secs(60)),
        Some(2048.),
    );
    assert_eq!(out, "REC 0:24 / 1:00 · 410 MB / 2048 MB");
    let stages = Profiling {
        stages_present: true,
        stages_recording: true,
        stage_elapsed: Duration::from_secs(5),
        stage_sample: Some(600),
        trace: None,
    };
    hud_text::recording(&mut out, &words, &stages, None, None);
    assert_eq!(out, "REC 0:05 · 600 samples");
    hud_text::recording(&mut out, &words, &Profiling::default(), None, None);
    assert!(out.is_empty());

    hud_text::progress(
        &mut out,
        Progress::Distance {
            units: 343.4,
            radius: 0.,
        },
        None,
    );
    assert_eq!(out, "340 u");
    hud_text::progress(
        &mut out,
        Progress::Held {
            seconds: 3.24,
            of: 5.,
        },
        Some(Duration::from_secs(12)),
    );
    assert_eq!(out, "3.2 / 5.0 s · 0:12");
    hud_text::progress(&mut out, Progress::Count { done: 5, of: 3 }, None);
    assert_eq!(out, "3 / 3");
}

#[test]
fn card_rows_stack_and_center_their_labels() {
    use glam::vec2;
    let rows = [
        (vec![vec2(40., 10.), vec2(20., 14.)], 0.),
        (vec![vec2(30., 10.)], 6.),
        (vec![vec2(30., 10.)], 0.),
    ];
    let mut origins = vec![vec![], vec![], vec![vec2(1., 1.)]];
    let size = hud_text::layout(
        rows.iter().map(|(sizes, gap)| (sizes.as_slice(), *gap)),
        vec2(8., 6.),
        4.,
        &mut origins,
    );
    assert_eq!(
        origins,
        [
            vec![vec2(8., 8.), vec2(48., 6.)],
            vec![vec2(8., 30.)],
            vec![vec2(8., 44.)],
        ]
    );
    assert_eq!(size, vec2(76., 60.));
}

#[test]
fn kills_condition_filters_by_weapon_and_classname_since_unlock() {
    let plan = r#"{
        "title": "Revolver",
        "id":"draft_test","continue_on_failure":true,"sequence": [
            {"id": "gate", "title": "Start", "condition": {"flashlight": {"on": true}}},
            {"id": "revolver", "title": "Kill 2 manhacks with .357", "condition": {"kills": {"count": 2, "classname": "npc_manhack", "weapon": "weapon_357"}}}
        ]
    }"#;
    let mut rig = Rig::new(plan);
    rig.kills.push(("weapon_357".into(), "npc_manhack".into()));
    rig.frame(0.1);
    rig.flashlight = true;
    rig.frame(0.1);
    assert_eq!(rig.runner.phase(), Phase::Running);

    rig.kills
        .push(("weapon_crowbar".into(), "npc_manhack".into()));
    rig.kills.push(("weapon_357".into(), "npc_zombie".into()));
    rig.kills.push(("weapon_357".into(), "npc_manhack".into()));
    rig.frame(0.1);
    assert_eq!(rig.state("revolver"), "active");
    assert_eq!(rig.runner.phase(), Phase::Running);

    rig.kills.push(("weapon_357".into(), "npc_manhack".into()));
    rig.frame(0.1);
    assert_eq!(rig.state("revolver"), "completed");
    assert_eq!(rig.runner.phase(), Phase::Finished);
    assert_eq!(
        rig.runner.session().unwrap().finish_reason(),
        Some(FinishReason::Completed)
    );
}

#[test]
fn entities_alive_fail_if_waits_for_seen_and_fails_when_zero_remain() {
    let plan = r#"{
        "title": "Manhacks",
        "id":"draft_test","continue_on_failure":true,"sequence": [{
            "id": "revolver",
            "title": "Kill 5 manhacks with .357",
            "condition": {"kills": {"count": 5, "classname": "npc_manhack", "weapon": "weapon_357"}},
            "fail_if": {"entities_alive": {"classname": "npc_manhack", "max": 0, "require_seen": true}},
            "on_fail": "stop"
        }]
    }"#;
    let mut rig = Rig::new(plan);
    // Still 0 alive while async spawns have not landed: must not fail prematurely.
    rig.frame(0.1);
    rig.frame(0.1);
    assert_eq!(rig.runner.phase(), Phase::Running);

    // 10 manhacks spawn, then 3 die to .357 and 7 die to crowbar/NPCs -> 0 left alive.
    rig.poses.alive.insert("npc_manhack".into(), 10);
    rig.frame(0.1);
    assert_eq!(rig.runner.phase(), Phase::Running);

    for _ in 0..3 {
        rig.kills.push(("weapon_357".into(), "npc_manhack".into()));
    }
    rig.poses.alive.insert("npc_manhack".into(), 0);
    rig.frame(0.1);
    assert_eq!(rig.runner.phase(), Phase::Finished);
    let session = rig.runner.session().unwrap();
    assert_eq!(session.finish_reason(), Some(FinishReason::Stopped));
    assert_eq!(
        session.header(rig.now()).completed,
        0,
        "failed task is not completed"
    );
    assert!(
        session
            .status_lines(rig.now())
            .iter()
            .any(|l| l.contains("revolver") && l.contains(": failed"))
    );
}

#[test]
fn kills_met_wins_when_final_required_kill_clears_last_target() {
    let plan = r#"{
        "title": "Manhacks",
        "id":"draft_test","continue_on_failure":true,"sequence": [{
            "id": "revolver",
            "title": "Kill 5 manhacks with .357",
            "condition": {"kills": {"count": 5, "classname": "npc_manhack", "weapon": "weapon_357"}},
            "fail_if": {"entities_alive": {"classname": "npc_manhack", "max": 0, "require_seen": true}},
            "on_fail": "stop"
        }]
    }"#;
    let mut rig = Rig::new(plan);
    rig.poses.alive.insert("npc_manhack".into(), 5);
    rig.frame(0.1);
    for _ in 0..5 {
        rig.kills.push(("weapon_357".into(), "npc_manhack".into()));
    }
    rig.poses.alive.insert("npc_manhack".into(), 0);
    rig.frame(0.1);
    assert_eq!(rig.runner.phase(), Phase::Finished);
    assert_eq!(
        rig.runner.session().unwrap().finish_reason(),
        Some(FinishReason::Completed)
    );
}

#[test]
fn deliver_needs_a_carried_remain_let_go_inside_the_box() {
    let plan = r#"{
        "title": "Trash",
        "id":"draft_test","continue_on_failure":true,"sequence": [{
            "id": "trash",
            "title": "Throw a manhack gib in the trash",
            "condition": {"deliver": {"parent_classname": "npc_manhack",
                                      "mins": [0, 0, 0], "maxs": [10, 10, 10]}}
        }]
    }"#;
    let mut rig = Rig::new(plan);
    let inside = Vec3::new(5., 5., 5.);
    // Already lying inside but never carried, or another class's gib carried in: not met.
    rig.poses.remains = vec![
        (7, "npc_manhack", inside, false),
        (8, "npc_cscanner", inside, false),
    ];
    rig.frame(0.1);
    rig.poses.remains[1].3 = true;
    rig.frame(0.1);
    rig.poses.remains[1].3 = false;
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "active");
    // Held inside does not count; carried, then let go inside does.
    rig.poses.remains = vec![(9, "npc_manhack", Vec3::new(50., 0., 0.), true)];
    rig.frame(0.1);
    rig.poses.remains[0].2 = inside;
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "active");
    rig.poses.remains[0].3 = false;
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "completed");
}

#[test]
fn deliver_rejects_an_inverted_or_unnamed_box() {
    for condition in [
        r#"{"deliver": {"parent_classname": "npc_manhack", "mins": [1, 0, 0], "maxs": [0, 1, 1]}}"#,
        r#"{"deliver": {"parent_classname": " ", "mins": [0, 0, 0], "maxs": [1, 1, 1]}}"#,
    ] {
        let plan = format!(
            r#"{{"title": "T", "id":"draft_test","continue_on_failure":true,"sequence": [{{"id": "a", "title": "a", "condition": {condition}}}]}}"#
        );
        assert!(Plan::parse(&plan).is_err(), "{condition}");
    }
}

#[test]
fn each_outcome_runs_its_own_lines() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [
            {"id": "g", "title": "g", "on_failed": ["echo group failed"],
             "on_complete": ["echo group done"], "parallel": [
                {"id": "fast", "title": "fast", "deadline_s": 1, "on_timed_out": ["echo slow"],
                 "on_complete": ["echo quick"], "condition": {"shots_fired": {"count": 5}}},
                {"id": "kill", "title": "kill", "on_complete": ["echo killed"],
                 "on_failed": ["echo lost"], "condition": {"kills": {"count": 1}},
                 "fail_if": {"entities_alive": {"max": 0, "require_seen": true}}},
                {"id": "bonus", "title": "bonus", "optional": true, "on_dropped": ["mh_wave3"],
                 "condition": {"shots_fired": {"count": 99}}}]}]}"#,
    );
    rig.poses.alive.insert("npc_manhack".into(), 3);
    rig.frame(0.016);
    rig.runner.outputs().unwrap().commands.clear();
    // The deadline passes, then the targets die without a kill: both fail, the optional task is
    // dropped as the group closes, and the group reports its failure.
    rig.frame(1.1);
    rig.poses.alive.insert("npc_manhack".into(), 0);
    rig.frame(0.016);
    let commands = rig.runner.outputs().unwrap().commands.clone();
    assert_eq!(
        commands,
        ["echo slow", "echo lost", "mh_wave3", "echo group failed"]
    );
}

#[test]
fn entities_alive_can_follow_one_named_entity() {
    let mut rig = Rig::new(
        r#"{"title": "Boss", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "boss", "title": "Let the rebels finish it",
            "condition": {"entities_alive": {"classname": "npc_manhack", "targetname": "mh_boss",
                                             "max": 0, "require_seen": true}}}]}"#,
    );
    // Other manhacks stay alive throughout; only the named one counts.
    rig.poses.alive.insert("npc_manhack".into(), 5);
    rig.poses.alive.insert("mh_boss".into(), 1);
    rig.frame(0.1);
    assert_eq!(rig.state("boss"), "active");
    rig.poses.alive.insert("mh_boss".into(), 0);
    rig.frame(0.1);
    assert_eq!(rig.state("boss"), "completed");
}

#[test]
fn deliver_counts_distinct_remains_and_each_only_once() {
    let mut rig = Rig::new(
        r#"{"title": "Trash", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "trash", "title": "Three gibs",
            "condition": {"deliver": {"parent_classname": "npc_manhack", "count": 3,
                                      "mins": [0, 0, 0], "maxs": [10, 10, 10]}}}]}"#,
    );
    let (inside, outside) = (Vec3::new(5., 5., 5.), Vec3::new(50., 0., 0.));
    // Each gib is carried, then let go inside; one gib delivered twice still counts once.
    for id in [1, 2, 1] {
        rig.poses.remains.retain(|r| r.0 != id);
        rig.poses.remains.push((id, "npc_manhack", outside, true));
        rig.frame(0.1);
        let gib = rig.poses.remains.iter_mut().find(|r| r.0 == id).unwrap();
        (gib.2, gib.3) = (inside, false);
        rig.frame(0.1);
    }
    assert_eq!(rig.state("trash"), "active");
    rig.poses.remains.push((3, "npc_manhack", outside, true));
    rig.frame(0.1);
    rig.poses.remains.last_mut().unwrap().2 = inside;
    rig.poses.remains.last_mut().unwrap().3 = false;
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "completed");
}

#[test]
fn delivery_shortfall_counts_held_and_credited_gibs_once() {
    for finish_delivery in [false, true] {
        let mut rig = Rig::new(
            r#"{"title":"Trash","id":"draft_test","continue_on_failure":true,"sequence":[{"id":"trash","title":"Two gibs",
                "fail_if":"delivery_shortfall",
                "condition":{"deliver":{"parent_classname":"npc_manhack","count":2,
                                        "mins":[0,0,0],"maxs":[10,10,10]}}}]}"#,
        );
        let inside = Vec3::splat(5.);
        rig.poses.remains = vec![
            (1, "npc_manhack", inside, true),
            (2, "npc_manhack", inside, false),
            (3, "npc_cscanner", inside, false),
        ];
        rig.frame(0.1);
        rig.frame(0.1);
        rig.poses.remains[0].3 = false;
        rig.frame(0.1);
        rig.poses.remains.remove(0);
        rig.frame(121.);
        assert_eq!(rig.state("trash"), "active");
        rig.poses.remains[0].3 = true;
        rig.frame(0.1);
        assert_eq!(rig.state("trash"), "active");
        if finish_delivery {
            rig.poses.remains[0].3 = false;
        } else {
            rig.poses.remains.remove(0);
        }
        rig.frame(0.1);
        assert_eq!(
            rig.state("trash"),
            if finish_delivery {
                "completed"
            } else {
                "failed"
            }
        );
    }
}

#[test]
fn delivery_fails_if_a_live_credited_gib_is_the_only_one_left() {
    let mut rig = Rig::new(
        r#"{"title":"Trash","id":"draft_test","continue_on_failure":true,"sequence":[{"id":"trash","title":"Two gibs",
            "fail_if":"delivery_shortfall","on_failed":["restart"],
            "condition":{"deliver":{"parent_classname":"npc_manhack","count":2,
                                    "mins":[0,0,0],"maxs":[10,10,10]}}}]}"#,
    );
    rig.poses.remains = vec![
        (1, "npc_manhack", Vec3::splat(5.), true),
        (2, "npc_manhack", Vec3::ZERO, false),
    ];
    rig.frame(0.1);
    rig.frame(0.1);
    rig.poses.remains[0].3 = false;
    rig.frame(0.1);
    rig.poses.remains.pop();
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "failed");
    assert_eq!(rig.runner.outputs().unwrap().commands, ["restart"]);
}

#[test]
fn delivery_shortfall_waits_for_any_living_manhack() {
    let mut rig = Rig::new(
        r#"{"title":"Trash","id":"draft_test","continue_on_failure":true,"sequence":[{"id":"trash","title":"Two gibs",
            "condition":{"deliver":{"parent_classname":"npc_manhack","count":2,
                                    "mins":[0,0,0],"maxs":[10,10,10]}},
            "fail_if":{"all":["delivery_shortfall",
                {"entities_alive":{"classname":"npc_manhack","max":0,"require_seen":true}}]}}]}"#,
    );
    rig.frame(0.1);
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "active");
    rig.poses.alive.insert("npc_manhack".into(), 3);
    rig.frame(0.1);
    rig.poses.alive.insert("npc_manhack".into(), 1);
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "active");
    rig.poses.alive.insert("npc_manhack".into(), 0);
    rig.poses.remains = vec![
        (1, "npc_manhack", Vec3::ZERO, false),
        (2, "npc_manhack", Vec3::ZERO, false),
    ];
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "active");
    rig.poses.remains.pop();
    rig.frame(0.1);
    assert_eq!(rig.state("trash"), "failed");
}

fn manhack_trilogy() -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    std::fs::read_to_string(root.join("cfg/manhack_trilogy.json")).unwrap()
}

fn report_case(rig: &Rig, id: &str) -> serde_json::Value {
    let report = rig.runner.session().unwrap().report(rig.now());
    let task = report["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == id);
    task.unwrap()["case"].clone()
}

#[test]
fn the_boss_is_lured_first_then_defeated_by_the_first_matching_way() {
    let plan = manhack_trilogy();
    for (killer, weapon, case) in [
        // The crowbar kill also satisfies "any other way"; the crowbar case is listed first.
        ("!player", "weapon_crowbar", "crowbar"),
        ("!player", "weapon_357", "other"),
        // A rebel's kill also satisfies "any other way"; the rebels case is listed first.
        ("mh_squad2", "", "rebels"),
    ] {
        let mut rig = Rig::new(&plan);
        rig.frame(0.1);
        rig.runner.skip(Some("courtyard"), rig.stamp()).unwrap();
        rig.frame(0.1);
        rig.runner.skip(Some("trash"), rig.stamp()).unwrap();
        rig.frame(0.1);
        rig.poses.alive.insert("mh_boss".into(), 1);
        rig.frame(0.1);
        assert_eq!(rig.state("lure"), "active");
        assert_eq!(rig.state("defeat"), "locked", "the lure comes first");
        rig.eye = Vec3::new(-3280., -2048., 128.);
        rig.frame(0.1);
        assert_eq!(rig.state("lure"), "completed");
        assert_eq!(rig.state("defeat"), "active");
        rig.poses.alive.insert("mh_boss".into(), 0);
        rig.poses.boss_killer = Some(killer);
        if !weapon.is_empty() {
            rig.kills.push((weapon.into(), "npc_manhack".into()));
        }
        rig.frame(0.1);
        assert_eq!(rig.state("defeat"), "completed");
        assert_eq!(report_case(&rig, "defeat"), case);
        let commands = &rig.runner.outputs().unwrap().commands;
        let personal = commands.iter().any(|c| c.contains("Personally finished"));
        assert_eq!(personal, case == "crowbar", "{commands:?}");
        assert!(
            commands.contains(&"ent_create player_weaponstrip".to_owned())
                && commands.contains(&"ent_fire player_weaponstrip StripWeaponsAndSuit".to_owned())
                && commands.contains(&"global_set gordon_invulnerable 1".to_owned()),
            "{commands:?}"
        );
        assert_eq!(rig.runner.phase(), Phase::Finished);
    }
    let parsed = Plan::parse(&plan).unwrap();
    assert_eq!(parsed.root.id(), "manhack_trilogy");
    assert_eq!(parsed.map(), Some("d1_trainstation_02"));
    let mut setup = Rig::new(&plan);
    setup.frame(0.1);
    let start_commands = &setup.runner.outputs().unwrap().commands;
    assert_eq!(
        start_commands.first().map(String::as_str),
        Some("sv_cheats 1")
    );
    assert!(
        start_commands.contains(&"global_set gordon_invulnerable 0".to_owned())
            && start_commands.iter().any(|c| c.contains("mh_wave1"))
            && start_commands.iter().any(|c| c.contains("mh_wave2")),
        "{start_commands:?}"
    );
}

const CASES: &str = r#"{"title": "Cases", "id":"draft_test","continue_on_failure":true,"sequence": [{"id": "win", "title": "Win",
    "on_complete": ["task_done"], "condition": {"one_of": [
    {"id": "flash", "title": "Use the light", "on_complete": ["case_flash"],
     "condition": {"flashlight": {"on": true}}},
    {"id": "gibs", "title": "Break things", "on_complete": ["case_gibs"],
     "condition": {"gibs_created": {"count": 2}}},
    {"id": "shot", "title": "Shoot once", "on_complete": ["case_shot"],
     "condition": {"shots_fired": {"count": 1}}}
]}}]}"#;

#[test]
fn one_of_rejects_nesting_fail_if_a_single_case_and_duplicate_case_ids() {
    let case = |id: &str| {
        format!(r#"{{"id": "{id}", "title": "x", "condition": {{"shots_fired": {{"count": 1}}}}}}"#)
    };
    let one_of = |cases: &[&str]| {
        let cases: Vec<String> = cases.iter().map(|id| case(id)).collect();
        format!(r#"{{"one_of": [{}]}}"#, cases.join(","))
    };
    let plan = |condition: String, extra: &str| {
        format!(
            r#"{{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [{{"id": "a", "title": "x", {extra} "condition": {condition}}}]}}"#
        )
    };
    let two = one_of(&["a", "b"]);
    let rejected = [
        (
            plan(format!(r#"{{"all": [{two}]}}"#), ""),
            "whole condition",
        ),
        (plan(format!(r#"{{"not": {two}}}"#), ""), "whole condition"),
        (
            plan(
                r#"{"shots_fired": {"count": 1}}"#.into(),
                &format!(r#""fail_if": {two},"#),
            ),
            "whole condition",
        ),
        (plan(one_of(&["a"]), ""), "at least two"),
        (plan(one_of(&["a", "A"]), ""), "duplicate one_of case id"),
        (plan(one_of(&["a", " "]), ""), "id and a title"),
    ];
    for (text, reason) in rejected {
        let error = Plan::parse(&text).expect_err(&text);
        assert!(error.contains(reason), "{text}: {error}");
    }
    assert!(Plan::parse(&plan(two, "")).is_ok());
}

#[test]
fn one_of_credits_the_first_case_met_and_runs_its_lines_after_the_tasks() {
    let mut rig = Rig::new(CASES);
    rig.frame(0.1);
    rig.frame(0.1);
    let status = rig.runner.session().unwrap().status_lines(rig.now());
    assert!(
        status.iter().any(|l| l == "     * gibs — Break things"),
        "{status:#?}"
    );
    // Two gibs and a shot on one frame: both later cases are met, the earlier one wins.
    rig.counters.gibs = 2;
    rig.counters.shots = 1;
    rig.frame(0.1);
    assert_eq!(rig.state("win"), "completed");
    assert_eq!(report_case(&rig, "win"), "gibs");
    assert_eq!(
        rig.runner.outputs().unwrap().commands,
        ["task_done", "case_gibs"]
    );
    let session = rig.runner.session().unwrap();
    let status = session.status_lines(rig.now());
    assert!(
        status[1].starts_with("1. win — Win: done (gibs)"),
        "{status:#?}"
    );
    assert!(!status.iter().any(|l| l.contains("* ")), "{status:#?}");
    let report = session.report(rig.now());
    let complete = report["timeline"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event"] == "complete")
        .unwrap();
    assert_eq!(
        (&complete["id"], &complete["case"]),
        (&"win".into(), &"gibs".into())
    );
    let unlock = report["timeline"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event"] == "unlock")
        .unwrap();
    assert!(unlock.get("case").is_none(), "{unlock}");
}

#[test]
fn a_one_of_met_on_unlock_credits_its_case_without_running_hooks() {
    let mut rig = Rig::new(
        r#"{"title": "t", "id":"draft_test","continue_on_failure":true,"sequence": [
        {"id": "a", "title": "A", "condition": {"shots_fired": {"count": 1}}},
        {"id": "b", "title": "B", "complete_if_met_on_unlock": true,
         "on_start": ["b_start"], "on_complete": ["b_done"], "condition": {"one_of": [
            {"id": "x", "title": "X", "on_complete": ["case_x"],
             "condition": {"flashlight": {"on": true}}},
            {"id": "y", "title": "Y", "on_complete": ["case_y"],
             "condition": {"gibs_created": {"count": 1}}}
        ]}}]}"#,
    );
    let mut commands = Vec::new();
    rig.frame(0.1);
    commands.extend(rig.runner.outputs().unwrap().commands.clone());
    rig.flashlight = true;
    rig.counters.shots = 1;
    for _ in 0..2 {
        rig.frame(0.1);
        commands.extend(rig.runner.outputs().unwrap().commands.clone());
    }
    assert_eq!(rig.state("b"), "completed");
    assert_eq!(report_case(&rig, "b"), "x");
    assert!(commands.is_empty(), "{commands:?}");
}

#[test]
fn a_one_of_card_lists_its_cases_as_bullets_then_only_the_matched_one() {
    let words = hud_text::Words::resolve(|token| {
        hud_text::PLACEHOLDERS
            .iter()
            .find(|(name, _)| *name == &token[1..])
            .unwrap()
            .1
            .to_owned()
    });
    let rows = |rig: &Rig| {
        let session = rig.runner.session().unwrap();
        let mut text = String::new();
        let mut rows = Vec::new();
        for task in session.step_tasks(1, rig.now(), false) {
            hud_text::task_row(&mut text, &words, task.label, task);
            rows.push(text.clone());
            for case in session.case_rows(task.index) {
                hud_text::case_row(&mut text, &words, case.label, case);
                rows.push(text.clone());
            }
        }
        rows
    };
    let mut rig = Rig::new(CASES);
    rig.frame(0.1);
    rig.counters.gibs = 1;
    rig.frame(0.1);
    // No optional mark; a count of one is not shown, a count of two is.
    assert_eq!(
        rows(&rig),
        [
            "[ ] Win:",
            "• Use the light",
            "• Break things · 1/2",
            "• Shoot once"
        ]
    );
    rig.counters.shots = 1;
    rig.frame(0.1);
    assert_eq!(report_case(&rig, "win"), "shot");
    assert_eq!(rows(&rig), ["[x] Win:", "• Shoot once"]);
}

#[test]
fn standalone_map_field_requires_a_single_nonempty_token() {
    let ok = Plan::parse(
        r#"{"map": "d1_trainstation_02", "id": "solo", "title": "Solo",
            "sequence": [
                {"id": "sub", "title": "Sub", "map": "d1_trainstation_03", "parallel": [
                    {"id": "par_task", "title": "P", "condition": {"shots_fired": {"count": 1}}}
                ]},
                {"id": "seq_task", "title": "S", "map": "d1_trainstation_04", "condition": {"shots_fired": {"count": 1}}}
            ]}"#,
    )
    .unwrap();
    assert_eq!(ok.map(), Some("d1_trainstation_02"));

    for bad in ["", " ", "d1_trainstation_02; quit", "d1\ntrain"] {
        let json = format!(
            r#"{{"map": {bad:?}, "id": "solo", "title": "Solo",
                "condition": {{"shots_fired": {{"count": 1}}}}}}"#
        );
        assert!(Plan::parse(&json).is_err(), "{bad:?}");
    }

    let parallel_direct = Plan::parse(
        r#"{"id": "par", "title": "Par", "parallel": [
            {"id": "bad", "title": "Bad", "map": "d1_trainstation_03", "condition": {"shots_fired": {"count": 1}}}
        ]}"#,
    );
    assert!(parallel_direct.is_err());

    let parallel_nested = Plan::parse(
        r#"{"id": "par", "title": "Par", "parallel": [
            {"id": "branch", "title": "Branch", "sequence": [
                {"id": "bad", "title": "Bad", "map": "d1_trainstation_03", "condition": {"shots_fired": {"count": 1}}}
            ]}
        ]}"#,
    );
    assert!(parallel_nested.is_err());
}

#[test]
fn sequential_child_reuses_a_matching_map_unless_forced() {
    for (flag, reload) in [("", false), (r#""map_force_reload":true,"#, true)] {
        let plan = format!(
            r#"{{"id":"tour","title":"Tour","sequence":[
                {{"id":"one","title":"One","condition":{{"shots_fired":{{"count":1}}}}}},
                {{"id":"two","title":"Two","map":"D1_TRAINSTATION_02",{flag}
                 "on_start":["echo arrived"],"condition":{{"shots_fired":{{"count":1}}}}}}
            ]}}"#
        );
        let mut rig = Rig::new(&plan);
        rig.frame(0.1);
        rig.counters.shots = 1;
        rig.frame(0.1);
        assert_eq!(rig.state("two"), if reload { "locked" } else { "active" });
        assert_eq!(
            rig.runner.outputs().unwrap().load_map.as_deref(),
            reload.then_some("D1_TRAINSTATION_02")
        );
        if reload {
            assert!(rig.runner.outputs().unwrap().commands.is_empty());
            assert!(rig.runner.map_loaded("d1_trainstation_02"));
            rig.frame(0.1);
            assert_eq!(rig.state("two"), "active");
        }
        assert_eq!(rig.runner.outputs().unwrap().commands, ["echo arrived"]);
    }
}

#[test]
fn sequential_child_map_loads_before_unlocking_and_failed_load_stops() {
    let plan = r#"{"id": "tour", "title": "Tour", "sequence": [
        {"id": "one", "title": "One", "condition": {"shots_fired": {"count": 1}}},
        {"id": "two", "title": "Two", "map": "d1_trainstation_03", "on_start": ["echo arrived"],
         "deadline_s": 5, "condition": {"shots_fired": {"count": 1}}}
    ]}"#;
    let mut rig = Rig::new(plan);
    rig.frame(0.1);
    assert_eq!(rig.state("one"), "active");

    rig.counters.shots = 1;
    rig.frame(0.1);
    assert_eq!(rig.state("one"), "completed");
    assert_eq!(rig.state("two"), "locked");
    {
        let out = rig.runner.outputs().unwrap();
        assert_eq!(out.load_map.take().as_deref(), Some("d1_trainstation_03"));
        assert!(out.commands.is_empty(), "{:?}", out.commands);
    }

    // While loading, objective time is paused and step two stays locked.
    rig.loading = true;
    rig.frames(4, 1.0);
    assert_eq!(rig.phase(), Phase::Paused);
    assert_eq!(rig.state("two"), "locked");
    let paused_active = rig.runner.session().unwrap().active_elapsed(rig.now());
    rig.loading = false;
    rig.frames(2, 1.0);
    assert_eq!(
        rig.runner.session().unwrap().active_elapsed(rig.now()),
        paused_active
    );
    assert!(rig.runner.outputs().unwrap().commands.is_empty());

    assert!(rig.runner.map_loaded("D1_TRAINSTATION_03"));
    rig.frame(0.1);
    assert_eq!(rig.state("two"), "active");
    assert_eq!(
        std::mem::take(&mut rig.runner.outputs().unwrap().commands),
        vec!["echo arrived"]
    );
    rig.counters.shots = 2;
    rig.frame(0.1);
    assert_eq!(rig.state("two"), "completed");
    assert_eq!(
        rig.runner.session().unwrap().finish_reason(),
        Some(FinishReason::Completed)
    );

    // A failed mid-plan map transition stops the session cleanly.
    let mut failed = Rig::new(plan);
    failed.frame(0.1);
    failed.counters.shots = 1;
    failed.frame(0.1);
    assert!(
        failed
            .runner
            .map_load_failed("d1_trainstation_03", failed.stamp())
    );
    assert_eq!(
        failed.runner.session().unwrap().finish_reason(),
        Some(FinishReason::Stopped)
    );
}

#[test]
fn fps_below_validates_positive_threshold_and_composes_with_hold() {
    for bad in [0.0, -30.0] {
        let plan = format!(
            r#"{{"id": "bad", "title": "Bad", "sequence": [{{"id": "dip", "title": "Dip", "condition": {{"fps_below": {{"max_fps": {bad}}}}}}}]}}"#
        );
        assert!(Plan::parse(&plan).is_err());
    }
    assert!(
        Plan::parse(
            r#"{"id": "bad", "title": "Bad", "sequence": [{"id": "dip", "title": "Dip", "condition": {"fps_below": {"max_fps": "nan"}}}]}"#
        )
        .is_err()
    );

    let immediate = r#"{"id": "fps", "title": "FPS", "sequence": [{"id": "dip", "title": "Dip", "condition": {"fps_below": {"max_fps": 110.0}}}]}"#;
    let mut rig = Rig::new(immediate);
    for sample in [None, Some(0.0), Some(120.0), Some(110.0)] {
        rig.fps = sample;
        rig.frame(0.1);
        assert_eq!(rig.state("dip"), "active", "fps={sample:?}");
    }
    rig.fps = Some(95.0);
    rig.frame(0.1);
    assert_eq!(rig.state("dip"), "completed");

    let held = r#"{"id": "hold_fps", "title": "Hold FPS", "sequence": [{"id": "dip", "title": "Dip", "condition": {"hold": {"seconds": 1.0, "while": {"fps_below": {"max_fps": 110.0}}}}}]}"#;
    let mut rig = Rig::new(held);
    rig.fps = Some(95.0);
    rig.frames(6, 0.1);
    assert_eq!(rig.state("dip"), "active");
    // Recovering resets the sustained-dip hold timer.
    rig.fps = Some(118.0);
    rig.frame(0.1);
    assert_eq!(rig.state("dip"), "active");
    rig.fps = Some(90.0);
    rig.frames(6, 0.1);
    assert_eq!(rig.state("dip"), "active");
    rig.frames(5, 0.1);
    assert_eq!(rig.state("dip"), "completed");
}

#[test]
fn leaving_a_radius_reports_distance_from_the_start() {
    let mut rig = Rig::new(
        r#"{"id":"away","title":"Away","condition":{"not":{"reach":{"pos":[0,0,0],"radius":180}}}}"#,
    );
    rig.eye = Vec3::new(120., 0., 0.);
    rig.frames(2, 0.1);
    let session = rig.runner.session().unwrap();
    assert_eq!(
        session.task_row(0, Duration::ZERO).progress,
        Progress::Away {
            units: 120.,
            radius: 180.
        }
    );
    rig.eye.x = 181.;
    rig.frame(0.1);
    assert_eq!(rig.state("away"), "completed");
}

#[path = "reach_tests.rs"]
mod reach_tests;

#[path = "navigation_tests.rs"]
mod navigation_tests;
