use super::{Frame, Recorder, Settings};
use glam::Vec3;

/// Frames of one synthetic second: `frames` frames of `ms`, the eye moving `speed` units a second
/// along x from `x`.
struct Play {
    recorder: Recorder,
    unix: f64,
    x: f32,
}

impl Play {
    fn new(settings: Settings) -> Self {
        Self {
            recorder: Recorder::new(settings, 0.),
            unix: 0.,
            x: 0.,
        }
    }
    fn second(&mut self, map: &str, ms: f64, hitch: Option<f64>, speed: f32, live: bool) {
        let frames = (1000. / ms).ceil() as usize;
        for i in 0..frames {
            let frame_ms = if i == 0 { hitch.unwrap_or(ms) } else { ms };
            self.unix += frame_ms / 1000.;
            self.x += speed * frame_ms as f32 / 1000.;
            self.recorder.frame(&Frame {
                unix: self.unix,
                ms: frame_ms,
                live,
                map,
                eye: Vec3::new(self.x % 8192., 0., 64.),
                yaw: 90.,
                pitch: 0.,
            });
        }
    }
}

fn lines(text: &str, kind: &str) -> Vec<serde_json::Value> {
    text.lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect(line))
        .filter(|v| v["type"] == kind)
        .collect()
}

#[test]
fn ten_hours_of_play_stay_small_and_every_line_is_json() {
    let settings = Settings {
        budget_ms: 16.7,
        ..Settings::default()
    };
    let mut play = Play::new(settings);
    let mut out = String::new();
    for second in 0..36_000u32 {
        let map = ["d1_canals_01", "d1_canals_02", "d1_canals_03"][(second / 3600 % 3) as usize];
        // A 30 s slow stretch every 10 minutes, standing; a lone hitch every 97 s; walking
        // at 200 units a second otherwise.
        let slow = second % 600 < 30;
        let hitch = (second % 97 == 0).then_some(80.);
        let (ms, speed) = if slow { (25., 0.) } else { (10., 200.) };
        play.second(map, ms, hitch, speed, true);
        out.push_str(&play.recorder.take_output());
    }
    play.recorder.finish(play.unix);
    out.push_str(&play.recorder.take_output());
    let bytes = out.len();
    assert!(bytes < 4 << 20, "{bytes} bytes for ten hours");
    let maps = lines(&out, "map");
    assert_eq!(maps.len(), 10, "one summary per hour-long visit");
    assert!(maps.iter().all(|m| m["seconds"].as_u64().unwrap() >= 3590));
    let episodes = lines(&out, "episode");
    // Each stretch is one episode (the hitch at its start joins it); lone hitches are their own.
    let stretches = episodes
        .iter()
        .filter(|e| e["seconds"].as_u64() >= Some(29))
        .count();
    assert_eq!(stretches, 60, "{} episodes", episodes.len());
    assert!(episodes.len() < 60 + 36_000 / 97 + 10, "{}", episodes.len());
    let waypoints = lines(&out, "waypoint").len();
    // 200 units a second for 9.5 hours over 256-unit spacing, plus one per map visit.
    assert!(
        (25_000..29_000).contains(&waypoints),
        "{waypoints} waypoints"
    );
    assert!(lines(&out, "capped").is_empty());
    // `bytes` counts every line before the stop line.
    let stop_line = out.lines().last().unwrap();
    let stop = &lines(&out, "stop")[0];
    assert_eq!(
        stop["bytes"].as_u64(),
        Some((bytes - stop_line.len() - 1) as u64)
    );
}

#[test]
fn the_byte_cap_drops_episodes_and_waypoints_but_keeps_map_summaries() {
    let mut play = Play::new(Settings {
        budget_ms: 8.33,
        max_bytes: 4096,
        ..Settings::default()
    });
    for second in 0..600u32 {
        let map = if second < 300 {
            "d1_town_01"
        } else {
            "d1_town_01a"
        };
        play.second(map, 10., Some(40.), 400., true);
    }
    play.recorder.finish(play.unix);
    let out = play.recorder.take_output();
    assert_eq!(lines(&out, "capped").len(), 1);
    assert_eq!(lines(&out, "map").len(), 2);
    let stop = &lines(&out, "stop")[0];
    assert!(stop["dropped_lines"].as_u64().unwrap() > 0);
    // Only the capped note and the summaries pass the cap.
    let before_cap = out.split("\"capped\"").next().unwrap().len();
    assert!(before_cap <= 4096, "{before_cap}");
}

#[test]
fn a_slow_spot_is_one_episode_and_menus_and_loading_are_not_recorded() {
    let mut play = Play::new(Settings::default());
    for _ in 0..5 {
        play.second("d2_coast_01", 5., None, 0., true);
    }
    for _ in 0..60 {
        play.second("d2_coast_01", 20., Some(50.), 0., true);
    }
    // Paused or loading: not counted, and the episode stays open across it.
    for _ in 0..30 {
        play.second("d2_coast_01", 100., None, 0., false);
    }
    for _ in 0..10 {
        play.second("d2_coast_01", 5., None, 0., true);
    }
    play.recorder.finish(play.unix);
    let out = play.recorder.take_output();
    let episodes = lines(&out, "episode");
    assert_eq!(episodes.len(), 1, "{out}");
    // Each slow synthetic second lasts 1.03 s (its 50 ms hitch), so 60 of them span 61
    // recorded seconds.
    let count = |v: &serde_json::Value| v.as_u64().unwrap();
    assert!((60..=62).contains(&count(&episodes[0]["seconds"])), "{out}");
    assert!(count(&episodes[0]["hitch_seconds"]) >= 58, "{out}");
    assert_eq!(episodes[0]["worst"]["max_ms"], 50.);
    let map = &lines(&out, "map")[0];
    assert!((75..=77).contains(&count(&map["seconds"])), "{map}");
    assert_eq!(map["slow_seconds"], episodes[0]["seconds"]);
    assert_eq!(map["worst"].as_array().unwrap().len(), 5);
    assert_eq!(
        lines(&out, "waypoint").len(),
        1,
        "standing still: one waypoint"
    );
}

#[test]
fn moving_away_while_slow_starts_a_new_episode() {
    let mut play = Play::new(Settings::default());
    for _ in 0..20 {
        // 300 units a second: past the 512-unit episode radius after two seconds.
        play.second("d3_c17_01", 20., None, 300., true);
    }
    play.recorder.finish(play.unix);
    let episodes = lines(&play.recorder.take_output(), "episode");
    assert!(episodes.len() >= 6, "{} episodes", episodes.len());
    let seconds: u64 = episodes
        .iter()
        .map(|e| e["seconds"].as_u64().unwrap())
        .sum();
    assert_eq!(seconds, 20);
}

#[test]
fn the_command_starts_with_an_optional_budget_stops_and_reports() {
    use super::{Command, parse};
    let args = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    assert_eq!(parse(&args(&[])), Some(Command::Status));
    assert_eq!(parse(&args(&["STOP"])), Some(Command::Stop));
    assert_eq!(
        parse(&args(&["run.jsonl", "16.7"])),
        Some(Command::Start {
            path: "run.jsonl".into(),
            budget_ms: Some(16.7)
        })
    );
    assert_eq!(
        parse(&args(&["run.jsonl"])),
        Some(Command::Start {
            path: "run.jsonl".into(),
            budget_ms: None
        })
    );
    for bad in [
        &["run.jsonl", "0"][..],
        &["run.jsonl", "fast"],
        &["a", "1", "2"],
    ] {
        assert_eq!(parse(&args(bad)), None, "{bad:?}");
    }
}
