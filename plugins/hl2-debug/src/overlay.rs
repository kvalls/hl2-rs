//! Shared developer overlay painter. Fonts are supplied by the host.
use crate::geometry::movement::{Ink, Line};
use crate::geometry::{Details, Outline, Shape};
use glam::{Vec2, vec2};
use source_ui::{
    canvas::{Canvas, Color, WHITE},
    console::panel::CONSOLE_ROW,
    font::FontFace,
};
/// Sizes in layout units; `OverlayPainter::scale` maps them to canvas pixels.
/// The developer console's text size and row height, and where in a row the baseline is.
pub const TEXT: f32 = 12.;
pub const ROW: f32 = CONSOLE_ROW;
pub const BASELINE: f32 = 11.;
const TITLE: f32 = 14.;
/// Space left of the text, and above and below the rows of a panel.
const LEFT: f32 = 14.;
const PAD: f32 = 4.;
const LABEL: f32 = 10.;
const GREY: Color = Color::new(0.784, 0.784, 0.784, 1.);
/// Behind a header or a panel across the canvas.
pub const PANEL_BACKING: Color = Color::new(0.025, 0.045, 0.07, 0.88);
/// An NPC's hitboxes, under the crosshair and elsewhere.
const HITBOX: Color = Color::new(1., 0.15, 0.1, 1.);
const HITBOX_DIM: Color = Color::new(0.75, 0.08, 0.05, 0.6);
/// Behind a list that lies over a panel: a little paler, so it stands out.
pub const POPUP_BACKING: Color = Color::new(0.1, 0.135, 0.18, 1.);
/// Behind the row or tab a panel's cursor is on.
pub const PANEL_CURSOR: Color = Color::new(0.85, 0.55, 0.15, 0.45);
const PROFILING_COLOR: Color = Color::new(0.45, 0.85, 0.95, 1.);
pub struct OverlayPainter<'a> {
    pub canvas: &'a Canvas,
    pub font: Option<&'a FontFace>,
    /// Canvas pixels per layout unit, as in the console.
    pub scale: f32,
}

/// Joins lines into rows no wider than `limit`, in order; the first one stays alone.
fn packed(lines: &[String], limit: f32, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let line = line.trim();
        let joined = rows.last().filter(|_| n > 1);
        let joined = joined.map(|row| format!("{row}  |  {line}"));
        match joined.filter(|row| width(row) <= limit) {
            Some(row) => *rows.last_mut().expect("a row") = row,
            None => rows.push(line.to_owned()),
        }
    }
    rows
}

/// Shortens the two ends of a row until they `fit`: the left one to its last part, then the
/// right one from its start.
fn apart<'a>(
    left: &'a str,
    mut right: &'a str,
    fit: impl Fn(&str, &str) -> bool,
) -> (&'a str, &'a str) {
    if right.is_empty() || fit(left, right) {
        return (left, right);
    }
    let left = left.rsplit("  /  ").next().unwrap_or(left);
    while !right.is_empty() && !fit(left, right) {
        right = right.split_once("  |  ").map_or("", |(_, rest)| rest);
    }
    (left, right)
}

impl OverlayPainter<'_> {
    /// The developer overlay's header, with `profiling` rows below it, and its footer.
    /// Returns the height the overlay occupies at the top of the canvas.
    pub fn draw_debug(&self, text: &DeveloperText, profiling: &[String]) -> f32 {
        let colors = [WHITE, GREY, GREY, Color::from_rgba(240, 180, 90, 255)];
        let header = self.panel(0., text.header.len() + profiling.len(), PANEL_BACKING);
        let (first, corner) = self.first_row(text);
        self.row(first, 0., 0, TITLE, WHITE);
        if !corner.is_empty() {
            let end = self.canvas.width() - LEFT * self.scale;
            let start = end - self.width(corner, TEXT);
            let baseline = (PAD + BASELINE) * self.scale;
            self.text(corner, vec2(start, baseline), TEXT, GREY);
        }
        for (row, (line, color)) in text.header.iter().zip(colors).enumerate().skip(1) {
            self.row(line, 0., row, TEXT, color);
        }
        for (row, line) in profiling.iter().enumerate() {
            self.row(line, 0., text.header.len() + row, TEXT, PROFILING_COLOR);
        }
        if !text.footer.is_empty() {
            let top = self.canvas.height() - self.footer_height(text);
            self.panel(top, text.footer.len(), PANEL_BACKING);
            for (row, line) in text.footer.iter().enumerate() {
                self.row(line, top, row, TEXT, WHITE);
            }
        }
        header
    }

    /// The height of the developer overlay's footer; 0 without one.
    pub fn footer_height(&self, text: &DeveloperText) -> f32 {
        match text.footer.len() {
            0 => 0.,
            rows => self.panel_height(rows),
        }
    }

    /// The first row's left and right text, shortened until they are apart.
    fn first_row<'a>(&self, text: &'a DeveloperText) -> (&'a str, &'a str) {
        let title = text.header.first().map_or("", String::as_str);
        let room = self.canvas.width() - 2. * LEFT * self.scale;
        let gap = 2. * LEFT * self.scale;
        apart(title, &text.corner, |left, right| {
            self.width(left, TITLE) + gap + self.width(right, TEXT) <= room
        })
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        self.font
            .map_or(0., |font| font.width_em(text, self.em(size)))
    }

    fn panel_height(&self, rows: usize) -> f32 {
        ((rows as f32 * ROW + 2. * PAD) * self.scale).round()
    }

    /// The backing of `rows` rows across the canvas from `top`; returns its height.
    fn panel(&self, top: f32, rows: usize, color: Color) -> f32 {
        let height = self.panel_height(rows);
        self.canvas
            .rectangle(0., top, self.canvas.width(), height, color);
        height
    }

    /// The text of row `row` of the panel at `top`.
    fn row(&self, line: &str, top: f32, row: usize, size: f32, color: Color) {
        let y = PAD + row as f32 * ROW + BASELINE;
        self.text(
            line,
            vec2(0., top) + vec2(LEFT, y) * self.scale,
            size,
            color,
        );
    }

    /// `line` from its baseline at `origin` (canvas pixels).
    fn text(&self, line: &str, origin: Vec2, size: f32, color: Color) {
        if let Some(font) = self.font {
            font.draw_baseline(line, origin, self.em(size), 1., color);
        }
    }

    fn em(&self, size: f32) -> f32 {
        (size * self.scale).floor()
    }

    fn draw_debug_lines_panel(&self, lines: &[String], top: f32) -> f32 {
        let height = self.panel(top, lines.len(), PANEL_BACKING);
        for (i, line) in lines.iter().enumerate() {
            let color = if i + 1 == lines.len() {
                Color::from_rgba(240, 180, 90, 255)
            } else if i == 0 {
                WHITE
            } else {
                GREY
            };
            self.row(line, top, i, TEXT, color);
        }
        top + height
    }

    /// Draws the live viewmodel tuning values with their top edge at `top`; returns the bottom
    /// edge.
    pub fn draw_viewmodel_debug(&self, lines: &[String], top: f32) -> f32 {
        self.draw_debug_lines_panel(lines, top)
    }

    /// Draws the live background visual debug values with their top edge at `top`; returns the bottom
    /// edge.
    pub fn draw_background_debug(&self, lines: &[String], top: f32) -> f32 {
        self.draw_debug_lines_panel(lines, top)
    }

    /// `debug_geometry`: outlines over the world, orange for brushes, cyan for props, yellow for
    /// NPCs with red hitboxes, bright under the crosshair.
    pub fn draw_outlines(&self, outlines: &[Outline]) {
        // Far ones first, so what is under the crosshair ends on top.
        for outline in outlines.iter().rev() {
            let (colour, width) = match outline.focus {
                true => (highlight(outline.shape, 1.), 2. * self.scale),
                false => (dim(outline.shape, 0.5), self.scale.max(1.)),
            };
            for &[a, b] in &outline.segments {
                self.line(a, b, width, colour);
            }
            let red = if outline.focus { HITBOX } else { HITBOX_DIM };
            for &[a, b] in &outline.hitboxes {
                self.line(a, b, self.scale.max(1.), red);
            }
        }
        for outline in outlines.iter().rev() {
            if let Some((at, text)) = &outline.label {
                let origin = *at + vec2(2., LABEL) * self.scale;
                self.text(text, origin, LABEL, dim(outline.shape, 1.));
            }
        }
    }

    /// `debug_geometry 3`: nodes, links, NPC boxes and what they meet, what ended a move by name.
    pub fn draw_movement(&self, lines: &[Line], labels: &[(Vec2, String)]) {
        for line in lines {
            let [r, g, b] = ink(line.ink);
            let width = match line.ink {
                Ink::Stopped => 3.,
                Ink::Touching | Ink::Npc => 2.,
                _ => 1.,
            };
            let [from, to] = line.ends;
            let colour = Color::new(r, g, b, line.alpha);
            self.line(from, to, (width * self.scale).max(1.), colour);
        }
        let [r, g, b] = ink(Ink::Stopped);
        for (at, text) in labels {
            let origin = *at + vec2(2., LABEL) * self.scale;
            self.text(text, origin, LABEL, Color::new(r, g, b, 1.));
        }
    }

    /// A contour over the world, dark on both sides so that it shows on any ground.
    pub fn draw_contour(&self, segments: &[[Vec2; 2]], [r, g, b]: [f32; 3]) {
        for (width, colour) in [
            (3., Color::new(0., 0., 0., 0.55)),
            (1., Color::new(r, g, b, 1.)),
        ] {
            for &[from, to] in segments {
                self.line(from, to, width * self.scale.max(1.), colour);
            }
        }
    }

    /// A name over something in the world, centred on `at`.
    pub fn draw_tag(&self, name: &str, at: Vec2, [r, g, b]: [f32; 3]) {
        self.centred(name, at, TITLE, Color::new(r, g, b, 1.));
    }

    /// What someone is doing, under their name (`draw_tag` at the same place), gently pulsing.
    pub fn draw_status(&self, text: &str, at: Vec2, [r, g, b]: [f32; 3], seconds: f64) {
        let pulse = 0.75 + 0.25 * (seconds * 4.).sin() as f32;
        let at = at + Vec2::Y * ROW * self.scale;
        self.centred(text, at, LABEL, Color::new(r, g, b, pulse));
    }

    fn centred(&self, text: &str, at: Vec2, size: f32, color: Color) {
        let Some(font) = self.font else { return };
        let start = at - vec2(font.width(text, self.em(size)) / 2., 0.);
        let shadow = Color::new(0., 0., 0., 0.8);
        self.text(text, start + self.scale.max(1.), size, shadow);
        self.text(text, start, size, color);
    }

    /// `debug_geometry`'s panel: what is under the crosshair, across the canvas with its lower
    /// edge at `bottom`, above the developer overlay's footer or where that would be. Returns its top edge.
    pub fn draw_details(&self, details: &Details, bottom: f32) -> f32 {
        let Some(font) = self.font else {
            return bottom;
        };
        let limit = self.canvas.width() - 2. * LEFT * self.scale;
        let em = self.em(TEXT);
        let rows = packed(&details.lines, limit, |text| font.width_em(text, em));
        let top = bottom - self.panel_height(rows.len());
        self.panel(top, rows.len(), PANEL_BACKING);
        for (n, text) in rows.iter().enumerate() {
            let colour = match n {
                0 => highlight(details.shape, 1.),
                _ => WHITE,
            };
            self.row(text, top, n, TEXT, colour);
        }
        top
    }

    fn line(&self, a: Vec2, b: Vec2, width: f32, colour: Color) {
        let side = (b - a).perp().normalize_or_zero() * (width / 2.);
        self.canvas
            .polygon([a - side, b - side, b + side, a + side].map(|p| (p, colour)));
    }
}

/// The network's colours follow the SDK's `ai_nodes` and `ai_show_connect`, lighter where those
/// would not show on a dark map.
fn ink(ink: Ink) -> [f32; 3] {
    match ink {
        Ink::Ground => [0., 0.9, 0.3],
        Ink::Air => [0.5, 0.85, 1.],
        Ink::Climb => [1., 0.2, 1.],
        Ink::Jump => [0.5, 0.4, 1.],
        Ink::Stale => [0.6, 0.1, 0.1],
        Ink::Off => [0.45, 0.45, 0.45],
        Ink::Npc => [1., 0.95, 0.],
        Ink::Footing => [0.9, 0.9, 0.9],
        Ink::Touching => [1., 0.6, 0.75],
        Ink::Stopped => [1., 0.15, 0.1],
    }
}

fn dim(shape: Shape, alpha: f32) -> Color {
    match shape {
        Shape::Prop(_) => Color::new(0., 0.6, 0.65, alpha),
        Shape::Npc(_) => Color::new(0.7, 0.65, 0., alpha),
        Shape::Brush(_) | Shape::Entity(_) => Color::new(0.75, 0.4, 0., alpha),
    }
}

fn highlight(shape: Shape, alpha: f32) -> Color {
    match shape {
        Shape::Prop(_) => Color::new(0., 0.95, 1., alpha),
        Shape::Npc(_) => Color::new(1., 0.95, 0., alpha),
        Shape::Brush(_) | Shape::Entity(_) => Color::new(1., 0.55, 0., alpha),
    }
}

/// `debug_overlay` with everything, the key hints too.
pub const HINTS: u8 = 2;

/// The developer overlay's text for one frame; empty when it is off.
#[derive(Debug, Default)]
pub struct DeveloperText {
    pub header: Vec<String>,
    /// At the right end of the first header row.
    pub corner: String,
    pub footer: Vec<String>,
}
impl DeveloperText {
    /// Every line, from the top.
    pub fn lines(&self) -> impl Iterator<Item = &String> {
        let corner = Some(&self.corner).filter(|corner| !corner.is_empty());
        let (first, rest) = self.header.split_at(self.header.len().min(1));
        first.iter().chain(corner).chain(rest).chain(&self.footer)
    }
}

/// Snapshot for the developer overlay. The host chooses which diagnostics to sample.
pub struct DeveloperFrame<'a> {
    pub map: &'a str,
    pub triangles: usize,
    pub textures: u64,
    pub entities: usize,
    pub flying: bool,
    pub fps: f64,
    pub friendly_fire: bool,
    /// Player feet origin (what `setpos` sets); retail `getpos` prints the eye instead.
    pub feet: [f32; 3],
    /// View pitch and yaw in degrees, in Source's `setang` convention (positive pitch looks down).
    pub angles: [f32; 2],
    pub frame_ms: f64,
    pub materials: usize,
    pub colliders: usize,
    pub bodies: usize,
}
impl DeveloperFrame<'_> {
    fn title(&self) -> String {
        format!("HL2-RS  /  Rust runtime  /  {}", self.map)
    }

    fn statistics(&self) -> String {
        format!(
            "{} triangles  |  {} textures  |  {} entities  |  {}  |  {:.0} fps",
            self.triangles,
            self.textures,
            self.entities,
            if self.flying { "FLY" } else { "WALK" },
            self.fps
        )
    }

    /// `debug_overlay 1`: one row at the top and one at the bottom.
    pub fn minimal(&self) -> DeveloperText {
        DeveloperText {
            header: vec![self.title()],
            corner: self.statistics(),
            footer: vec![location_line(self)],
        }
    }

    /// `debug_overlay 2`: the key hints too, with the developer keys as `config` binds them.
    pub fn with_hints(&self, config: &hl2_ui::config::Config) -> DeveloperText {
        use crate::shortcuts::{LOADOUT, NOCLIP, OVERLAY, SPAWN_MENU, key_label};
        let hint = |command, does: &str| {
            key_label(config, command).map_or_else(String::new, |key| format!(" / {key} {does}"))
        };
        let friendly_fire = if self.friendly_fire { "ON" } else { "off" };
        DeveloperText {
            header: vec![
                self.title(),
                self.statistics(),
                format!(
                    "WASD / click: mouse / Esc pause / tilde console{} / Space,Ctrl vertical in fly",
                    hint(NOCLIP, "fly")
                ),
                format!(
                    "E use / Ctrl crouch / Space jump / R reload / 1-6 / wheel: weapon menu / Q last{}{}{}",
                    hint(LOADOUT, "dev loadout"),
                    hint(OVERLAY, "overlay"),
                    hint(SPAWN_MENU, "NPC spawn")
                ),
            ],
            corner: String::new(),
            footer: vec![
                format!("Player hurts friendlies: {friendly_fire} (spawn menu options, debug)"),
                location_line(self),
            ],
        }
    }
}

/// What a profiler is doing, as F1 names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfilerState {
    /// Waiting for gameplay (and, for stage samples, the warm-up after it).
    Idle,
    Profiling,
    /// Its sample buffer is full; later frames are not measured.
    Finished,
}
impl ProfilerState {
    fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Profiling => "profiling",
            Self::Finished => "finished",
        }
    }
}
/// The `--profile` stage recorder.
pub struct StageProfiler {
    pub state: ProfilerState,
    pub elapsed: std::time::Duration,
    pub frames: usize,
}
/// A trace, written from the first gameplay frame.
pub struct TraceProfiler {
    pub state: ProfilerState,
    pub elapsed: std::time::Duration,
    /// Bytes written so far; `None` before it starts or when the file is unknown.
    pub bytes: Option<u64>,
}
/// Header rows for the profilers this run has; none when it has none.
pub fn profiling_lines(stages: Option<StageProfiler>, trace: Option<TraceProfiler>) -> Vec<String> {
    let stages = stages.map(|s| {
        format!(
            "Profile (--profile): {}  {}  |  {} frames",
            s.state.label(),
            elapsed_text(s.elapsed),
            s.frames
        )
    });
    let trace = trace.map(|t| {
        let size = match (t.state, t.bytes) {
            (ProfilerState::Idle, _) => "starts with gameplay".to_owned(),
            (_, Some(bytes)) => size_text(bytes),
            (_, None) => "size unknown (TRACE_CHROME not set)".to_owned(),
        };
        format!(
            "Trace (trace-chrome): {}  {}  |  {size}",
            t.state.label(),
            elapsed_text(t.elapsed)
        )
    });
    stages.into_iter().chain(trace).collect()
}
/// `hh:mm:ss.SSS`.
fn elapsed_text(elapsed: std::time::Duration) -> String {
    let millis = elapsed.as_millis();
    let (hours, minutes) = (millis / 3_600_000, millis / 60_000 % 60);
    let (seconds, millis) = (millis / 1000 % 60, millis % 1000);
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}
/// KB below a megabyte, MB below a gigabyte, then GB (1024-based).
fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let bytes = bytes as f64;
    if bytes < KB * KB {
        format!("{:.1} KB", bytes / KB)
    } else if bytes < KB * KB * KB {
        format!("{:.1} MB", bytes / (KB * KB))
    } else {
        format!("{:.2} GB", bytes / (KB * KB * KB))
    }
}

/// Where the feet are, as `getpos_feet` prints it (paste-ready for `setpos`), and the
/// frame's physics and material counts.
fn location_line(frame: &DeveloperFrame<'_>) -> String {
    let [pitch, yaw] = frame.angles;
    let frame_ms = if frame.frame_ms > 0. {
        frame.frame_ms
    } else {
        0.
    };
    format!(
        "{}  |  {frame_ms:05.2} ms  |  {} materials / {} colliders / {} bodies",
        hl2_ui::console::getpos_text(frame.feet, pitch, yaw),
        frame.materials,
        frame.colliders,
        frame.bodies
    )
}

/// Where `debug_overlay` is saved, so it stays as the player left it across runs. Earlier builds
/// saved whether the overlay, with its hints, was shown.
const LEVEL_SETTING: &str = "developer_overlay";

/// The level a saved or scripted value stands for.
pub fn level_of(value: &serde_json::Value) -> Option<u8> {
    match value {
        serde_json::Value::Bool(shown) => Some(if *shown { HINTS } else { 0 }),
        _ => (0..=HINTS).find(|&level| value.as_f64() == Some(f64::from(level))),
    }
}

/// The saved `debug_overlay`.
pub fn level(config: &hl2_ui::config::Config) -> u8 {
    let saved = &config.extensions;
    let shown = saved.bool(LEVEL_SETTING).map(serde_json::Value::from);
    let number = || saved.f32(LEVEL_SETTING).map(serde_json::Value::from);
    shown
        .or_else(number)
        .and_then(|value| level_of(&value))
        .unwrap_or(0)
}

/// Saves `debug_overlay`, keeping an open Options dialog from undoing it.
pub fn save_level(console: &mut hl2_ui::console::Console, level: u8) {
    let level = f32::from(level);
    console.config.extensions.set_f32(LEVEL_SETTING, level);
    console
        .options
        .sync_extension_number(|config| &mut config.extensions, LEVEL_SETTING, level);
    let _ = console.config.save();
}

#[cfg(test)]
mod level_tests {
    use super::{HINTS, level, save_level};
    use hl2_ui::config::Config;

    #[test]
    fn the_level_survives_a_save_and_load_and_an_old_choice_still_counts() {
        let mut console = hl2_ui::console::Console::default();
        assert_eq!(level(&console.config), 0);
        save_level(&mut console, 1);
        let text = serde_json::to_string(&console.config).expect("save");
        let loaded: Config = serde_json::from_str(&text).expect("load");
        assert_eq!(level(&loaded), 1);
        for (shown, expected) in [(true, HINTS), (false, 0)] {
            let mut old = Config::default();
            old.extensions.set_bool("developer_overlay", shown);
            assert_eq!(level(&old), expected);
        }
        let plain = serde_json::to_value(Config::default()).expect("save");
        assert!(
            plain.get("extensions").is_none(),
            "nothing extra in files without it"
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn overlays_take_the_same_small_share_of_every_screen() {
        for (w, h) in [(1280., 720.), (1920., 1080.), (3456., 2168.)] {
            let console = hl2_ui::console::Console::default();
            console.canvas.resize(w, h);
            let painter = crate::painter(&console);
            let share = |text| (painter.draw_debug(&text, &[]) + painter.footer_height(&text)) / h;
            let full = share(frame(8.).with_hints(&console.config));
            assert!((0.12..0.15).contains(&full), "{w}x{h}: {full}");
            let minimal = share(frame(8.).minimal());
            assert!(minimal < full / 2., "{w}x{h}: {minimal}");
        }
    }

    use super::{
        DeveloperFrame, ProfilerState, StageProfiler, TraceProfiler, apart, profiling_lines,
    };
    use std::time::Duration;

    fn frame(frame_ms: f64) -> DeveloperFrame<'static> {
        DeveloperFrame {
            map: "d1_canals_01a",
            triangles: 1,
            textures: 2,
            entities: 3,
            flying: false,
            fps: 80.,
            friendly_fire: false,
            feet: [360.5, 6259.75, -33.25],
            angles: [4.5, 61.25],
            frame_ms,
            materials: 4,
            colliders: 5,
            bodies: 6,
        }
    }

    #[test]
    fn the_minimal_overlay_is_one_row_at_each_end_without_hints() {
        let console = crate::ui_tests::console();
        let (minimal, full) = (frame(8.).minimal(), frame(8.).with_hints(&console.config));
        assert_eq!((minimal.header.len(), minimal.footer.len()), (1, 1));
        assert_eq!(full.lines().count(), 6);
        assert!(
            minimal
                .lines()
                .eq(full.lines().take(2).chain(full.footer.last()))
        );
    }

    #[test]
    fn the_hints_name_the_keys_as_bound() {
        let mut console = crate::ui_tests::console();
        let hints = |console: &hl2_ui::console::Console| {
            frame(8.).with_hints(&console.config).header[2..].join("\n")
        };
        let text = hints(&console);
        for hint in ["/ F2 fly /", "/ F3 dev loadout / F1 overlay / F4 NPC spawn"] {
            assert!(text.contains(hint), "{hint}: {text}");
        }
        console.submit("bind n debug_noclip; unbind F4");
        let text = hints(&console);
        assert!(
            text.contains("/ N fly /") && text.ends_with("F1 overlay"),
            "{text}"
        );
    }

    #[test]
    fn the_ends_of_the_first_row_stay_apart() {
        let text = frame(8.).minimal();
        let (title, corner) = (&text.header[0], &text.corner);
        let ends = |limit: usize| apart(title, corner, |a, b| a.len() + 2 + b.len() <= limit);
        assert_eq!(ends(200), (title.as_str(), corner.as_str()));
        assert_eq!(ends(80).0, "d1_canals_01a");
        assert_eq!(ends(80).1, corner);
        assert_eq!(ends(35), ("d1_canals_01a", "WALK  |  80 fps"));
        assert_eq!(ends(22), ("d1_canals_01a", "80 fps"));
        assert_eq!(ends(18), ("d1_canals_01a", ""));
    }

    #[test]
    fn profiling_rows_show_state_time_and_size_only_for_running_profilers() {
        assert!(profiling_lines(None, None).is_empty());
        let lines = profiling_lines(
            Some(StageProfiler {
                state: ProfilerState::Profiling,
                elapsed: Duration::from_millis(3_723_045),
                frames: 8192,
            }),
            Some(TraceProfiler {
                state: ProfilerState::Profiling,
                elapsed: Duration::from_millis(61_500),
                bytes: Some(3 * 1024 * 1024 * 1024 / 2),
            }),
        );
        assert_eq!(
            lines,
            [
                "Profile (--profile): profiling  01:02:03.045  |  8192 frames",
                "Trace (trace-chrome): profiling  00:01:01.500  |  1.50 GB",
            ]
        );
        let trace = |state, bytes| {
            profiling_lines(
                None,
                Some(TraceProfiler {
                    state,
                    elapsed: Duration::ZERO,
                    bytes,
                }),
            )
        };
        assert_eq!(
            trace(ProfilerState::Profiling, None),
            [
                "Trace (trace-chrome): profiling  00:00:00.000  |  size unknown (TRACE_CHROME not set)"
            ]
        );
        assert_eq!(
            trace(ProfilerState::Idle, None),
            ["Trace (trace-chrome): idle  00:00:00.000  |  starts with gameplay"]
        );
    }

    #[test]
    fn details_share_rows_while_they_fit() {
        let lines = [
            "brush 1 0 0 0",
            "  under it",
            "  +x a",
            "  -x b",
            "  +y cccc",
        ];
        let lines = lines.map(str::to_owned);
        let rows = super::packed(&lines, 20., |text| text.len() as f32);
        assert_eq!(
            rows,
            ["brush 1 0 0 0", "under it  |  +x a", "-x b  |  +y cccc"]
        );
    }

    #[test]
    fn sizes_switch_units_at_each_1024_step() {
        assert_eq!(super::size_text(512), "0.5 KB");
        assert_eq!(super::size_text(5 * 1024 * 1024 + 512 * 1024), "5.5 MB");
        assert_eq!(super::size_text(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn the_last_line_names_the_feet_as_getpos_feet_prints_it() {
        let text = frame(12.5).with_hints(&Default::default());
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 6);
        assert!(
            lines[5].starts_with(
                "setpos 360.500000 6259.750000 -33.250000; setang 4.500000 61.250000 0  |  12.50 ms"
            ),
            "{}",
            lines[5]
        );
    }

    #[test]
    fn frame_ms_zero_pads_single_digit_values_to_keep_footer_aligned() {
        let footer = |frame_ms| frame(frame_ms).minimal().footer.pop().expect("footer");
        for (value, expected) in [
            (0.3, "  |  00.30 ms  |  "),
            (8.33, "  |  08.33 ms  |  "),
            (12.5, "  |  12.50 ms  |  "),
            (0.0, "  |  00.00 ms  |  "),
            (-0.0, "  |  00.00 ms  |  "),
            (-5.0, "  |  00.00 ms  |  "),
            (f64::NAN, "  |  00.00 ms  |  "),
            (123.45, "  |  123.45 ms  |  "),
        ] {
            let line = footer(value);
            assert!(
                line.contains(expected),
                "frame_ms={value:?}: expected {expected:?} in {line:?}"
            );
        }
        let anchor = "  |  4 materials";
        let offset = |value| footer(value).find(anchor).expect("materials offset");
        assert_eq!(offset(0.3), offset(12.5));
        assert_eq!(offset(8.33), offset(12.5));
    }
}
