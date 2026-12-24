//! F4 NPC spawn overlay drawing (DESIGN 14w step 4): a two-column panel on the HUD
//! canvas (classes | weapons and options) in the developer console's font and size. The panel
//! content comes from `crate::spawn::Overlay`.
use crate::overlay::{BASELINE, OverlayPainter, ROW, TEXT};
use crate::spawn::{Panel, PanelRow, PanelTarget};
use source_ui::canvas::{Canvas, Color};
use source_ui::font::FontFace;

/// The console's fixed-width font at its size on this canvas.
pub struct PanelFont<'a> {
    face: &'a FontFace,
    em: f32,
    /// Canvas pixels per layout unit.
    scale: f32,
    advance: f32,
}
impl<'a> PanelFont<'a> {
    pub fn of(painter: &OverlayPainter<'a>) -> Option<Self> {
        let face = painter.font?;
        let em = (TEXT * painter.scale).floor();
        Some(Self {
            face,
            em,
            scale: painter.scale,
            advance: face.advance_em('M', em),
        })
    }
    /// Row height of the panel lists.
    fn row(&self) -> f32 {
        (ROW * self.scale).round()
    }
    fn pad(&self) -> f32 {
        (PAD * self.scale).round()
    }
    fn left(&self) -> f32 {
        (LEFT * self.scale).round()
    }
    /// `text` in the row at `top`.
    fn text(&self, text: &str, x: f32, top: f32, color: Color) {
        let baseline = glam::vec2(x, top + BASELINE * self.scale);
        self.face.draw_baseline(text, baseline, self.em, 1., color);
    }
    /// List rows that fit in a canvas `height` below the title, tabs, headings, the two
    /// "more" notes and the message footer.
    pub fn rows_fit(&self, top: f32, height: f32) -> usize {
        let free = height - top * self.pad() - 6. * self.row();
        ((free / self.row()).floor() as usize).max(5)
    }
    /// Draw the overlay panel at the left of the screen with its top edge at `top`; returns each
    /// clickable row's rectangle (x, y, width, height in canvas pixels) and target.
    pub fn draw(
        &self,
        canvas: &Canvas,
        panel: &Panel,
        message: Option<&str>,
        top: f32,
    ) -> Vec<([f32; 4], PanelTarget)> {
        let (pad, left) = (self.pad(), self.left());
        let row = self.row();
        let mut hits = Vec::new();
        let class_chars = panel
            .classes
            .iter()
            .map(|r| r.text.len() + 2)
            .max()
            .unwrap_or(0)
            .max(24);
        let option_chars = panel
            .options
            .iter()
            .map(|r| r.text.len() + 2)
            .max()
            .unwrap_or(0)
            .max(30);
        let column = class_chars as f32 * self.advance + 2. * pad;
        let options_width = option_chars as f32 * self.advance + 2. * pad;
        let title_width = panel.title.len() as f32 * self.advance + 2. * pad;
        let message_width = message.map_or(0., |m| (m.len() + 6) as f32 * self.advance + 2. * pad);
        let width = (column + options_width).max(title_width).max(message_width);
        let rows = panel.classes.len().max(panel.options.len()) + 1;
        let footer = usize::from(message.is_some());
        let height = (rows + 2 + footer) as f32 * row + 2. * pad;
        canvas.rectangle(left, top, width, height, crate::overlay::PANEL_BACKING);
        let title = Color::from_rgba(240, 180, 90, 255);
        self.text(&panel.title, left + pad, top + pad, title);
        let tabs_top = top + pad + row;
        self.draw_tabs(canvas, panel, tabs_top, &mut hits);
        let header = tabs_top + row;
        let classes_focused = panel.classes.iter().any(|r| r.cursor);
        let heading = |focused: bool| {
            if focused {
                Color::new(1., 1., 1., 1.)
            } else {
                Color::new(0.55, 0.55, 0.55, 1.)
            }
        };
        self.text(
            &panel.headings[0],
            left + pad,
            header,
            heading(classes_focused),
        );
        self.text(
            &panel.headings[1],
            left + column + pad,
            header,
            heading(!classes_focused),
        );
        self.draw_rows(canvas, &panel.classes, [left, header, column], &mut hits);
        self.draw_rows(
            canvas,
            &panel.options,
            [left + column, header, options_width],
            &mut hits,
        );
        if let Some(message) = message {
            let top = header + rows as f32 * row;
            self.text(
                &format!("last: {message}"),
                left + pad,
                top,
                Color::new(0.78, 0.78, 0.78, 1.),
            );
        }
        hits
    }
    /// Tab bar: NPCs | Props | the filter box.
    fn draw_tabs(
        &self,
        canvas: &Canvas,
        panel: &Panel,
        tabs_top: f32,
        hits: &mut Vec<([f32; 4], PanelTarget)>,
    ) {
        let row = self.row();
        let mut x = self.left() + self.pad();
        for tab in &panel.tabs {
            let w = (tab.text.len() + 2) as f32 * self.advance;
            let fill = if tab.cursor {
                crate::overlay::PANEL_CURSOR
            } else if tab.selected {
                Color::new(0.3, 0.4, 0.55, 0.7)
            } else {
                Color::new(0.15, 0.18, 0.22, 0.7)
            };
            canvas.rectangle(x, tabs_top, w, row, fill);
            let color = if tab.selected || tab.cursor {
                Color::from_rgba(255, 238, 160, 255)
            } else {
                Color::new(0.78, 0.78, 0.78, 1.)
            };
            self.text(&tab.text, x + self.advance, tabs_top, color);
            if let Some(target) = tab.target {
                hits.push(([x, tabs_top, w, row], target));
            }
            x += w + self.advance;
        }
    }
    /// One column of rows below `header`; `at` is the column's x, the header's y and its width.
    fn draw_rows(
        &self,
        canvas: &Canvas,
        rows: &[PanelRow],
        [x, header, w]: [f32; 3],
        hits: &mut Vec<([f32; 4], PanelTarget)>,
    ) {
        let row = self.row();
        for (i, r) in rows.iter().enumerate() {
            let top = header + (i + 1) as f32 * row;
            if r.cursor {
                canvas.rectangle(x, top, w, row, crate::overlay::PANEL_CURSOR);
            }
            let color = if r.selected || r.cursor {
                Color::from_rgba(255, 238, 160, 255)
            } else {
                Color::new(0.78, 0.78, 0.78, 1.)
            };
            let mark = if r.selected { "> " } else { "  " };
            self.text(&format!("{mark}{}", r.text), x + self.pad(), top, color);
            if let Some(target) = r.target {
                hits.push(([x, top, w, row], target));
            }
        }
    }
}
/// Layout units.
const LEFT: f32 = 14.;
const PAD: f32 = 6.;
/// The drawn row under a pointer position (canvas pixels), from `PanelFont::draw`.
pub fn hit(hits: &[([f32; 4], PanelTarget)], x: f32, y: f32) -> Option<PanelTarget> {
    hits.iter()
        .find(|([left, top, w, h], _)| x >= *left && x < left + w && y >= *top && y < top + h)
        .map(|(_, target)| *target)
}
/// The column under a pointer position (for the wheel), from the drawn rows.
pub fn column_at(hits: &[([f32; 4], PanelTarget)], x: f32) -> Option<crate::spawn::Column> {
    use crate::spawn::PanelTarget::{Page, Row};
    hits.iter()
        .find_map(|([left, _, w, _], target)| match target {
            Row(column, _) | Page(column, _) if x >= *left && x < left + w => Some(*column),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    /// A top edge below the F1 and F5 overlays.
    const TOP: f32 = 118.;
    #[test]
    fn drawn_rows_are_clickable_where_they_are_drawn() {
        use crate::spawn::{Column, Overlay, OverlayKey, PanelTarget, Tab};
        let canvas = source_ui::canvas::Canvas::default();
        let face = source_ui::font::FontFace::load(source_ui::PROGGY_CLEAN, canvas.clone());
        let face = face.expect("ProggyClean");
        let font = super::PanelFont::of(&crate::overlay::OverlayPainter {
            canvas: &canvas,
            font: Some(&face),
            scale: 1.,
        })
        .expect("a font");
        let mut overlay = Overlay::default();
        overlay.key(OverlayKey::Toggle);
        overlay.rows_visible = font.rows_fit(TOP, 720.);
        let hits = font.draw(&canvas, &overlay.panel(true, false), Some("spawned"), TOP);
        // The text is as wide as the columns take it to be.
        let name = "npc_combine_s_prisonguard";
        let drawn = face.width_em(name, font.em);
        assert!((drawn - name.len() as f32 * font.advance).abs() < 1.);
        // Every list row fits a 720-pixel window.
        assert!(hits.iter().all(|([_, top, _, h], _)| top + h <= 720.));
        let center = |target| {
            let ([x, y, w, h], _) = hits.iter().find(|(_, t)| *t == target).unwrap();
            (x + w / 2., y + h / 2.)
        };
        for target in [
            PanelTarget::Tab(Tab::Props),
            PanelTarget::Row(Column::Classes, 3),
            PanelTarget::Row(Column::Options, 0),
        ] {
            let (x, y) = center(target);
            assert_eq!(super::hit(&hits, x, y), Some(target));
        }
        let (x, _) = center(PanelTarget::Row(Column::Options, 0));
        assert_eq!(super::column_at(&hits, x), Some(Column::Options));
        assert_eq!(super::hit(&hits, 5., 5.), None);
    }
}
