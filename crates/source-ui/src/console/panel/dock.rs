//! The panel without its dialog (SDK `CConsolePanel` outside a `CConsoleDialog`): the history,
//! the entry and the Submit button fill an area the app chooses and paints. Output, command
//! line and history are the dialog's own, and its placement stays as it is.
use super::{mouse::WordAnchor, ConsolePanel, Rect};

impl ConsolePanel {
    /// Shows the panel in `area` (canvas pixels), or in its dialog again with `None`. Changing
    /// between them ends what the pointer was doing in the other.
    pub fn set_dock(&mut self, area: Option<Rect>) {
        if self.dock.is_some() != area.is_some() {
            self.placement.end();
            self.dismiss_clipboard_menu();
            self.editor.end_drag();
            self.selecting = false;
            self.entry_selecting = false;
            self.drag_word = WordAnchor::None;
        }
        self.dock = area;
    }

    pub fn docked(&self) -> bool {
        self.dock.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::console::panel::test_helpers::Nothing;
    use crate::console::panel::tests::SCALING;
    use crate::console::panel::{Action, Level};
    use crate::input::{Input, Key};
    use glam::{vec2, Vec2};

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
        panel.set_dock(Some(area));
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
    fn a_docked_panel_types_submits_and_selects_its_output() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        panel.print(&canvas, Level::Normal, "hello world");
        panel.set_dock(Some(Rect::new(0., 0., canvas.width(), 200.)));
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
}
