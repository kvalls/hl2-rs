use super::{
    PLACEHOLDERS, Urgency, Words, case_row, cause, completion_visible, finished_summary, header,
    step_row, task_row,
};
use crate::objectives::Plan;
use crate::objectives::runner::{Outcome, Runner, Session};
use crate::objectives::world::{
    Counters, EntityPoses, EntityRef, NoEntities, Pose, Profiling, Stamp, WorldSnapshot,
};
use glam::Vec3;
use std::path::Path;
use std::time::Duration;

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

/// Every live entity is a manhack.
struct Alive(usize);
impl EntityPoses for Alive {
    fn pose(&self, _entity: EntityRef<'_>) -> Option<Pose> {
        None
    }
    fn alive_count(&self, _classname: Option<&str>, _targetname: Option<&str>) -> usize {
        self.0
    }
}

fn frame(
    runner: &mut Runner,
    start: Duration,
    seconds: u64,
    kills: &[(String, String)],
) -> Duration {
    frame_with(runner, start, seconds, kills, &NoEntities)
}

fn frame_with(
    runner: &mut Runner,
    start: Duration,
    seconds: u64,
    kills: &[(String, String)],
    entities: &dyn EntityPoses,
) -> Duration {
    let now = start + Duration::from_secs(seconds);
    runner.update(
        Stamp {
            now,
            unix_seconds: seconds as f64,
            frame: seconds,
        },
        Some(&WorldSnapshot {
            map: "d1_trainstation_02",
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
            fps: None,
            entities,
        }),
        &Profiling::default(),
    );
    now
}

fn live_text(session: &Session, now: Duration, words: &Words) -> Vec<String> {
    let mut text = String::new();
    let facts = session.header(now);
    header(&mut text, words, &facts);
    let mut rows = vec![
        super::title(words, session.plan().title()).to_owned(),
        text.clone(),
    ];
    if let Some(step) = session.step_row(facts.step) {
        step_row(&mut text, words, step.label, &step);
        rows.push(text.clone());
    }
    for optional in [true, false] {
        for task in session.step_tasks(facts.step, now, optional) {
            task_row(&mut text, words, task.label, task);
            rows.push(text.clone());
            for case in session.case_rows(task.index) {
                case_row(&mut text, words, case.label, case);
                rows.push(format!("    {text}"));
            }
        }
    }
    rows
}

fn trilogy() -> Runner {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let json = std::fs::read_to_string(root.join("cfg/manhack_trilogy.json")).unwrap();
    let mut runner = Runner::default();
    runner.load(Plan::parse(&json).unwrap());
    runner
}

#[test]
fn trilogy_card_shows_the_current_step_and_all_task_counts() {
    let mut runner = trilogy();
    let start = Duration::ZERO;
    let words = words();
    let revolver_kill = ("weapon_357".into(), "npc_manhack".into());
    let mut kills = vec![("weapon_crowbar".into(), "npc_manhack".into())];
    frame_with(&mut runner, start, 0, &[], &Alive(10));
    let now = frame_with(&mut runner, start, 12, &[], &Alive(10));
    let open = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        open,
        [
            "The Manhack Trilogy",
            "Step 1 of 3 · 0:12",
            "Attack of the Manhacks · 0 of 3 done",
            "[ ] Kill a manhack with the crowbar (optional)",
            "[ ] Kill 5 manhacks with the .357 · 0/5   0:28 left",
            "[ ] Kill all 10 manhacks · 0/10",
        ]
    );
    println!("{}", open.join("\n"));
    kills.extend(std::iter::repeat_n(revolver_kill.clone(), 3));
    let now = frame_with(&mut runner, start, 32, &kills, &Alive(6));
    let stage_one = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        stage_one,
        [
            "The Manhack Trilogy",
            "Step 1 of 3 · 0:32",
            "Attack of the Manhacks · 1 of 3 done",
            "[x] Kill a manhack with the crowbar (optional)",
            "[ ] Kill 5 manhacks with the .357 · 3/5   0:08 left!",
            "[ ] Kill all 10 manhacks · 4/10",
        ]
    );
    let console = runner.session().unwrap().status_lines(now);
    assert!(
        console
            .iter()
            .any(|line| line.contains("Kill all 10 manhacks") && !line.contains("4/10"))
    );
    println!("{}", stage_one.join("\n"));

    kills.extend(std::iter::repeat_n(revolver_kill, 2));
    let now = frame_with(&mut runner, start, 33, &kills, &Alive(0));
    let stage_two = live_text(runner.session().unwrap(), now, &words);
    assert_eq!(
        stage_two,
        [
            "The Manhack Trilogy",
            "Step 2 of 3 · 0:33",
            "Manhacks 2: Trash Talk · 0 of 1 done",
            "[ ] Throw 2 manhack gibs in the trash can by the cop",
        ]
    );
    println!("{}", stage_two.join("\n"));
    let now = frame_with(&mut runner, start, 34, &kills, &Alive(0));
    let stage_two = live_text(runner.session().unwrap(), now, &words);
    assert!(stage_two.last().unwrap().contains(" · 0/2"));
}

struct TrashFrame {
    alive: usize,
    held: [bool; 2],
}
impl EntityPoses for TrashFrame {
    fn pose(&self, _entity: EntityRef<'_>) -> Option<Pose> {
        None
    }
    fn alive_count(&self, _classname: Option<&str>, _targetname: Option<&str>) -> usize {
        self.alive
    }
    fn for_each_remain(&self, parent: &str, visit: &mut dyn FnMut(usize, Vec3, bool)) {
        assert_eq!(parent, "npc_manhack");
        for (id, held) in self.held.into_iter().enumerate() {
            visit(id, Vec3::new(-3706., -916., 84.), held);
        }
    }
}

#[test]
fn trilogy_keeps_cleanup_in_step_two_and_delays_the_boss_until_no_manhacks_are_alive() {
    for survivors in [0, 2] {
        let mut runner = trilogy();
        let start = Duration::ZERO;
        let mut kills = vec![("weapon_crowbar".into(), "npc_manhack".into())];
        kills.extend(std::iter::repeat_n(
            ("weapon_357".into(), "npc_manhack".into()),
            5,
        ));
        frame_with(&mut runner, start, 0, &[], &Alive(10));
        frame_with(&mut runner, start, 1, &kills, &Alive(0));
        for (i, held) in [[true, false], [false, true], [false, false]]
            .into_iter()
            .enumerate()
        {
            frame_with(
                &mut runner,
                start,
                i as u64 + 2,
                &kills,
                &TrashFrame {
                    alive: survivors,
                    held,
                },
            );
        }
        assert!(
            !runner
                .outputs()
                .unwrap()
                .commands
                .iter()
                .any(|line| line.starts_with("spawn_at npc_manhack targetname mh_boss "))
        );
        let delivery_tick = start + Duration::from_secs(4);
        let rows = live_text(runner.session().unwrap(), delivery_tick, &words());
        assert_eq!(
            rows.iter()
                .any(|line| line.contains("Kill the remaining manhacks")),
            survivors != 0
        );
        let now = frame_with(&mut runner, start, 5, &kills, &Alive(survivors));
        if survivors != 0 {
            let rows = live_text(runner.session().unwrap(), now, &words());
            assert_eq!(rows[1], "Step 2 of 3 · 0:05");
            assert!(rows[3].starts_with("[x] Throw 2 manhack gibs"));
            assert_eq!(rows[4], "[ ] Kill the remaining manhacks");
            assert!(
                !runner
                    .outputs()
                    .unwrap()
                    .commands
                    .iter()
                    .any(|line| line.starts_with("spawn_at npc_manhack targetname mh_boss "))
            );
            frame_with(&mut runner, start, 6, &kills, &Alive(0));
        }
        assert_eq!(
            runner
                .session()
                .unwrap()
                .header(start + Duration::from_secs(6))
                .step,
            3
        );
        assert_eq!(
            runner
                .outputs()
                .unwrap()
                .commands
                .iter()
                .filter(|line| line.starts_with("spawn_at npc_manhack targetname mh_boss "))
                .count(),
            1
        );
        let session = runner.session().unwrap();
        let report = session.report(start + Duration::from_secs(6));
        assert_eq!(
            report["timeline"]["entries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|event| event["event"] == "unlock" && event["id"] == "trash_cleanup"),
            survivors != 0
        );
        assert_eq!(
            session
                .final_tasks()
                .any(|(i, _)| session.task(i).id == "trash_cleanup"),
            survivors != 0
        );
    }
}

#[test]
fn completions_are_visible_until_fifteen_seconds() {
    assert!(completion_visible(Duration::ZERO));
    assert!(completion_visible(Duration::from_millis(14_999)));
    assert!(!completion_visible(Duration::from_secs(15)));
}

#[test]
fn single_task_card_hides_a_count_of_one_and_omits_the_step_number() {
    let mut runner = Runner::default();
    runner.load(
        Plan::parse(
            r#"{"title":"Single","id":"draft_test","continue_on_failure":true,"sequence":[{
        "id":"drill","title":"Finish the drill","deadline_s":40,
        "condition":{"kills":{"count":1}}
    }]}"#,
        )
        .unwrap(),
    );
    let start = Duration::ZERO;
    frame(&mut runner, start, 0, &[]);
    let now = frame(&mut runner, start, 1, &[]);
    assert_eq!(
        live_text(runner.session().unwrap(), now, &words()),
        ["Single", "0:01", "[ ] Finish the drill   0:39 left"]
    );
}

#[test]
fn finished_card_names_the_stopping_task_and_reached_step() {
    let mut runner = Runner::default();
    runner.load(
        Plan::parse(
            r#"{"title":"Practice","id":"draft_test","continue_on_failure":true,"sequence":[{
        "id":"drill","title":"Finish the drill","deadline_s":40,"on_timeout":"stop",
        "condition":{"kills":{"count":5}}
    },{
        "id":"next","title":"Another drill","condition":{"kills":{"count":1}}
    }]}"#,
        )
        .unwrap(),
    );
    let start = Duration::ZERO;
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
        task_row(&mut text, &words, task.label, task).urgency,
        Urgency::Warning
    );
    let now = frame(&mut runner, start, 40, &[]);
    let session = runner.session().unwrap();
    let facts = session.header(now);
    assert_eq!(facts.outcome, Some(Outcome::TimedOut));
    assert_eq!(header(&mut text, &words, &facts), Urgency::Critical);
    assert_eq!(text, "Timed out");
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
