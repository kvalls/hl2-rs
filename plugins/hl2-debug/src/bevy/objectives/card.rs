//! The objectives card in the retail hint panel's look (`hl2_ui::hud::key_hint`): the header,
//! the capture budget while a profiler records, one row per task active now and, for a moment,
//! the tasks just completed. Row text is refreshed at most ten times a second and a row's labels
//! are rebuilt only when its text changes, so a steady card allocates nothing.
use crate::objectives::hud_text::{self, Urgency, Words};
use crate::objectives::report::Header;
use crate::objectives::world::Profiling;
use crate::objectives::{Phase, Runner};
use glam::{Vec2, vec2};
use hl2_ui::gameui::localize::Localization;
use hl2_ui::hud::WeaponHud;
use hl2_ui::hud::key_hint::{HintLabel, labels};
use source_ui::canvas::{Color, Rect};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_millis(100);
const MAX_TASK_ROWS: usize = 6;
/// How long a completed task stays on the card in the flash color.
pub(super) const FLASH: Duration = Duration::from_millis(1000);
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tone {
    #[default]
    Normal,
    Warning,
    Critical,
    Flash,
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

#[derive(Default)]
struct Row {
    text: String,
    labels: Vec<HintLabel>,
    sizes: Vec<Vec2>,
    tone: Tone,
}

/// What one frame's card shows.
pub(super) struct Frame<'a> {
    pub runner: &'a Runner,
    pub profiling: &'a Profiling,
    pub recent: &'a [(usize, Instant)],
    pub now: Instant,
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
    used: usize,
    text: String,
    progress: String,
    origins: Vec<Vec<Vec2>>,
    size: Vec2,
    viewport: Vec2,
    refreshed: Option<Instant>,
    signature: Option<(Phase, usize, usize, usize)>,
}

impl Card {
    pub fn draw(&mut self, frame: &Frame<'_>) {
        let Some(session) = frame.runner.session() else {
            return;
        };
        let viewport = frame.hud.canvas.screen_size();
        let header = session.header(frame.now);
        let active = session.active_tasks(frame.now).count();
        let signature = (header.phase, header.closed, active, frame.recent.len());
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
        let urgency = hud_text::header(&mut self.text, words, &session.plan().title, header);
        self.row(frame, urgency.into(), resized);
        let deadline = header.deadline;
        let budget = session.plan().trace_budget_mb;
        hud_text::recording(&mut self.text, words, frame.profiling, deadline, budget);
        if !self.text.is_empty() {
            self.row(frame, Tone::Normal, resized);
        }
        for (shown, task) in session.active_tasks(frame.now).enumerate() {
            if shown == MAX_TASK_ROWS {
                self.text.clear();
                let _ = write!(
                    self.text,
                    "+{}",
                    session.active_tasks(frame.now).count() - shown
                );
                self.row(frame, Tone::Normal, resized);
                break;
            }
            hud_text::progress(&mut self.progress, task.progress, task.remaining);
            self.label(frame, task.label, task.optional);
            if !self.progress.is_empty() {
                let _ = write!(self.text, "   {}", self.progress);
            }
            self.row(frame, Urgency::of(task.remaining).into(), resized);
        }
        for &(task, _) in frame.recent {
            self.label(frame, &session.task(task).label, false);
            let _ = write!(self.text, "   {}", words.done);
            self.row(frame, Tone::Flash, resized);
        }
        let rows = self.rows[..self.used].iter().map(|r| r.sizes.as_slice());
        let scale = hl2_ui::proportional::scale(self.viewport);
        let pad = vec2(INSET * scale, INSET * scale).trunc();
        self.size = hud_text::layout(rows, pad, (ROW_GAP * scale).trunc(), &mut self.origins);
    }
    /// A task's label into `text`: an installed `#token` resolved, `%command%`s kept for the
    /// hint formatter.
    fn label(&mut self, frame: &Frame<'_>, label: &str, optional: bool) {
        self.text.clear();
        if optional {
            let _ = write!(self.text, "({}) ", frame.words.optional);
        }
        let resolved = match label.strip_prefix('#') {
            Some(_) => frame.loc.lookup(label).unwrap_or(label),
            None => label,
        };
        self.text.push_str(resolved);
    }
    /// Takes `text` as the next row; its labels are rebuilt only when the text changed.
    fn row(&mut self, frame: &Frame<'_>, tone: Tone, resized: bool) {
        if self.rows.len() == self.used {
            self.rows.push(Row::default());
        }
        let row = &mut self.rows[self.used];
        self.used += 1;
        row.tone = tone;
        if row.text == self.text && !resized {
            return;
        }
        row.text.clone_from(&self.text);
        row.labels = labels(&row.text, frame.loc, frame.keys).unwrap_or_default();
        row.sizes.clear();
        row.sizes
            .extend(row.labels.iter().map(|l| frame.hud.hint_label_size(l)));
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
            };
            frame
                .hud
                .draw_hint_labels(corner, &row.labels, origins, color);
        }
    }
}
