//! The console's TextEntry clipboard menu, using the completion popup painter.
use super::{Canvas, Completion, ConsolePanel, Rect, Theme, CONSOLE_ROW};
use crate::{console::complete::Completer, input::Input, widgets::ButtonTracker};
use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edit {
    Cut,
    Copy,
    Paste,
}

const EDIT_ROWS: [Edit; 3] = [Edit::Cut, Edit::Copy, Edit::Paste];

pub(super) struct ClipboardMenu {
    anchor: Vec2,
    highlighted: Option<Edit>,
    buttons: ButtonTracker<Edit>,
}

fn anchored(cursor: f32, size: f32, screen: f32) -> f32 {
    let start = if cursor + size <= screen {
        cursor
    } else {
        cursor - size
    };
    start.clamp(0., (screen - size).max(0.))
}

fn row_at(rect: Rect, scale: f32, point: Vec2) -> Option<Edit> {
    let y = (point.y - rect.y) / scale - 2.;
    if !rect.contains(point) || y < 0. {
        return None;
    }
    EDIT_ROWS.get((y / CONSOLE_ROW) as usize).copied()
}

impl ConsolePanel {
    /// The host supplies the three installed TextEntry labels in Cut, Copy, Paste order.
    pub fn set_clipboard_menu_labels(&mut self, labels: [String; 3]) {
        self.clipboard_labels = labels;
    }

    pub fn clipboard_menu_open(&self) -> bool {
        self.clipboard_menu.is_some()
    }

    /// Whether releasing the left button here activates Paste.
    pub fn clipboard_paste_at(&self, canvas: &Canvas, point: Option<Vec2>) -> bool {
        self.clipboard_menu
            .as_ref()
            .is_some_and(|menu| menu.buttons.is_pressed(Edit::Paste))
            && self
                .clipboard_menu_bounds(canvas)
                .zip(point)
                .is_some_and(|(rect, point)| {
                    row_at(rect, self.dialog_layout(canvas).scale, point) == Some(Edit::Paste)
                })
    }

    pub fn dismiss_clipboard_menu(&mut self) -> bool {
        self.clipboard_menu.take().is_some()
    }

    /// The input field accepts context clicks while the window is not being moved.
    pub fn clipboard_menu_target(&self, canvas: &Canvas, point: Vec2) -> bool {
        let layout = self.dialog_layout(canvas);
        !self.placement.active() && layout.canvas(layout.entry).contains(point)
    }

    pub fn clipboard_menu_bounds(&self, canvas: &Canvas) -> Option<Rect> {
        let menu = self.clipboard_menu.as_ref()?;
        let scale = self.dialog_layout(canvas).scale;
        let widest = self
            .clipboard_labels
            .iter()
            .map(|label| self.text_width(label, scale))
            .fold(0., f32::max);
        let width = (widest + 12. * scale).ceil().min(canvas.width());
        let height = (EDIT_ROWS.len() as f32 * CONSOLE_ROW + 4.) * scale;
        Some(Rect::new(
            anchored(menu.anchor.x, width, canvas.width()),
            anchored(menu.anchor.y, height, canvas.height()),
            width,
            height,
        ))
    }

    fn edit_enabled(&self, action: Edit) -> bool {
        action == Edit::Paste || self.editor.selection().is_some()
    }

    pub(super) fn clipboard_input(
        &mut self,
        canvas: &Canvas,
        input: &Input,
        completer: &impl Completer,
    ) -> bool {
        if let Some(anchor) = input
            .pointer
            .filter(|&point| input.right_click && self.clipboard_menu_target(canvas, point))
        {
            self.editor.accept_search();
            self.editor.end_drag();
            self.entry_selecting = false;
            self.selecting = false;
            self.hover = None;
            self.buttons.occlude(input.click || input.held);
            self.clipboard_menu = Some(ClipboardMenu {
                anchor,
                highlighted: None,
                buttons: ButtonTracker::new(),
            });
            return true;
        }
        let Some(rect) = self.clipboard_menu_bounds(canvas) else {
            return false;
        };
        let inside = input.pointer.filter(|p| rect.contains(*p));
        if input.right_click || input.click && inside.is_none() {
            self.dismiss_clipboard_menu();
            return true;
        }
        let scale = self.dialog_layout(canvas).scale;
        let hover = inside
            .and_then(|point| row_at(rect, scale, point))
            .filter(|&action| self.edit_enabled(action));
        let menu = self.clipboard_menu.as_mut().expect("open clipboard menu");
        menu.highlighted = hover;
        if let Some(action) = menu.buttons.update(
            hover,
            input.click || input.held,
            input.click,
            input.released,
        ) {
            match action {
                Edit::Cut => self.copied = self.editor.cut(),
                Edit::Copy => self.copied = self.editor.selected_text().map(str::to_owned),
                Edit::Paste => {
                    if let Some(text) = &input.paste {
                        self.editor.paste(text);
                    }
                }
            }
            self.editor.refresh(completer);
            self.sync_entry_scroll(canvas, false);
            self.entry_interaction = input.time.or(self.entry_interaction);
            self.dismiss_clipboard_menu();
        }
        true
    }

    pub(super) fn clipboard_popup(&self, canvas: &Canvas, theme: &Theme) -> Option<Completion> {
        let rect = self.clipboard_menu_bounds(canvas)?;
        let menu = self.clipboard_menu.as_ref()?;
        let rows = EDIT_ROWS
            .into_iter()
            .zip(&self.clipboard_labels)
            .map(|(action, label)| {
                let color = if self.edit_enabled(action) {
                    theme.text
                } else {
                    theme.text_dull
                };
                vec![(label.clone(), color)]
            })
            .collect();
        Some(Completion {
            rows,
            highlighted: EDIT_ROWS
                .iter()
                .position(|&action| Some(action) == menu.highlighted),
            help_rows: 0,
            rect,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::dialog::Scaling;
    use crate::console::panel::test_helpers::Nothing;
    use glam::vec2;

    const SCALING: Scaling = Scaling {
        dialog_scale: |_| 1.,
        design_height: |size| size.y,
    };

    fn open(panel: &mut ConsolePanel, canvas: &Canvas) {
        let layout = panel.dialog_layout(canvas);
        let entry = layout.canvas(layout.entry);
        panel.input(
            canvas,
            &Input {
                pointer: Some(vec2(entry.x + 2., entry.y + 2.)),
                right_click: true,
                ..Default::default()
            },
            &Nothing,
        );
        assert!(panel.clipboard_menu_open());
    }

    fn choose(panel: &mut ConsolePanel, canvas: &Canvas, row: usize, paste: Option<&str>) {
        let rect = panel.clipboard_menu_bounds(canvas).unwrap();
        let pointer = Some(vec2(
            rect.x + 3.,
            rect.y + 2. + (row as f32 + 0.5) * CONSOLE_ROW,
        ));
        panel.input(
            canvas,
            &Input {
                pointer,
                click: true,
                ..Default::default()
            },
            &Nothing,
        );
        assert!(
            panel.clipboard_menu_open(),
            "press must not activate the item"
        );
        assert_eq!(panel.clipboard_paste_at(canvas, pointer), row == 2);
        assert!(!panel.clipboard_paste_at(canvas, Some(vec2(0., 0.))));
        panel.input(
            canvas,
            &Input {
                pointer,
                released: true,
                paste: paste.map(str::to_owned),
                ..Default::default()
            },
            &Nothing,
        );
    }

    #[test]
    fn menu_preserves_selection_and_acts_on_release() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        panel.set_clipboard_menu_labels(["Cut", "Copy", "Paste"].map(str::to_owned));
        panel.editor.insert("echo 日本");
        panel.editor.select_range(5, 7);
        open(&mut panel, &canvas);
        assert_eq!(panel.editor.selected_text(), Some("日本"));
        choose(&mut panel, &canvas, 1, None);
        assert_eq!(panel.take_copied().as_deref(), Some("日本"));
        assert_eq!(panel.editor.text(), "echo 日本");
        open(&mut panel, &canvas);
        choose(&mut panel, &canvas, 0, None);
        assert_eq!(panel.take_copied().as_deref(), Some("日本"));
        assert_eq!(panel.editor.text(), "echo ");
        open(&mut panel, &canvas);
        choose(&mut panel, &canvas, 0, None);
        assert!(panel.clipboard_menu_open(), "no selection disables Cut");
        choose(&mut panel, &canvas, 1, None);
        assert!(panel.clipboard_menu_open(), "no selection disables Copy");
        choose(&mut panel, &canvas, 2, Some("café"));
        assert_eq!(panel.editor.text(), "echo café");
        assert!(!panel.clipboard_menu_open());
    }

    #[test]
    fn complete_popup_labels_fit_at_multiple_canvas_sizes() {
        let canvas = Canvas::default();
        let scaling = Scaling {
            dialog_scale: |size| (size.y / 720.).max(1.),
            ..SCALING
        };
        let mut panel = ConsolePanel::new(scaling);
        let theme = Theme::default();
        let labels = ["Cut", "Copy", "Paste"];
        panel.set_clipboard_menu_labels(labels.map(str::to_owned));
        for (width, height) in [
            (640., 480.),
            (1280., 720.),
            (1920., 1080.),
            (3440., 1440.),
            (480., 800.),
        ] {
            canvas.resize(width, height);
            panel.clipboard_menu = Some(ClipboardMenu {
                anchor: vec2(width - 1., height - 1.),
                highlighted: None,
                buttons: ButtonTracker::new(),
            });
            let popup = panel.clipboard_popup(&canvas, &theme).unwrap();
            assert!(popup.rect.x + popup.rect.w <= width);
            let actual = std::cell::RefCell::new(Vec::new());
            let scale = panel.dialog_layout(&canvas).scale;
            panel.draw_popup(&canvas, &theme, scale, popup, &|text, _, _, _| {
                actual.borrow_mut().push(text.to_owned());
            });
            assert_eq!(actual.into_inner(), labels, "{width}x{height}");
        }
    }

    #[test]
    fn popup_flips_inside_screen_and_outside_press_dismisses() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        panel.clipboard_menu = Some(ClipboardMenu {
            anchor: vec2(canvas.width() - 1., canvas.height() - 1.),
            highlighted: None,
            buttons: ButtonTracker::new(),
        });
        let rect = panel.clipboard_menu_bounds(&canvas).unwrap();
        assert!(rect.x + rect.w < canvas.width());
        assert!(rect.y + rect.h < canvas.height());
        panel.input(
            &canvas,
            &Input {
                pointer: Some(vec2(0., 0.)),
                click: true,
                ..Default::default()
            },
            &Nothing,
        );
        assert!(!panel.clipboard_menu_open());
    }
}
