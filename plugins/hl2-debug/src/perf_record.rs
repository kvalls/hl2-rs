//! `perf_record`: a bounded, streaming record of where play was slow, for hours-long sessions.
//!
//! Each live second (loading, pauses, menus and deaths left out) is checked against a frame
//! budget. Out come JSON lines:
//! - `start`, then `map` once per map visit: frames, mean, a fixed frame-time histogram, slow
//!   and hitch second counts and the worst seconds with the player's pose;
//! - `episode`: consecutive slow seconds near one spot, collapsed into one line with the worst
//!   second's pose, so standing in a slow place costs one line, not one a second;
//! - `waypoint`: the pose every `waypoint_units` of travel, the route for later replays;
//! - `capped` once `max_bytes` is reached: episodes and waypoints stop (counted), map summaries
//!   continue; `stop` at the end.
//!
//! Nothing is kept per second beyond the open episode and a few worst seconds per map, so memory
//! stays flat however long the session runs. The host writes [`Recorder::take_output`] and
//! flushes it on its own schedule.
use glam::Vec3;
use std::fmt::Write;

/// Upper bounds (ms) of the histogram buckets; the last bucket holds the rest.
pub const BUCKETS_MS: [f64; 8] = [4.17, 8.33, 11.1, 16.7, 25., 33.3, 50., 100.];
/// Worst seconds kept per map visit.
const WORST: usize = 5;
/// Live seconds of normal frames an episode may skip and still continue (pauses and loading do
/// not count).
const EPISODE_GAP: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// A second is slow when its mean frame time exceeds this, a hitch when its slowest frame
    /// exceeds twice this.
    pub budget_ms: f64,
    pub waypoint_units: f32,
    /// A slow second this far from its episode's first one starts a new episode.
    pub episode_units: f32,
    pub max_bytes: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            budget_ms: 1000. / 120.,
            waypoint_units: 256.,
            episode_units: 512.,
            max_bytes: 64 << 20,
        }
    }
}

/// One rendered frame as the host saw it.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub unix: f64,
    /// Time since the previous frame.
    pub ms: f64,
    /// Gameplay runs for the player (see the objectives snapshot's `live`).
    pub live: bool,
    pub map: &'a str,
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    eye: Vec3,
    yaw: f32,
    pitch: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Second {
    end: f64,
    frames: u32,
    ms: f64,
    max_ms: f64,
    /// Where the slowest frame was drawn.
    pose: Pose,
}

impl Second {
    fn mean(&self) -> f64 {
        self.ms / f64::from(self.frames.max(1))
    }
}

struct Episode {
    start: f64,
    anchor: Vec3,
    seconds: u32,
    hitches: u32,
    worst: Second,
    last: f64,
    /// The live-second count at its last slow second.
    last_index: u64,
}

#[derive(Default)]
struct MapVisit {
    name: String,
    start: f64,
    seconds: u32,
    frames: u64,
    ms: f64,
    histogram: [u64; BUCKETS_MS.len() + 1],
    slow: u32,
    hitches: u32,
    worst: Vec<Second>,
}

pub struct Recorder {
    settings: Settings,
    output: String,
    written: u64,
    capped: bool,
    dropped: u64,
    second: Second,
    visit: Option<MapVisit>,
    episode: Option<Episode>,
    waypoint: Option<Vec3>,
    totals: (u64, u32, u32),
    /// Live seconds closed so far.
    live_seconds: u64,
}

impl Recorder {
    pub fn new(settings: Settings, unix: f64) -> Self {
        let mut recorder = Self {
            settings,
            output: String::new(),
            written: 0,
            capped: false,
            dropped: 0,
            second: Second::default(),
            visit: None,
            episode: None,
            waypoint: None,
            totals: (0, 0, 0),
            live_seconds: 0,
        };
        let line = format!(
            r#"{{"type":"start","t":{unix:.3},"budget_ms":{:.2},"hitch_ms":{:.2},"waypoint_units":{},"episode_units":{},"max_bytes":{},"buckets_ms":{:?}}}"#,
            settings.budget_ms,
            settings.budget_ms * 2.,
            settings.waypoint_units,
            settings.episode_units,
            settings.max_bytes,
            BUCKETS_MS,
        );
        recorder.line(&line, true);
        recorder
    }

    /// One frame; non-live frames are skipped.
    pub fn frame(&mut self, frame: &Frame<'_>) {
        if !frame.live || !(frame.ms.is_finite() && frame.ms > 0.) {
            return;
        }
        let pose = Pose {
            eye: frame.eye,
            yaw: frame.yaw,
            pitch: frame.pitch,
        };
        if self.visit.as_ref().is_none_or(|v| v.name != frame.map) {
            self.leave_map(frame.unix);
            self.visit = Some(MapVisit {
                name: frame.map.to_owned(),
                start: frame.unix,
                ..MapVisit::default()
            });
            self.second = Second::default();
            self.waypoint = None;
        }
        if self
            .waypoint
            .is_none_or(|at| at.distance(frame.eye) >= self.settings.waypoint_units)
        {
            self.waypoint = Some(frame.eye);
            let line = format!(
                r#"{{"type":"waypoint","t":{:.3},"map":"{}",{}}}"#,
                frame.unix,
                frame.map,
                pose_json(&pose)
            );
            self.line(&line, false);
        }
        let visit = self.visit.as_mut().expect("map visit");
        visit.frames += 1;
        visit.ms += frame.ms;
        let bucket = BUCKETS_MS.iter().position(|&b| frame.ms <= b);
        visit.histogram[bucket.unwrap_or(BUCKETS_MS.len())] += 1;
        let second = &mut self.second;
        second.frames += 1;
        second.ms += frame.ms;
        second.end = frame.unix;
        if frame.ms > second.max_ms {
            second.max_ms = frame.ms;
            second.pose = pose;
        }
        if second.ms >= 1000. {
            let done = std::mem::take(&mut self.second);
            self.close_second(done);
        }
    }

    fn close_second(&mut self, second: Second) {
        let budget = self.settings.budget_ms;
        let slow = second.mean() > budget;
        let hitch = second.max_ms > budget * 2.;
        let visit = self.visit.as_mut().expect("map visit");
        visit.seconds += 1;
        visit.slow += u32::from(slow);
        visit.hitches += u32::from(hitch);
        if visit.worst.len() < WORST || second.max_ms > visit.worst[WORST - 1].max_ms {
            let at = visit.worst.partition_point(|s| s.max_ms >= second.max_ms);
            visit.worst.insert(at, second);
            visit.worst.truncate(WORST);
        }
        self.live_seconds += 1;
        let index = self.live_seconds;
        if let Some(episode) = &self.episode
            && (index - episode.last_index > EPISODE_GAP
                || (slow || hitch)
                    && second.pose.eye.distance(episode.anchor) > self.settings.episode_units)
        {
            self.close_episode();
        }
        if !(slow || hitch) {
            return;
        }
        let episode = self.episode.get_or_insert(Episode {
            start: second.end - second.ms / 1000.,
            anchor: second.pose.eye,
            seconds: 0,
            hitches: 0,
            worst: second,
            last: second.end,
            last_index: index,
        });
        episode.seconds += 1;
        episode.hitches += u32::from(hitch);
        episode.last = second.end;
        episode.last_index = index;
        if second.max_ms > episode.worst.max_ms {
            episode.worst = second;
        }
    }

    fn close_episode(&mut self) {
        let Some(episode) = self.episode.take() else {
            return;
        };
        let map = self.visit.as_ref().map_or("", |v| v.name.as_str());
        let line = format!(
            r#"{{"type":"episode","map":"{map}","start":{:.3},"end":{:.3},"seconds":{},"hitch_seconds":{},"worst":{}}}"#,
            episode.start,
            episode.last,
            episode.seconds,
            episode.hitches,
            second_json(&episode.worst),
        );
        self.line(&line, false);
    }

    fn leave_map(&mut self, unix: f64) {
        self.close_episode();
        let Some(visit) = self.visit.take() else {
            return;
        };
        self.totals.0 += visit.frames;
        self.totals.1 += visit.seconds;
        self.totals.2 += visit.slow;
        let mut line = format!(
            r#"{{"type":"map","map":"{}","start":{:.3},"end":{unix:.3},"seconds":{},"frames":{},"mean_ms":{:.2},"slow_seconds":{},"hitch_seconds":{},"histogram":{:?},"worst":["#,
            visit.name,
            visit.start,
            visit.seconds,
            visit.frames,
            visit.ms / visit.frames.max(1) as f64,
            visit.slow,
            visit.hitches,
            visit.histogram,
        );
        for (i, second) in visit.worst.iter().enumerate() {
            let _ = write!(
                line,
                "{}{}",
                if i > 0 { "," } else { "" },
                second_json(second)
            );
        }
        line.push_str("]}");
        self.line(&line, true);
    }

    /// Closes the open episode and map visit and writes `stop`.
    pub fn finish(&mut self, unix: f64) {
        self.leave_map(unix);
        let line = format!(
            r#"{{"type":"stop","t":{unix:.3},"frames":{},"seconds":{},"slow_seconds":{},"dropped_lines":{},"bytes":{}}}"#,
            self.totals.0, self.totals.1, self.totals.2, self.dropped, self.written,
        );
        self.line(&line, true);
    }

    /// Appends a line unless capped; `always` lines (start, map summaries, stop) pass the cap.
    fn line(&mut self, line: &str, always: bool) {
        let size = line.len() as u64 + 1;
        if !always && self.written + size > self.settings.max_bytes {
            if !self.capped {
                self.capped = true;
                let note = format!(r#"{{"type":"capped","after_bytes":{}}}"#, self.written);
                self.written += note.len() as u64 + 1;
                self.output.push_str(&note);
                self.output.push('\n');
            }
            self.dropped += 1;
            return;
        }
        self.written += size;
        self.output.push_str(line);
        self.output.push('\n');
    }

    /// The lines produced since the last call, for the host to write.
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.output)
    }

    pub fn status(&self) -> String {
        format!(
            "{} bytes written, {} lines dropped at the cap, {} seconds recorded",
            self.written,
            self.dropped,
            self.totals.1 + self.visit.as_ref().map_or(0, |v| v.seconds)
        )
    }
}

fn pose_json(pose: &Pose) -> String {
    format!(
        r#""eye":[{:.0},{:.0},{:.0}],"yaw":{:.0},"pitch":{:.0}"#,
        pose.eye.x, pose.eye.y, pose.eye.z, pose.yaw, pose.pitch
    )
}

fn second_json(second: &Second) -> String {
    format!(
        r#"{{"t":{:.3},"frames":{},"mean_ms":{:.2},"max_ms":{:.2},{}}}"#,
        second.end,
        second.frames,
        second.mean(),
        second.max_ms,
        pose_json(&second.pose)
    )
}

/// `perf_record`: start (replacing any running record), stop or report on a record.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", content = "value", rename_all = "snake_case")]
pub enum Command {
    Start {
        path: String,
        budget_ms: Option<f64>,
    },
    Stop,
    Status,
}

pub const fn spec<C: crate::commands::Host>() -> source_ui::console::command::Spec<C> {
    use source_ui::console::command::Arg;
    source_ui::console::command::Spec {
        name: "perf_record",
        help: "perf_record <path> [budget_ms] | stop | status: record slow spots, map summaries and route waypoints of live play as JSON lines (budget: 8.33 ms, 120 Hz)",
        args: &[Arg::Free, Arg::Free],
        run: run::<C>,
        value: None,
        setting: None,
    }
}

fn run<C: crate::commands::Host>(
    _console: &mut C,
    spec: &source_ui::console::command::Spec<C>,
    args: &[String],
) -> source_ui::console::command::Outcome<C::Effect> {
    let command = parse(args).ok_or_else(|| spec.usage())?;
    Ok(Some(C::effect(crate::commands::Request::PerfRecord(
        command,
    ))))
}

pub fn parse(args: &[String]) -> Option<Command> {
    Some(match args {
        [op] if op.eq_ignore_ascii_case("stop") => Command::Stop,
        [] => Command::Status,
        [op] if op.eq_ignore_ascii_case("status") => Command::Status,
        [path] => Command::Start {
            path: path.clone(),
            budget_ms: None,
        },
        [path, budget] => Command::Start {
            path: path.clone(),
            budget_ms: Some(
                budget
                    .parse()
                    .ok()
                    .filter(|b: &f64| b.is_finite() && *b > 0.)?,
            ),
        },
        _ => return None,
    })
}

#[cfg(test)]
#[path = "perf_record_tests.rs"]
mod tests;
