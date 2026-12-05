//! Input text, selection and caret in the console entry.
use super::{
    Canvas, Color, ConsolePanel, Context, DialogLayout, Look, Painter, CONSOLE_DESCENT,
    CONSOLE_ROW, CONSOLE_TEXT,
};
use crate::widgets::TextInputModel;

impl ConsolePanel {
    pub(super) fn effective_entry_start(
        &self,
        chars: &[char],
        cursor: usize,
        inner_w: f32,
        scale: f32,
    ) -> usize {
        self.entry_view_start(chars, cursor, inner_w, scale, false)
    }

    /// Keep the viewport anchored until the caret crosses an edge. Arrow movement then reveals
    /// some adjacent text so the caret can move through the field again.
    fn entry_view_start(
        &self,
        chars: &[char],
        cursor: usize,
        inner_w: f32,
        scale: f32,
        reveal: bool,
    ) -> usize {
        let width = (inner_w - 2. * scale).max(0.);
        if self.entry_scroll == 0 && !reveal {
            return self.entry_start_to_fit(chars, 0, cursor, width, scale);
        }
        let tail = self.entry_start_to_fit(chars, 0, chars.len(), width, scale);
        let first = self.entry_scroll.min(tail);
        let visible = self.entry_start_to_fit(chars, first.min(cursor), cursor, width, scale);
        let context = width * 0.25;
        if reveal && cursor < first {
            self.entry_start_to_fit(chars, 0, cursor, context, scale)
        } else if reveal && visible > first {
            self.entry_start_to_fit(chars, visible, cursor, width - context, scale)
                .min(tail)
        } else {
            visible
        }
    }

    pub(super) fn sync_entry_scroll(&mut self, canvas: &Canvas, reveal: bool) {
        if self.editor.search().is_some() {
            return;
        }
        let layout = self.dialog_layout(canvas);
        let inner_w = layout.canvas(layout.entry).w - (6. * layout.scale).round();
        let chars: Vec<char> = self.editor.text().chars().collect();
        self.entry_scroll =
            self.entry_view_start(&chars, self.editor.cursor(), inner_w, layout.scale, reveal);
    }

    /// Finds the longest fitting suffix, bounding work by the visible width even after a large
    /// paste or a jump to the end.
    fn entry_start_to_fit(
        &self,
        chars: &[char],
        first: usize,
        cursor: usize,
        width: f32,
        scale: f32,
    ) -> usize {
        let advance = self.entry_advance(scale);
        let mut remaining = width;
        cursor
            - chars[first..cursor]
                .iter()
                .rev()
                .take_while(|&&c| {
                    remaining -= advance(c);
                    remaining >= 0.
                })
                .count()
    }

    fn entry_advance(&self, scale: f32) -> impl Fn(char) -> f32 + '_ {
        let em = (CONSOLE_TEXT * scale) as u16 as f32;
        move |c| match &self.font {
            Some(font) => font.advance_em(c, em),
            None => self.advance(c, em),
        }
    }

    pub(super) fn entry_visible_end(
        &self,
        chars: &[char],
        start: usize,
        inner_w: f32,
        scale: f32,
    ) -> usize {
        let advance = self.entry_advance(scale);
        let mut remaining = inner_w;
        start
            + chars[start..]
                .iter()
                .take_while(|&&c| {
                    remaining -= advance(c);
                    remaining >= 0.
                })
                .count()
    }

    pub(super) fn entry_char_at(
        &self,
        chars: &[char],
        start: usize,
        rel_x: f32,
        scale: f32,
    ) -> usize {
        if rel_x <= 0. || start >= chars.len() {
            return start;
        }
        let advance = self.entry_advance(scale);
        let mut x = 0.;
        for (i, &c) in chars.iter().enumerate().skip(start) {
            let char_w = advance(c);
            if rel_x < x + char_w * 0.5 {
                return i;
            }
            x += char_w;
        }
        chars.len()
    }

    fn entry_slice_width(&self, chars: &[char], from: usize, to: usize, scale: f32) -> f32 {
        chars[from..to]
            .iter()
            .copied()
            .map(self.entry_advance(scale))
            .sum()
    }

    pub(super) fn draw_entry<C: Context>(
        &self,
        painter: &Painter,
        layout: &DialogLayout,
        look: &Look<'_, C>,
        time: f64,
        text: &impl Fn(&str, f32, f32, Color),
    ) {
        // The entry (`TextEntry`), or the reverse history search in its place.
        let scale = layout.scale;
        let entry_focused = !self.placement.active();
        let model = TextInputModel::new(look.focused, entry_focused)
            .with_interaction(self.entry_interaction);
        painter.text_entry_frame(layout.entry, model.should_draw_focus_edge());
        let (line, cursor) = match self.editor.search() {
            Some((query, found)) => {
                let line = format!(
                    "({})`{query}': {}",
                    look.reverse_search,
                    found.unwrap_or_default()
                );
                let cursor = line.chars().count();
                (line, cursor)
            }
            None => (self.editor.text().to_owned(), self.editor.cursor()),
        };
        let entry = layout.canvas(layout.entry);
        let inner_x = entry.x + (3. * scale).round();
        let inner_w = entry.w - (6. * scale).round();
        let chars: Vec<char> = line.chars().collect();
        let width = |from: usize, to: usize| self.entry_slice_width(&chars, from, to, scale);
        let start = if self.editor.search().is_some() {
            self.entry_start_to_fit(&chars, 0, cursor, (inner_w - 2. * scale).max(0.), scale)
        } else {
            self.effective_entry_start(&chars, cursor, inner_w, scale)
        };
        let end = self
            .entry_visible_end(&chars, start, inner_w, scale)
            .max(cursor);
        let row_top = entry.y + ((entry.h - CONSOLE_ROW * scale) * 0.5).round();
        let selection = self
            .editor
            .selection()
            .filter(|_| self.editor.search().is_none());
        let selected = selection
            .map(|r| r.start.max(start)..r.end.min(end))
            .filter(|r| r.start < r.end);
        if let Some(r) = &selected {
            painter.canvas.rectangle(
                inner_x + width(start, r.start),
                row_top,
                width(r.start, r.end),
                CONSOLE_ROW * scale,
                painter.theme.selection_bg,
            );
        }
        let spans = match selected {
            Some(r) => [
                (start..r.start, painter.theme.text),
                (r.clone(), painter.theme.selection_text),
                (r.end..end, painter.theme.text),
            ],
            None => [
                (start..end, painter.theme.text),
                (end..end, painter.theme.text),
                (end..end, painter.theme.text),
            ],
        };
        for (span, color) in spans {
            if span.is_empty() {
                continue;
            }
            let from = super::super::editor::char_index(&line, span.start);
            let to = super::super::editor::char_index(&line, span.end);
            text(
                &line[from..to],
                inner_x + width(start, span.start),
                row_top + (CONSOLE_ROW - CONSOLE_DESCENT) * scale,
                color,
            );
        }
        if model.should_draw_caret(time) {
            let caret_x = inner_x + width(start, cursor) + 1.;
            let dialog_x = (caret_x - painter.origin.x) / scale;
            painter.caret(layout.entry, dialog_x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::{dialog::Scaling, panel::test_helpers::Nothing};
    use crate::input::{Input, Key};

    const SCALING: Scaling = Scaling {
        dialog_scale: |_| 1.,
        design_height: |size| size.y,
    };

    fn paste(panel: &mut ConsolePanel, canvas: &Canvas, text: &str) {
        panel.input(
            canvas,
            &Input {
                paste: Some(text.to_owned()),
                ..Default::default()
            },
            &Nothing,
        );
    }

    fn arrow(panel: &mut ConsolePanel, canvas: &Canvas, key: Key, shift: bool) {
        panel.input(
            canvas,
            &Input {
                keys: [key].into(),
                shift,
                ..Default::default()
            },
            &Nothing,
        );
    }

    #[test]
    fn arrows_keep_the_viewport_until_an_edge_then_reveal_context() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        paste(&mut panel, &canvas, &"abcdef café ".repeat(40));
        let tail_start = panel.entry_scroll;
        assert!(tail_start > 0);
        arrow(&mut panel, &canvas, Key::Left, false);
        assert_eq!(panel.entry_scroll, tail_start);

        panel.editor.set_cursor(tail_start, false);
        arrow(&mut panel, &canvas, Key::Left, true);
        let left_start = panel.entry_scroll;
        assert!(
            left_start < panel.editor.cursor(),
            "reveal text left of the caret"
        );
        assert_eq!(panel.editor.selected_text().unwrap().chars().count(), 1);

        while panel.entry_scroll == left_start {
            assert!(panel.editor.cursor() < panel.editor.text().chars().count());
            arrow(&mut panel, &canvas, Key::Right, false);
        }
        let right_start = panel.entry_scroll;
        assert!(right_start > left_start);
        arrow(&mut panel, &canvas, Key::Right, false);
        assert_eq!(
            panel.entry_scroll, right_start,
            "there is room for another right arrow"
        );
    }

    #[test]
    fn replacing_a_scrolled_line_restores_the_entire_short_line() {
        let canvas = Canvas::default();
        let mut panel = ConsolePanel::new(SCALING);
        paste(&mut panel, &canvas, &"abcdef ".repeat(60));
        assert!(panel.entry_scroll > 0);
        panel.editor.select_all();
        paste(&mut panel, &canvas, "echo café");
        assert_eq!(panel.entry_scroll, 0);
        for key in [Key::Left, Key::Left, Key::Right] {
            arrow(&mut panel, &canvas, key, false);
            assert_eq!(panel.entry_scroll, 0);
            assert_eq!(panel.editor.text(), "echo café");
        }
    }
}
