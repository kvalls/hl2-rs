use super::{
    PLACEHOLDERS, Urgency, Words, cause, completion_visible, finished_summary, header, step_row,
    task_row,
};
use crate::objectives::Plan;
use crate::objectives::runner::{Outcome, Runner, Session};
use crate::objectives::world::{Counters, NoEntities, Profiling, Stamp, WorldSnapshot};
use glam::Vec3;
use std::path::Path;
use std::time::{Duration, Instant};

fn words() -> Words {
    Words::resolve(|token| {
        PLACEHOLDERS
            .iter()
            .find_map(|(name, fallback)| {
                (Some(*name) == token.strip_prefix('#')).then_some(*fallback)
            })
            .expect("card word has a placeholder")
            .to_owned()
    })
}

fn frame(runner: &mut Runner, start: Instant, seconds: u64, kills: &[(String, String)]) -> Instant {
    let now = start + Duration::from_secs(seconds);
    runner.update(
        Stamp {
            now,
            unix_seconds: seconds as f64,
            frame: seconds,
        },
        Some(&WorldSnapshot {
            live: true,
            eye: Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            flashlight: false,
            active_weapon: "",
            owned_weapons: 0,
            counters: Counters::default(),
            spawned: &[],
            kills,
            entities: &NoEntities,
        }),
        &Profiling::default(),
    );
    now
}

fn live_text(session: &Session, now: Instant, words: &Words) -> Vec<String> {
    let mut text = String::new();
    let facts = session.header(now);
    header(&mut text, words, &session.plan().title, &facts);
    let mut rows = vec![text.clone()];
    if let Some(step) = session.step_row(facts.step) {
        step_row(&mut text, words, step.label, &step);
        rows.push(text.clone());
    }
    for optional in [true, false] {
        for task in session.step_tasks(facts.step, now, optional) {
            task_row(&mut text, words, task.label, task);
            rows.push(text.clone());
        }
    }
    rows
}

#[test]
fn trilogy_card_shows_only_the_current_step_and_required_count() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let json = std::fs::read_to_string(root.join("cfg/test_manhacks_objectives.json")).unwrap();
    let mut runner = Runner::default();
    runner.load(Plan::parse(&json).unwrap());
    let start = Instant::now();
    let words = words();
    let revolver_kill = ("weapon_357".into(), "npc_manhack".into());
    let mut kills = vec![("weapon_crowbar".into(), "npc_manhack".into())];
    frame(&mut runner, start, 0, &[]);
    let now = frame(&mut runner, start, 12, &[]);
    let open = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        open,
        [
            "The Manhack Trilogy · Step 1 of 3 · 0:12",
            "Attack of the Manhacks   0 of 2 done",
            "[ ] Kill all 10 manhacks (optional)",
            "[ ] Kill 5 manhacks with the .357   0/5   0:28 left",
            "[ ] Kill a manhack with the crowbar",
        ]
    );
    println!("{}", open.join("\n"));
    kills.extend(std::iter::repeat_n(revolver_kill.clone(), 3));
    let now = frame(&mut runner, start, 32, &kills);
    let stage_one = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        stage_one,
        [
            "The Manhack Trilogy · Step 1 of 3 · 0:32",
            "Attack of the Manhacks   1 of 2 done",
            "[ ] Kill all 10 manhacks (optional)",
            "[ ] Kill 5 manhacks with the .357   3/5   0:08 left!",
            "[✓] Kill a manhack with the crowbar",
        ]
    );
    println!("{}", stage_one.join("\n"));

    kills.extend(std::iter::repeat_n(revolver_kill, 2));
    let now = frame(&mut runner, start, 33, &kills);
    let stage_two = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        stage_two,
        [
            "The Manhack Trilogy · Step 2 of 3 · 0:33",
            "Manhacks 2: Trash Talk",
            "[ ] Throw a manhack gib in the trash can by the cop   2:00 left",
        ]
    );
    println!("{}", stage_two.join("\n"));
}

#[test]
fn completions_are_visible_until_ten_seconds() {
    assert!(completion_visible(Duration::ZERO));
    assert!(completion_visible(Duration::from_millis(9_999)));
    assert!(!completion_visible(Duration::from_secs(10)));
}

#[test]
fn single_task_card_omits_redundant_step_and_unit_count() {
    let mut runner = Runner::default();
    runner.load(
        Plan::parse(
            r#"{"title":"Single","steps":[{
        "id":"drill","label":"Finish the drill","deadline_s":40,
        "condition":{"kills":{"count":1}}
    }]}"#,
        )
        .unwrap(),
    );
    let start = Instant::now();
    frame(&mut runner, start, 0, &[]);
    let now = frame(&mut runner, start, 1, &[]);
    assert_eq!(
        live_text(runner.session().unwrap(), now, &words()),
        ["Single · 0:01", "[ ] Finish the drill   0:39 left",]
    );
}

#[test]
fn finished_card_names_the_stopping_task_and_reached_step() {
    let mut runner = Runner::default();
    runner.load(
        Plan::parse(
            r#"{"title":"Practice","steps":[{
        "id":"drill","label":"Finish the drill","deadline_s":40,"on_timeout":"stop",
        "condition":{"kills":{"count":5}}
    },{
        "id":"next","label":"Another drill","condition":{"kills":{"count":1}}
    }]}"#,
        )
        .unwrap(),
    );
    let start = Instant::now();
    frame(&mut runner, start, 0, &[]);
    let warning_at = frame(&mut runner, start, 32, &[]);
    let words = words();
    let task = runner
        .session()
        .unwrap()
        .step_tasks(1, warning_at, false)
        .next()
        .unwrap();
    let mut text = String::new();
    assert_eq!(
        task_row(&mut text, &words, task.label, task),
        Urgency::Warning
    );
    let now = frame(&mut runner, start, 40, &[]);
    let session = runner.session().unwrap();
    let facts = session.header(now);
    assert_eq!(facts.outcome, Some(Outcome::TimedOut));
    assert_eq!(
        header(&mut text, &words, &session.plan().title, &facts),
        Urgency::Critical
    );
    assert_eq!(text, "Practice: Timed out");
    cause(
        &mut text,
        &words,
        session.finish_reason(),
        facts.outcome,
        session.stop_cause(),
    );
    assert_eq!(text, "Timed out: Finish the drill (0/5)");
    finished_summary(&mut text, &words, &facts);
    assert_eq!(text, "Reached step 1 of 2 · Total time 0:40");
}
