//! The objectives card's text and layout. The words are `HL2RS_` placeholders, resolved through
//! the console's localization once per plan; rows are written into reused buffers and laid out
//! with the retail hint fonts' label sizes, which the host supplies.
use super::condition::Progress;
use super::report::Header;
use super::runner::Outcome;
use super::world::Profiling;
use glam::{Vec2, vec2};
use std::fmt::Write;
use std::time::Duration;

pub const TITLE: &str = "#HL2RS_Objectives";
pub const PAUSED: &str = "#HL2RS_ObjectivesPaused";
pub const RECORDING: &str = "#HL2RS_ObjectivesRecording";
pub const OPTIONAL: &str = "#HL2RS_ObjectivesOptional";
pub const DONE: &str = "#HL2RS_ObjectivesDone";
const FAILED: &str = "#HL2RS_ObjectivesFailed";
const TIMED_OUT: &str = "#HL2RS_ObjectivesTimedOut";
const INCOMPLETE: &str = "#HL2RS_ObjectivesIncomplete";
const SKIPPED: &str = "#HL2RS_ObjectivesSkipped";
const DROPPED: &str = "#HL2RS_ObjectivesDropped";
const IN_PROGRESS: &str = "#HL2RS_ObjectivesInProgress";
const LEFT: &str = "#HL2RS_ObjectivesTimeLeft";
const REMAINED: &str = "#HL2RS_ObjectivesTimeRemained";
const TIMEOUT: &str = "#HL2RS_ObjectivesTimeout";
pub const WAITING: &str = "#HL2RS_ObjectivesWaiting";
pub const SAMPLES: &str = "#HL2RS_ObjectivesSamples";
/// Placeholder text for the tokens above, registered by the plugin.
pub const PLACEHOLDERS: &[(&str, &str)] = &[
    ("HL2RS_Objectives", "Objectives"),
    ("HL2RS_ObjectivesPaused", "PAUSED"),
    ("HL2RS_ObjectivesRecording", "REC"),
    ("HL2RS_ObjectivesOptional", "optional"),
    ("HL2RS_ObjectivesDone", "DONE"),
    ("HL2RS_ObjectivesFailed", "FAILED"),
    ("HL2RS_ObjectivesTimedOut", "TIMED OUT"),
    ("HL2RS_ObjectivesIncomplete", "INCOMPLETE"),
    ("HL2RS_ObjectivesSkipped", "SKIPPED"),
    ("HL2RS_ObjectivesDropped", "DROPPED"),
    ("HL2RS_ObjectivesInProgress", "in progress"),
    ("HL2RS_ObjectivesTimeLeft", "left"),
    ("HL2RS_ObjectivesTimeRemained", "remained"),
    ("HL2RS_ObjectivesTimeout", "timeout"),
    ("HL2RS_ObjectivesWaiting", "waiting for gameplay"),
    ("HL2RS_ObjectivesSamples", "samples"),
];

/// The card's words, localized.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub paused: String,
    pub recording: String,
    pub optional: String,
    pub done: String,
    pub failed: String,
    pub timed_out: String,
    pub incomplete: String,
    skipped: String,
    dropped: String,
    pub in_progress: String,
    pub left: String,
    pub remained: String,
    pub timeout: String,
    pub waiting: String,
    pub samples: String,
}
impl Words {
    pub fn resolve(text: impl Fn(&str) -> String) -> Self {
        Self {
            title: text(TITLE),
            paused: text(PAUSED),
            recording: text(RECORDING),
            optional: text(OPTIONAL),
            done: text(DONE),
            failed: text(FAILED),
            timed_out: text(TIMED_OUT),
            incomplete: text(INCOMPLETE),
            skipped: text(SKIPPED),
            dropped: text(DROPPED),
            in_progress: text(IN_PROGRESS),
            left: text(LEFT),
            remained: text(REMAINED),
            timeout: text(TIMEOUT),
            waiting: text(WAITING),
            samples: text(SAMPLES),
        }
    }
    pub fn outcome(&self, outcome: Outcome) -> &str {
        match outcome {
            Outcome::Completed => &self.done,
            Outcome::Failed => &self.failed,
            Outcome::TimedOut => &self.timed_out,
            Outcome::Skipped => &self.skipped,
            Outcome::Dropped => &self.dropped,
            Outcome::Incomplete => &self.incomplete,
        }
    }
}

/// How close a deadline is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Urgency {
    #[default]
    Normal,
    /// Under 10 s left.
    Warning,
    /// Under 3 s left.
    Critical,
}
impl Urgency {
    pub fn of(remaining: Option<Duration>) -> Self {
        match remaining.map(|r| r.as_secs_f64()) {
            Some(r) if r < 3. => Urgency::Critical,
            Some(r) if r < 10. => Urgency::Warning,
            _ => Urgency::Normal,
        }
    }
}

/// `m:ss`.
pub(super) fn clock(out: &mut String, time: Duration) {
    let seconds = time.as_secs();
    let _ = write!(out, "{}:{:02}", seconds / 60, seconds % 60);
}

/// `hh:mm:ss`, used for the console's detailed task timing.
pub(super) fn full_clock(out: &mut String, time: Duration) {
    let seconds = time.as_secs();
    let _ = write!(
        out,
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    );
}

/// The header: `<plan title> 2/5 · 0:18 / 1:00 · PAUSED` (completed of all tasks), or the waiting
/// and finished words. An untitled plan shows the objectives word.
pub fn header(out: &mut String, words: &Words, title: &str, header: &Header) -> Urgency {
    use super::runner::Phase;
    out.clear();
    let title = if title.trim().is_empty() {
        &words.title
    } else {
        title
    };
    let _ = write!(out, "{title} {}/{}", header.completed, header.total);
    if header.phase == Phase::Armed {
        let _ = write!(out, " · {}", words.waiting);
        return Urgency::Normal;
    }
    out.push_str(" · ");
    clock(out, header.session);
    if let Some(deadline) = header.deadline {
        out.push_str(" / ");
        clock(out, deadline);
    }
    match header.phase {
        Phase::Paused => {
            let _ = write!(out, " · {}", words.paused);
        }
        Phase::Finished => {
            let _ = write!(
                out,
                " · {}",
                words.outcome(header.outcome.unwrap_or(Outcome::Incomplete))
            );
        }
        _ => {}
    }
    let remaining = header.deadline.map(|d| d.saturating_sub(header.session));
    if header.phase == Phase::Finished {
        if matches!(header.outcome, Some(Outcome::Failed | Outcome::TimedOut)) {
            Urgency::Critical
        } else {
            Urgency::Normal
        }
    } else {
        Urgency::of(remaining)
    }
}

/// The capture row while a profiler records: `REC 0:24 / 1:00 · 410 MB / 2048 MB`, or the
/// `--profile` sample count without a trace. Empty when nothing records.
pub fn recording(
    out: &mut String,
    words: &Words,
    profiling: &Profiling,
    deadline: Option<Duration>,
    budget_mb: Option<f64>,
) {
    out.clear();
    let (elapsed, bytes) = match profiling.trace {
        Some(trace) if trace.recording => (trace.elapsed, trace.bytes),
        _ if profiling.stages_recording => (profiling.stage_elapsed, None),
        _ => return,
    };
    let _ = write!(out, "{} ", words.recording);
    clock(out, elapsed);
    if let Some(deadline) = deadline {
        out.push_str(" / ");
        clock(out, deadline);
    }
    match bytes {
        Some(bytes) => {
            let _ = write!(out, " · {:.0} MB", bytes as f64 / (1024. * 1024.));
            if let Some(budget) = budget_mb {
                let _ = write!(out, " / {budget:.0} MB");
            }
        }
        None if profiling.trace.is_none() => {
            let samples = profiling.stage_sample.unwrap_or(0);
            let _ = write!(out, " · {samples} {}", words.samples);
        }
        None => {}
    }
}

/// A task's progress, quantized so the text changes a few times a second at most:
/// `340 u`, `3.2 / 5.0 s`, `2 / 3`, plus the time left before its deadline.
pub fn progress(out: &mut String, progress: Progress, remaining: Option<Duration>) {
    out.clear();
    match progress {
        Progress::None => {}
        Progress::Distance { units } => {
            let step = if units < 100. { 1. } else { 10. };
            let _ = write!(out, "{:.0} u", (units / step).round() * step);
        }
        Progress::Held { seconds, of } => {
            let _ = write!(out, "{:.1} / {of:.1} s", seconds.min(of));
        }
        Progress::Count { done, of } => {
            let _ = write!(out, "{} / {of}", done.min(of));
        }
        Progress::Moved { units, degrees } => {
            let _ = write!(out, "{units:.0} u · {degrees:.0}°");
        }
    }
    if let Some(remaining) = remaining {
        if !out.is_empty() {
            out.push_str(" · ");
        }
        clock(out, remaining);
    }
}

/// Places rows of inline labels: each row's labels left to right, vertically centered in the
/// row, rows stacked with `gap`. Writes each label's origin into `origins` (reusing its rows)
/// and returns the panel size, with `pad` around the content.
pub fn layout<'a>(
    rows: impl Iterator<Item = &'a [Vec2]>,
    pad: Vec2,
    gap: f32,
    origins: &mut Vec<Vec<Vec2>>,
) -> Vec2 {
    let mut y = pad.y;
    let mut width: f32 = 0.;
    let mut count = 0;
    for (index, sizes) in rows.enumerate() {
        if origins.len() <= index {
            origins.push(Vec::new());
        }
        let row = &mut origins[index];
        row.clear();
        let height = sizes.iter().fold(0f32, |h, s| h.max(s.y));
        let mut x = pad.x;
        for size in sizes {
            row.push(vec2(x, y + ((height - size.y) / 2.).trunc()));
            x += size.x;
        }
        width = width.max(x - pad.x);
        y += height + gap;
        count = index + 1;
    }
    origins.truncate(count);
    let height = if count == 0 {
        pad.y * 2.
    } else {
        y - gap + pad.y
    };
    vec2(width + pad.x * 2., height)
}
