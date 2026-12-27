//! The objectives card in the retail hint panel's look (`hl2_ui::hud::key_hint`): the header,
//! the capture budget while a profiler records, the current step and its tasks. Row text is
//! refreshed at most ten times a second and a row's labels
//! are rebuilt only when its text changes, so a steady card allocates nothing.
use crate::objectives::hud_text::{self, Urgency, Words};
use crate::objectives::report::{Header, TaskRow};
use crate::objectives::runner::Session;
use crate::objectives::world::Profiling;
use crate::objectives::{Outcome, Phase, Runner};
use glam::{Vec2, vec2};
use hl2_ui::gameui::localize::Localization;
use hl2_ui::hud::WeaponHud;
use hl2_ui::hud::key_hint::{HintLabel, labels};
use source_ui::canvas::{Color, Rect};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::ops::Range;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_millis(100);
const MAX_TASK_ROWS: usize = 6;
/// How long a task uses the attention color after it closes.
const FLASH: Duration = Duration::from_secs(1);
pub(super) fn recent_visible(outcome: Outcome, age: Duration) -> bool {
    if outcome == Outcome::Completed {
        hud_text::completion_visible(age)
    } else {
        age < FLASH
    }
}
/// The retail key hint's flash (HudAnimations.txt KeyHintMessageShow FgColor).
const FLASH_COLOR: Color = Color::from_rgba(255, 220, 0, 255);
/// HudHintKeyDisplay's TextColor in scripts/HudLayout.res (retail leaves it unused).
const WARNING_COLOR: Color = Color::from_rgba(255, 170, 0, 220);
const CRITICAL_COLOR: Color = Color::from_rgba(255, 64, 32, 255);
/// HudLayout.res HudHintKeyDisplay: right margin (r120 + wide 100), text inset (text_xpos 8);
/// rows sit closer than its text_ygap (8) so a long list stays compact.
const MARGIN: f32 = 20.;
const INSET: f32 = 8.;
const ROW_GAP: f32 = 3.;
const SECTION_GAP: f32 = 6.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tone {
    #[default]
    Normal,
    Warning,
    Critical,
    Flash,
    Muted,
    Faded,
}
impl From<Urgency> for Tone {
    fn from(urgency: Urgency) -> Self {
        match urgency {
            Urgency::Normal => Tone::Normal,
            Urgency::Warning => Tone::Warning,
            Urgency::Critical => Tone::Critical,
        }
    }
}

impl From<Outcome> for Tone {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Completed => Self::Flash,
            Outcome::Failed | Outcome::TimedOut => Self::Critical,
            _ => Self::Normal,
        }
    }
}

#[derive(Default)]
struct Row {
    text: String,
    labels: Vec<HintLabel>,
    sizes: Vec<Vec2>,
    tone: Tone,
    section: Section,
    style: RowStyle,
}

#[derive(Default, PartialEq, Eq)]
enum RowStyle {
    #[default]
    Plain,
    Bold,
    Task {
        marker: &'static str,
        count: Option<Range<usize>>,
        /// A `one_of` case beneath its task: one marker column further in.
        indent: bool,
    },
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Section {
    #[default]
    Header,
    Summary,
    Step(usize),
}

/// What one frame's card shows.
pub(super) struct Frame<'a> {
    pub runner: &'a Runner,
    pub profiling: &'a Profiling,
    pub recent: &'a [(usize, Outcome, Instant)],
    pub now: Instant,
    pub virtual_now: Duration,
    pub hud: &'a WeaponHud,
    pub loc: &'a Localization,
    pub keys: &'a BTreeMap<String, String>,
    pub words: &'a Words,
    /// The bottom of the developer overlays drawn across the top.
    pub top: f32,
}

#[derive(Default)]
pub(super) struct Card {
    rows: Vec<Row>,
    completions: Vec<Option<Instant>>,
    used: usize,
    text: String,
    origins: Vec<Vec<Vec2>>,
    size: Vec2,
    viewport: Vec2,
    marker_width: f32,
    refreshed: Option<Instant>,
    signature: Option<(Phase, usize, usize, usize)>,
}

impl Card {
    pub fn draw(&mut self, frame: &Frame<'_>) {
        let Some(session) = frame.runner.session() else {
            return;
        };
        let viewport = frame.hud.canvas.screen_size();
        let header = session.header(frame.virtual_now);
        let signature = (header.phase, header.closed, header.step, frame.recent.len());
        let due = self.viewport != viewport
            || self.signature != Some(signature)
            || self
                .refreshed
                .is_none_or(|at| frame.now.saturating_duration_since(at) >= REFRESH);
        if due {
            let resized = self.viewport != viewport;
            self.viewport = viewport;
            self.signature = Some(signature);
            self.refreshed = Some(frame.now);
            self.refresh(frame, &header, resized);
        }
        self.paint(frame);
    }
    fn refresh(&mut self, frame: &Frame<'_>, header: &Header, resized: bool) {
        let session = frame.runner.session().expect("session");
        let words = frame.words;
        self.used = 0;
        if resized || self.marker_width == 0. {
            self.marker_width = hud_text::TASK_MARKERS.iter().fold(0f32, |width, marker| {
                width.max(
                    frame
                        .hud
                        .hint_label_size(&HintLabel {
                            text: (*marker).to_owned(),
                            key: false,
                        })
                        .x,
                )
            });
        }
        self.completions.resize(header.total, None);
        self.completions.fill(None);
        for &(index, outcome, at) in frame.recent {
            if outcome == Outcome::Completed
                && hud_text::completion_visible(frame.now.saturating_duration_since(at))
            {
                self.completions[index] = Some(at);
            }
        }
        let title = resolve_label(frame.loc, session.plan().title());
        self.text.clear();
        self.text.push_str(hud_text::title(words, title));
        self.styled_row(
            frame,
            Tone::Normal,
            resized,
            Section::Header,
            RowStyle::Bold,
        );
        let urgency = hud_text::header(&mut self.text, words, header);
        self.row(frame, urgency.into(), resized, Section::Header);
        if header.phase == Phase::Finished {
            self.finished_rows(frame, session, header, resized);
        }
        let deadline = header.deadline;
        let budget = session.plan().trace_budget_mb;
        hud_text::recording(&mut self.text, words, frame.profiling, deadline, budget);
        if !self.text.is_empty() {
            self.row(frame, Tone::Normal, resized, Section::Header);
        }
        if header.phase != Phase::Finished {
            self.live_rows(frame, session, header.step, resized);
        }
        let scale = hl2_ui::proportional::scale(self.viewport);
        let rows = self.rows[..self.used]
            .iter()
            .scan(Section::Header, |previous, row| {
                let extra = if *previous == row.section {
                    0.
                } else {
                    (SECTION_GAP * scale).trunc()
                };
                *previous = row.section;
                Some((row.sizes.as_slice(), extra))
            });
        let pad = vec2(INSET * scale, INSET * scale).trunc();
        self.size = hud_text::layout(rows, pad, (ROW_GAP * scale).trunc(), &mut self.origins);
    }
    fn live_rows(&mut self, frame: &Frame<'_>, session: &Session, step: usize, resized: bool) {
        let mut shown = 0;
        if let Some(group) = session.step_row(step) {
            let label = resolve_label(frame.loc, group.label);
            hud_text::step_row(&mut self.text, frame.words, label, &group);
            self.styled_row(
                frame,
                Tone::Normal,
                resized,
                Section::Step(step),
                RowStyle::Bold,
            );
        }
        for optional in [true, false] {
            for task in session.step_tasks(step, frame.virtual_now, optional) {
                if self.task_visible(task) {
                    self.live_task_row(frame, session, task, step, resized, &mut shown);
                }
            }
        }
        for optional in [true, false] {
            self.previous_completions(frame, session, step, optional, resized, &mut shown);
        }
        let extra = shown.saturating_sub(MAX_TASK_ROWS);
        if extra > 0 {
            self.text.clear();
            let _ = write!(self.text, "+{extra}");
            let section = self.rows[self.used - 1].section;
            self.row(frame, Tone::Normal, resized, section);
        }
    }
    fn previous_completions(
        &mut self,
        frame: &Frame<'_>,
        session: &Session,
        step: usize,
        optional: bool,
        resized: bool,
        shown: &mut usize,
    ) {
        let active = session.active_elapsed(frame.virtual_now);
        for &(index, outcome, _) in frame.recent.iter().rev() {
            if outcome == Outcome::Completed && self.completions[index].is_some() {
                let task = session.task_row(index, active);
                if task.step < step && task.optional == optional {
                    self.live_task_row(frame, session, task, step, resized, shown);
                }
            }
        }
    }
    fn live_task_row(
        &mut self,
        frame: &Frame<'_>,
        session: &Session,
        task: TaskRow<'_>,
        step: usize,
        resized: bool,
        shown: &mut usize,
    ) {
        *shown += 1;
        if *shown <= MAX_TASK_ROWS {
            let text = self.task_text(frame, task);
            let tone = self.task_tone(task, frame.now, text.urgency, step);
            self.task_row(frame, task.step, tone, resized, text);
            self.case_rows(frame, session, task, tone, resized, shown);
        } else {
            *shown += session.case_rows(task.index).count();
        }
    }
    fn task_visible(&self, task: TaskRow<'_>) -> bool {
        task.outcome != Some(Outcome::Completed) || self.completions[task.index].is_some()
    }
    fn task_tone(&self, task: TaskRow<'_>, now: Instant, urgency: Urgency, step: usize) -> Tone {
        if urgency != Urgency::Normal {
            return urgency.into();
        }
        match task.outcome {
            Some(Outcome::Failed | Outcome::TimedOut) => Tone::Critical,
            Some(Outcome::Completed) if task.step < step => Tone::Faded,
            Some(Outcome::Completed)
                if self.completions[task.index]
                    .is_some_and(|at| now.saturating_duration_since(at) < FLASH) =>
            {
                Tone::Flash
            }
            Some(Outcome::Completed) => Tone::Normal,
            _ if task.optional => Tone::Muted,
            _ => Tone::Normal,
        }
    }
    fn finished_rows(
        &mut self,
        frame: &Frame<'_>,
        session: &Session,
        header: &Header,
        resized: bool,
    ) {
        let cause = session
            .stop_cause()
            .map(|(label, progress)| (resolve_label(frame.loc, label), progress));
        hud_text::cause(
            &mut self.text,
            frame.words,
            session.finish_reason(),
            header.outcome,
            cause,
        );
        if !self.text.is_empty() {
            self.row(
                frame,
                header.outcome.map_or(Tone::Normal, Tone::from),
                resized,
                Section::Summary,
            );
        }
        hud_text::finished_summary(&mut self.text, frame.words, header);
        self.row(frame, Tone::Normal, resized, Section::Summary);
        let active = session.active_elapsed(frame.virtual_now);
        let optional_completions = frame
            .recent
            .iter()
            .rev()
            .filter_map(|&(index, outcome, _)| {
                (outcome == Outcome::Completed && session.task(index).optional)
                    .then_some((index, outcome))
            });
        let mut shown = 0;
        for (index, outcome) in optional_completions.chain(session.final_tasks()) {
            let task = session.task_row(index, active);
            if self.task_visible(task) {
                let text = self.task_text(frame, task);
                if outcome != Outcome::Completed {
                    let _ = write!(self.text, "   {}", frame.words.outcome(outcome));
                }
                let tone = self.task_tone(task, frame.now, Urgency::Normal, header.step);
                self.task_row(frame, task.step, tone, resized, text);
                shown += 1;
                self.case_rows(frame, session, task, tone, resized, &mut shown);
                if shown >= MAX_TASK_ROWS {
                    break;
                }
            }
        }
    }
    fn task_text(&mut self, frame: &Frame<'_>, task: TaskRow<'_>) -> hud_text::TaskText {
        hud_text::task_row(
            &mut self.text,
            frame.words,
            resolve_label(frame.loc, task.label),
            task,
        )
    }
    fn task_row(
        &mut self,
        frame: &Frame<'_>,
        step: usize,
        tone: Tone,
        resized: bool,
        text: hud_text::TaskText,
    ) {
        self.styled_row(
            frame,
            tone,
            resized,
            Section::Step(step),
            RowStyle::Task {
                marker: text.marker,
                count: text.count,
                indent: false,
            },
        );
    }
    /// A `one_of` task's case rows beneath it, in its tone; each counts toward the row cap.
    fn case_rows(
        &mut self,
        frame: &Frame<'_>,
        session: &Session,
        task: TaskRow<'_>,
        tone: Tone,
        resized: bool,
        shown: &mut usize,
    ) {
        for case in session.case_rows(task.index) {
            *shown += 1;
            if *shown > MAX_TASK_ROWS {
                continue;
            }
            let label = resolve_label(frame.loc, case.label);
            let text = hud_text::case_row(&mut self.text, frame.words, label, case);
            self.styled_row(
                frame,
                tone,
                resized,
                Section::Step(task.step),
                RowStyle::Task {
                    marker: text.marker,
                    count: text.count,
                    indent: true,
                },
            );
        }
    }
    /// Takes `text` as the next row; its labels are rebuilt only when the text changed.
    fn row(&mut self, frame: &Frame<'_>, tone: Tone, resized: bool, section: Section) {
        self.styled_row(frame, tone, resized, section, RowStyle::Plain);
    }
    fn styled_row(
        &mut self,
        frame: &Frame<'_>,
        tone: Tone,
        resized: bool,
        section: Section,
        style: RowStyle,
    ) {
        if self.rows.len() == self.used {
            self.rows.push(Row::default());
        }
        let row = &mut self.rows[self.used];
        self.used += 1;
        row.tone = tone;
        row.section = section;
        if row.text == self.text && row.style == style && !resized {
            return;
        }
        row.text.clone_from(&self.text);
        row.labels.clear();
        match &style {
            RowStyle::Plain => append_labels(&mut row.labels, &row.text, frame, false),
            RowStyle::Bold => append_labels(&mut row.labels, &row.text, frame, true),
            RowStyle::Task {
                marker,
                count,
                indent,
            } => {
                if *indent {
                    row.labels.push(HintLabel {
                        text: " ".to_owned(),
                        key: false,
                    });
                }
                row.labels.push(HintLabel {
                    text: (*marker).to_owned(),
                    key: false,
                });
                let body = marker.len();
                if let Some(count) = count {
                    append_labels(&mut row.labels, &row.text[body..count.start], frame, false);
                    append_labels(&mut row.labels, &row.text[count.clone()], frame, true);
                    append_labels(&mut row.labels, &row.text[count.end..], frame, false);
                } else {
                    append_labels(&mut row.labels, &row.text[body..], frame, false);
                }
            }
        }
        row.sizes.clear();
        row.sizes
            .extend(row.labels.iter().map(|l| frame.hud.hint_label_size(l)));
        if let RowStyle::Task { indent, .. } = style {
            // The marker (and an indented case's spacer before it) fill the marker column.
            let columns = if indent { 2 } else { 1 };
            for size in &mut row.sizes[..columns] {
                size.x = self.marker_width;
            }
        }
        row.style = style;
    }
    fn paint(&self, frame: &Frame<'_>) {
        let scale = hl2_ui::proportional::scale(self.viewport);
        let margin = (MARGIN * scale).trunc();
        let panel = Rect::new(
            self.viewport.x - margin - self.size.x,
            frame.top + margin,
            self.size.x,
            self.size.y,
        );
        let (foreground, background) = frame.hud.hint_colors();
        frame
            .hud
            .draw_hint_card(panel, &[], &[], background, foreground);
        let corner = vec2(panel.x, panel.y);
        for (row, origins) in self.rows[..self.used].iter().zip(&self.origins) {
            let color = match row.tone {
                Tone::Normal => foreground,
                Tone::Warning => WARNING_COLOR,
                Tone::Critical => CRITICAL_COLOR,
                Tone::Flash => FLASH_COLOR,
                Tone::Muted => Color {
                    a: foreground.a * 0.75,
                    ..foreground
                },
                Tone::Faded => Color {
                    a: foreground.a * 0.5,
                    ..foreground
                },
            };
            frame
                .hud
                .draw_hint_labels(corner, &row.labels, origins, color);
        }
    }
}

fn append_labels(out: &mut Vec<HintLabel>, text: &str, frame: &Frame<'_>, bold: bool) {
    if let Some(mut runs) = labels(text, frame.loc, frame.keys) {
        if bold {
            runs.iter_mut().for_each(|label| label.key = true);
        }
        out.append(&mut runs);
    }
}

// Keep %command% keys for the hint formatter.
fn resolve_label<'a>(loc: &'a Localization, label: &'a str) -> &'a str {
    if label.starts_with('#') {
        loc.lookup(label).unwrap_or(label)
    } else {
        label
    }
}
