//! The objectives card's text and layout. The words are `HL2RS_` placeholders, resolved through
//! the console's localization once per plan; rows are written into reused buffers and laid out
//! with the retail hint fonts' label sizes, which the host supplies.
use super::condition::Progress;
use super::report::{CaseRow, Header, StepRow, TaskRow};
use super::runner::{FinishReason, Outcome, Phase};
use super::world::Profiling;
use glam::{Vec2, vec2};
use std::fmt::Write;
use std::ops::Range;
use std::time::Duration;

#[cfg(test)]
#[path = "card_tests.rs"]
mod card_tests;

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
    ("HL2RS_ObjectivesPaused", "Paused"),
    ("HL2RS_ObjectivesRecording", "REC"),
    ("HL2RS_ObjectivesOptional", "optional"),
    ("HL2RS_ObjectivesDone", "Done"),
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
    ("HL2RS_ObjectivesStep", "Step"),
    ("HL2RS_ObjectivesSteps", "Steps"),
    ("HL2RS_ObjectivesReachedStep", "Reached step"),
    ("HL2RS_ObjectivesOf", "of"),
    ("HL2RS_ObjectivesCountDone", "done"),
    ("HL2RS_ObjectivesResultComplete", "Complete"),
    ("HL2RS_ObjectivesResultFailed", "Failed"),
    ("HL2RS_ObjectivesResultTimedOut", "Timed out"),
    ("HL2RS_ObjectivesResultIncomplete", "Incomplete"),
    ("HL2RS_ObjectivesSessionDeadline", "Session deadline"),
    ("HL2RS_ObjectivesTraceSizeLimit", "Trace size limit"),
    ("HL2RS_ObjectivesStopped", "Stopped"),
    ("HL2RS_ObjectivesTotalTime", "Total time"),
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
    step: String,
    steps: String,
    reached_step: String,
    of: String,
    count_done: String,
    complete_result: String,
    failed_result: String,
    timed_out_result: String,
    incomplete_result: String,
    session_deadline: String,
    trace_size_limit: String,
    stopped: String,
    total_time: String,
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
            step: text("#HL2RS_ObjectivesStep"),
            steps: text("#HL2RS_ObjectivesSteps"),
            reached_step: text("#HL2RS_ObjectivesReachedStep"),
            of: text("#HL2RS_ObjectivesOf"),
            count_done: text("#HL2RS_ObjectivesCountDone"),
            complete_result: text("#HL2RS_ObjectivesResultComplete"),
            failed_result: text("#HL2RS_ObjectivesResultFailed"),
            timed_out_result: text("#HL2RS_ObjectivesResultTimedOut"),
            incomplete_result: text("#HL2RS_ObjectivesResultIncomplete"),
            session_deadline: text("#HL2RS_ObjectivesSessionDeadline"),
            trace_size_limit: text("#HL2RS_ObjectivesTraceSizeLimit"),
            stopped: text("#HL2RS_ObjectivesStopped"),
            total_time: text("#HL2RS_ObjectivesTotalTime"),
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
    fn result(&self, outcome: Option<Outcome>) -> &str {
        match outcome {
            Some(Outcome::Completed) => &self.complete_result,
            Some(Outcome::Failed) => &self.failed_result,
            Some(Outcome::TimedOut) => &self.timed_out_result,
            _ => &self.incomplete_result,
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

pub fn title<'a>(words: &'a Words, title: &'a str) -> &'a str {
    if title.trim().is_empty() {
        &words.title
    } else {
        title
    }
}

/// The status beneath the plan title.
pub fn header(out: &mut String, words: &Words, header: &Header) -> Urgency {
    out.clear();
    if header.phase == Phase::Finished {
        out.push_str(match header.outcome {
            Some(Outcome::Completed) => &words.done,
            outcome => words.result(outcome),
        });
        return if matches!(header.outcome, Some(Outcome::Failed | Outcome::TimedOut)) {
            Urgency::Critical
        } else {
            Urgency::Normal
        };
    }
    if header.steps > 1 {
        step_position(out, words, &words.step, header.step.max(1), header.steps);
        out.push_str(" · ");
    }
    if header.phase == Phase::Armed {
        out.push_str(&words.waiting);
        return Urgency::Normal;
    }
    clock(out, header.session);
    if let Some(deadline) = header.deadline {
        out.push_str(" / ");
        clock(out, deadline);
    }
    if header.phase == Phase::Paused {
        let _ = write!(out, " · {}", words.paused);
    }
    Urgency::of(header.deadline.map(|d| d.saturating_sub(header.session)))
}

fn step_position(out: &mut String, words: &Words, label: &str, step: usize, total: usize) {
    let _ = write!(out, "{label} {step} {} {total}", words.of);
}

pub fn step_row(out: &mut String, words: &Words, label: &str, step: &StepRow<'_>) {
    out.clear();
    out.push_str(label);
    let _ = write!(
        out,
        " · {} {} {} {}",
        step.completed, words.of, step.total, words.count_done
    );
}

pub const TASK_MARKERS: [&str; 3] = ["[ ]", "[✓]", "[!]"];

pub struct TaskText {
    pub urgency: Urgency,
    pub marker: &'static str,
    pub count: Option<Range<usize>>,
}

pub fn task_row(out: &mut String, words: &Words, label: &str, task: TaskRow<'_>) -> TaskText {
    out.clear();
    let marker = match task.outcome {
        Some(Outcome::Completed) => TASK_MARKERS[1],
        Some(Outcome::Failed | Outcome::TimedOut) => TASK_MARKERS[2],
        _ => TASK_MARKERS[0],
    };
    let _ = write!(out, "{marker} {label}");
    if task.optional {
        let _ = write!(out, " ({})", words.optional);
    }
    if task.one_of {
        out.push(':');
    }
    let count = progress_suffix(out, words, task.progress);
    let urgency = Urgency::of(task.remaining);
    if let Some(remaining) = task.remaining {
        out.push_str("   ");
        clock(out, remaining);
        let _ = write!(out, " {}", words.left);
        if urgency != Urgency::Normal {
            out.push('!');
        }
    }
    TaskText {
        urgency,
        marker,
        count,
    }
}

/// The marker of a `one_of` case's row beneath its task.
pub const CASE_MARKER: &str = "•";

/// One way to complete a `one_of` task: `• label`, with its count when it needs more than one.
pub fn case_row(out: &mut String, words: &Words, label: &str, case: CaseRow<'_>) -> TaskText {
    out.clear();
    let _ = write!(out, "{CASE_MARKER} {label}");
    TaskText {
        urgency: Urgency::Normal,
        marker: CASE_MARKER,
        count: progress_suffix(out, words, case.progress),
    }
}

/// A count worth showing: a target above one. A single kill or pickup reads as done or not.
fn counted(progress: Progress) -> Option<(u64, u64)> {
    match progress {
        Progress::Count { done, of } if of > 1 => Some((done.min(of), of)),
        _ => None,
    }
}

/// Appends measurable progress and returns the range to emphasize.
fn progress_suffix(out: &mut String, words: &Words, progress: Progress) -> Option<Range<usize>> {
    let start = out.len() + " · ".len();
    match progress {
        Progress::Held { seconds, of } => {
            out.push_str(" · ");
            let elapsed = seconds.min(of).floor() as u64;
            let target = of.ceil() as u64;
            let elapsed = if seconds >= of { target } else { elapsed };
            let _ = write!(
                out,
                "{:02}:{:02}/{:02}:{:02}",
                elapsed / 60,
                elapsed % 60,
                target / 60,
                target % 60,
            );
        }
        Progress::Distance { units, radius } if units > radius => {
            let _ = write!(out, " · {:.0} u {}", (units - radius).ceil(), words.left);
        }
        Progress::Away { units, radius } => {
            let _ = write!(out, " · {:.0}/{radius:.0} u", units.min(radius).floor());
        }
        other => {
            let (done, of) = counted(other)?;
            let _ = write!(out, " · {done}/{of}");
        }
    }
    Some(start..out.len())
}

#[cfg(test)]
#[test]
fn task_progress_text_distinguishes_hold_and_reach() {
    let words = Words::resolve(|_| "left".to_owned());
    let mut out = String::from("Hold");
    let count = progress_suffix(
        &mut out,
        &words,
        Progress::Held {
            seconds: 2.9,
            of: 8.,
        },
    );
    assert_eq!(out, "Hold · 00:02/00:08");
    assert_eq!(&out[count.unwrap()], "00:02/00:08");

    out.clear();
    let distance = |units| Progress::Distance { units, radius: 48. };
    progress_suffix(&mut out, &words, distance(171.2));
    assert_eq!(out, " · 124 u left");
    assert!(progress_suffix(&mut out, &words, distance(47.)).is_none());

    out.clear();
    progress_suffix(
        &mut out,
        &words,
        Progress::Away {
            units: 120.,
            radius: 180.,
        },
    );
    assert_eq!(out, " · 120/180 u");
}

/// A completed task remains on the HUD for fifteen wall-clock seconds.
pub fn completion_visible(age: Duration) -> bool {
    age < Duration::from_secs(15)
}

pub fn cause(
    out: &mut String,
    words: &Words,
    reason: Option<FinishReason>,
    outcome: Option<Outcome>,
    task_or_group: Option<(&str, Progress)>,
) {
    out.clear();
    if let Some((label, progress)) = task_or_group {
        let _ = write!(out, "{}: {label}", words.result(outcome));
        if let Some((done, of)) = counted(progress) {
            let _ = write!(out, " ({done}/{of})");
        }
        return;
    }
    let label = match reason {
        Some(FinishReason::SessionTimeout) => &words.session_deadline,
        Some(FinishReason::DiskLimit) => &words.trace_size_limit,
        Some(FinishReason::Manual) => &words.stopped,
        _ => return,
    };
    out.push_str(label);
}

pub fn finished_summary(out: &mut String, words: &Words, header: &Header) {
    out.clear();
    let label = if header.outcome == Some(Outcome::Completed) {
        &words.steps
    } else {
        &words.reached_step
    };
    step_position(out, words, label, header.step, header.steps);
    let _ = write!(out, " · {} ", words.total_time);
    clock(out, header.session);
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
        Progress::Distance { units, radius } => {
            let left = (units - radius).max(0.);
            let step = if left < 100. { 1. } else { 10. };
            let _ = write!(out, "{:.0} u", (left / step).round() * step);
        }
        Progress::Away { units, radius } => {
            let _ = write!(out, "{:.0}/{radius:.0} u", units.min(radius).floor());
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
/// row, with `gap` between rows and an extra gap before each section. Writes each label's
/// origin into `origins` (reusing its rows)
/// and returns the panel size, with `pad` around the content.
pub fn layout<'a>(
    rows: impl Iterator<Item = (&'a [Vec2], f32)>,
    pad: Vec2,
    gap: f32,
    origins: &mut Vec<Vec<Vec2>>,
) -> Vec2 {
    let mut y = pad.y;
    let mut width: f32 = 0.;
    let mut count = 0;
    for (index, (sizes, section_gap)) in rows.enumerate() {
        y += section_gap;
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
