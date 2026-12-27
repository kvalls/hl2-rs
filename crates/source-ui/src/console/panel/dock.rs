//! The panel without its dialog (SDK `CConsolePanel` outside a `CConsoleDialog`): the history,
//! the entry and the Submit button fill an area the app chooses and paints. Output, command
//! line and history are the dialog's own, and its placement stays as it is.
use super::{mouse::WordAnchor, ConsolePanel, DialogLayout, HistoryView, Rect};
use super::{CONSOLE_ROW, HISTORY_PAD};
use crate::canvas::Canvas;

/// Output rows a docked panel shows.
const DOCKED_ROWS: usize = 5;
/// The most lines its completion list takes, command help included.
pub(super) const DOCKED_COMPLETION_ROWS: usize = 3;

/// Where a panel without its dialog is, and how much of it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    /// In canvas pixels.
    pub area: Rect,
    /// Only the newest output, to look at: no entry, Submit button, scroll bar or popup.
    pub log_only: bool,
}

impl ConsolePanel {
    /// Shows the panel docked, or in its dialog again with `None`. Changing between them, or
    /// between all of it and its log, ends what the pointer was doing.
    pub fn set_dock(&mut self, dock: Option<Dock>) {
        let log_only = dock.is_some_and(|dock| dock.log_only);
        if self.dock.is_some() != dock.is_some() || self.log_only() != log_only {
            self.placement.end();
            self.dismiss_clipboard_menu();
            self.editor.end_drag();
            self.selecting = false;
            self.entry_selecting = false;
            self.drag_word = WordAnchor::None;
            if log_only {
                self.scroll = 0;
                self.selection = None;
            }
        }
        self.dock = dock;
    }

    pub(super) fn log_only(&self) -> bool {
        self.dock.is_some_and(|dock| dock.log_only)
    }

    pub fn docked(&self) -> bool {
        self.dock.is_some()
    }

    /// How tall an area it needs, in canvas pixels; less for its log alone.
    pub fn docked_height(&self, canvas: &Canvas, log_only: bool) -> f32 {
        let rows = DOCKED_ROWS as f32 * CONSOLE_ROW + 2. * HISTORY_PAD;
        DialogLayout::docked_height(self.frame(canvas).scale, rows, log_only)
    }

    /// Rows Page Up and Page Down scroll: never past rows not yet seen.
    pub(super) fn page_rows(&self, canvas: &Canvas) -> usize {
        match self.dock {
            Some(_) => HistoryView::new(&self.dialog_layout(canvas)).rows,
            None => 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::panel::test_helpers::Nothing;
    use crate::console::panel::tests::SCALING;
    use crate::console::panel::{Action, Level};
    use crate::input::{Input, Key};
    use glam::{vec2, Vec2};

    fn whole(area: Rect) -> Option<Dock> {
        Some(Dock {
            area,
            log_only: false,
        })
    }

    fn at(point: Vec2, click: bool, held: bool, time: f64) -> Input {
        Input {
            pointer: Some(point),
            click,
            held,
            released: !held,
            time: Some(time),
            ..Default::default()
        }
    }

    #[test]
    fn a_docked_panel_fills_its_area_and_leaves_the_dialog_where_it_was() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        let dialog = panel.dialog_layout(&canvas);
        let area = Rect::new(0., 40., canvas.width(), 200.);
        panel.set_dock(whole(area));
        let docked = panel.dialog_layout(&canvas);
        for control in [docked.history, docked.entry, docked.submit] {
            let r = docked.canvas(control);
            assert!(r.w > 0. && r.h > 0., "{r:?}");
            assert!(area.contains(vec2(r.x, r.y)) && area.contains(vec2(r.x + r.w, r.y + r.h)));
        }
        // Where the dialog has its caption and grips, a drag moves nothing.
        panel.input(&canvas, &at(vec2(2., 42.), true, true, 1.), &Nothing);
        panel.input(&canvas, &at(vec2(90., 90.), false, true, 1.1), &Nothing);
        panel.input(&canvas, &at(vec2(90., 90.), false, false, 1.2), &Nothing);
        assert!(!panel.placement.take_changed());
        panel.set_dock(None);
        assert_eq!(panel.dialog_layout(&canvas), dialog);
    }

    #[test]
    fn its_height_shows_five_rows_on_every_screen() {
        for (w, h) in [(640., 480.), (1280., 720.), (1920., 1080.), (3456., 2168.)] {
            let canvas = Canvas::default();
            canvas.resize(w, h);
            let mut panel = ConsolePanel::new(SCALING);
            for log_only in [false, true] {
                let height = panel.docked_height(&canvas, log_only);
                let area = Rect::new(0., 7., canvas.width(), height);
                panel.set_dock(Some(Dock { area, log_only }));
                let layout = panel.dialog_layout(&canvas);
                assert_eq!(HistoryView::new(&layout).rows, DOCKED_ROWS, "{w}x{h}");
            }
            let [whole, log] = [false, true].map(|log| panel.docked_height(&canvas, log));
            assert!(log < whole, "{log} {whole}");
        }
    }

    #[test]
    fn a_docked_panel_types_submits_and_selects_its_output() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        panel.print(&canvas, Level::Normal, "hello world");
        panel.set_dock(whole(Rect::new(0., 0., canvas.width(), 200.)));
        let typed = Input {
            text: "echo hi".into(),
            keys: [Key::Enter].into_iter().collect(),
            ..Default::default()
        };
        assert_eq!(
            panel.input(&canvas, &typed, &Nothing),
            Action::Submit {
                line: "echo hi".into(),
                clicked: false
            }
        );
        let layout = panel.dialog_layout(&canvas);
        let row = layout.canvas(layout.history);
        let start = vec2(row.x + 4. * layout.scale, row.y + 8. * layout.scale);
        panel.input(&canvas, &at(start, true, true, 1.), &Nothing);
        let end = vec2(row.x + row.w * 0.5, start.y);
        panel.input(&canvas, &at(end, false, true, 1.1), &Nothing);
        panel.input(&canvas, &at(end, false, false, 1.2), &Nothing);
        assert_eq!(panel.selected_text().as_deref(), Some("hello world"));
    }

    #[test]
    fn its_log_alone_shows_the_newest_lines_and_nothing_to_press() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        for n in 0..50 {
            panel.print(&canvas, Level::Normal, format!("line {n}"));
        }
        let area = Rect::new(0., 0., canvas.width(), 200.);
        panel.set_dock(whole(area));
        panel.scroll = 9;
        panel.set_dock(Some(Dock {
            area,
            log_only: true,
        }));
        assert_eq!(panel.scroll, 0);
        let layout = panel.dialog_layout(&canvas);
        for control in [layout.entry, layout.submit, layout.close] {
            assert!(control.w < 0. && control.h < 0.);
        }
    }
}
