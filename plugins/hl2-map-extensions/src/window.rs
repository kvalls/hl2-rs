//! Windows: what a `window` descriptor says of its shape, frame, panes, glass and motion, and
//! the outlines of its panes at a size.

use crate::Catalog;
use crate::arch;
use crate::bars::bounds;
use crate::format::{Casing, LeafKit, Motion, Picture};
use crate::geometry::Rect;
use glam::Vec2;
use serde::Deserialize;
use std::collections::BTreeMap;

/// A window, described once: a map file places it by its id. Without a frame it is a bare pane.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowKit {
    pub handle: Option<crate::handles::Handle>,
    pub id: String,
    /// Its size; a map file gives it if unset, or another one.
    pub width: Option<f32>,
    pub height: Option<f32>,
    #[serde(default)]
    pub shape: Shape,
    /// The `glass` descriptor of its panes, and how far its texture is turned, in degrees
    /// clockwise as seen from where the window is listed.
    pub glass: String,
    #[serde(default)]
    pub angle: f32,
    /// The bars around and between its panes.
    pub frame: Option<WindowFrame>,
    /// Panes in columns and rows, whatever its size.
    pub grid: Option<Grid>,
    /// Panes one by one, instead of a grid.
    pub panes: Option<Vec<Pane>>,
    /// The fixed frame that one which turns sits in.
    pub casing: Option<Casing>,
    /// What the front and the back of its frame show instead of the frame's panel.
    pub picture: Option<Picture>,
    #[serde(default)]
    pub motion: WindowMotion,
    /// Those of the door it moves as.
    #[serde(default)]
    pub keyvalues: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Rectangle,
    /// Its top, and that of its hole, follow an arch.
    Arch(Arch),
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Arch {
    /// How far the middle of the arch is over its ends.
    pub rise: f32,
}

impl Shape {
    pub fn rise(self) -> Option<f32> {
        match self {
            Self::Rectangle => None,
            Self::Arch(arch) => Some(arch.rise),
        }
    }
}

/// Bars that show `panel`: `width` around the panes and, unless a grid says otherwise, between
/// them, `depth` through the wall.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowFrame {
    pub panel: String,
    pub width: f32,
    pub depth: f32,
}

/// The most columns or rows of a grid.
const MOST: usize = 32;

impl WindowKit {
    /// Refuses a window whose parts do not go together, and one that has no room for its panes at
    /// its own size.
    pub(crate) fn check(&self, catalog: &Catalog) -> Result<(), String> {
        let error = |e: &str| Err(e.to_owned());
        let over_0 = |n: f32| n.is_finite() && n > 0.;
        let panels = [
            self.frame.as_ref().map(|f| &f.panel),
            self.casing.as_ref().map(|c| &c.panel),
        ];
        for id in panels.into_iter().flatten() {
            catalog
                .panel(id)
                .ok_or(format!("names unknown panel {id}"))?;
        }
        let own = self.panes.iter().flatten().filter_map(|p| p.glass.as_ref());
        let grid = self.grid.iter().flat_map(|g| &g.panes);
        let own = own.chain(grid.filter_map(|p| p.glass.as_ref()));
        for id in own.chain([&self.glass]) {
            catalog
                .glass(id)
                .ok_or(format!("names unknown glass {id}"))?;
        }
        let motion = self.motion.moves();
        match (self.shape.rise(), motion) {
            (Some(rise), _) if !over_0(rise) => return error("needs an arch with a rise over 0"),
            (Some(_), Some(_)) => return error("has an arch, so it is fixed and takes no motion"),
            _ => {}
        }
        match &self.frame {
            Some(frame) if !(over_0(frame.width) && over_0(frame.depth)) => {
                return error("needs a frame with a width and a depth over 0");
            }
            None if self.grid.is_some()
                || self.panes.is_some()
                || self.picture.is_some()
                || motion.is_some() =>
            {
                return error("needs a frame for its grid, panes, picture or motion");
            }
            _ => {}
        }
        if self.casing.is_some() && !matches!(motion, Some(Motion::Turn(_))) {
            return error("does not turn, so it takes no casing");
        }
        if let (Some(c), Some(frame)) = (&self.casing, &self.frame)
            && !(over_0(c.width)
                && over_0(c.depth)
                && c.stop >= 0.
                && c.stop.is_finite()
                && (c.stop == 0. || c.depth > frame.depth))
        {
            return error(
                "needs a positive casing width and depth and room behind the sash for its stop",
            );
        }
        if let Some(Motion::Turn(turn)) = motion {
            crate::slide::check_angle(turn.degrees)?;
        }
        if motion.is_none() && !self.keyvalues.is_empty() {
            return error("is fixed, so keyvalues belong on its glass");
        }
        if motion.is_none()
            && (self.handle.is_some()
                || self
                    .picture
                    .as_ref()
                    .is_some_and(|p| p.painted_handle.is_some()))
        {
            return error("is fixed, so it takes no handle");
        }
        if let Some(h) = &self.handle {
            h.check(catalog)?;
        }
        if self.grid.is_some() && self.panes.is_some() {
            return error("has a grid and panes: it takes one of them");
        }
        if self.panes.as_ref().is_some_and(Vec::is_empty) {
            return error("needs at least one pane in its panes list");
        }
        self.grid.iter().try_for_each(Grid::check)?;
        self.picture.iter().try_for_each(Picture::check)?;
        if let (Some(width), Some(height)) = (self.width, self.height) {
            let size = Vec2::new(width, height);
            crate::contents::window(self, size, (&self.glass, self.angle), 1.)?;
        }
        Ok(())
    }

    /// What moves of it, if it does.
    pub(crate) fn leaf(&self) -> Option<LeafKit> {
        let (motion, frame) = (self.motion.moves()?, self.frame.as_ref()?);
        let classname = match motion {
            Motion::Slide(_) => "func_door",
            Motion::Turn(_) => "func_door_rotating",
        };
        Some(LeafKit {
            handle: self.handle.clone(),
            id: self.id.clone(),
            paired: false,
            classname: classname.to_owned(),
            thickness: frame.depth,
            edge: frame.panel.clone(),
            picture: self.picture.clone(),
            windows: Vec::new(),
            casing: self.casing.clone(),
            motion,
            keyvalues: self.keyvalues.clone(),
        })
    }
}

/// Whether and how a window moves.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMotion {
    #[default]
    Fixed,
    Slide(crate::format::Slide),
    Turn(crate::format::Turn),
}

impl WindowMotion {
    pub fn moves(self) -> Option<Motion> {
        match self {
            Self::Fixed => None,
            Self::Slide(slide) => Some(Motion::Slide(slide)),
            Self::Turn(turn) => Some(Motion::Turn(turn)),
        }
    }
}

/// Panes in columns and rows of one size, less the bars between them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    /// How wide the upright bars between columns are, and the rails between rows: as the frame,
    /// and as the upright ones, if unset.
    pub bar: Option<f32>,
    pub rail: Option<f32>,
    /// From the foot of the frame to the middle of the first rail, and from each to the next.
    pub row_height: Option<f32>,
    /// The panes with glass of their own.
    #[serde(default)]
    pub panes: Vec<GridPane>,
}

/// One pane of a grid: its column from the left, as seen from where the window is listed, and
/// its row from the bottom, both from 1.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridPane {
    pub column: usize,
    pub row: usize,
    pub glass: Option<String>,
    pub angle: Option<f32>,
}

/// One pane of a window or a door: its bottom left corner from that of what moves, or of the
/// frame of a fixed window, as seen from where the opening is listed, and its size. The glass
/// is that of the window or the door if unset.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub glass: Option<String>,
    pub angle: Option<f32>,
}

/// The convex outline of a window or its hole about its middle, counterclockwise.
pub(crate) fn outline(size: Vec2, rise: Option<f32>) -> Vec<Vec2> {
    match rise {
        Some(rise) => arch::outline(size, rise),
        None => rectangle(-size / 2., size / 2.),
    }
}

pub(crate) fn rectangle(min: Vec2, max: Vec2) -> Vec<Vec2> {
    vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)]
}

impl Grid {
    /// One pane, all of what the frame is around.
    pub(crate) fn one() -> Self {
        Self::of(1, 1)
    }

    pub(crate) fn of(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            bar: None,
            rail: None,
            row_height: None,
            panes: Vec::new(),
        }
    }

    fn check(&self) -> Result<(), String> {
        let count = 1..=MOST;
        if !(count.contains(&self.columns) && count.contains(&self.rows)) {
            return Err(format!(
                "has a grid of {} by {} panes, not 1 to {MOST} each way",
                self.columns, self.rows
            ));
        }
        let sizes = [self.bar, self.rail, self.row_height];
        if sizes.into_iter().flatten().any(|n| n <= 0.) {
            return Err("has a grid whose bar, rail or row_height is not over 0".to_owned());
        }
        for (i, pane) in self.panes.iter().enumerate() {
            let (column, row) = (pane.column, pane.row);
            if !((1..=self.columns).contains(&column) && (1..=self.rows).contains(&row)) {
                return Err(format!("has no pane in column {column} of row {row}"));
            }
            let twice = |p: &GridPane| (p.column, p.row) == (column, row);
            if self.panes[..i].iter().any(twice) {
                return Err(format!(
                    "lists the pane in column {column} of row {row} twice"
                ));
            }
        }
        Ok(())
    }

    /// The outlines of its panes in a window `size` big with a frame `around` wide, about the
    /// middle: from the bottom row up, each along the wall's first tangent. The upper row
    /// follows the arch.
    pub(crate) fn panes(&self, size: Vec2, rise: Option<f32>, around: f32) -> Vec<Vec<Vec2>> {
        let bar = self.bar.unwrap_or(around);
        let rail = self.rail.unwrap_or(bar);
        let (low, high) = (-size / 2. + around, size / 2. - around);
        let wide = (high.x - low.x) / self.columns as f32;
        let up = |row: usize| match self.row_height {
            Some(height) => -size.y / 2. + height * row as f32,
            None => low.y + (high.y - low.y) / self.rows as f32 * row as f32,
        };
        let mut panes = Vec::with_capacity(self.columns * self.rows);
        for row in 0..self.rows {
            let bottom = match row {
                0 => low.y,
                _ => up(row) + rail / 2.,
            };
            for column in 0..self.columns {
                let edge = |n: usize, by: f32| match n {
                    0 => low.x,
                    n if n == self.columns => high.x,
                    n => low.x + wide * n as f32 + by,
                };
                let (x0, x1) = (edge(column, bar / 2.), edge(column + 1, -bar / 2.));
                let mut pane = vec![Vec2::new(x0, bottom), Vec2::new(x1, bottom)];
                match rise {
                    _ if row + 1 < self.rows => {
                        let top = up(row + 1) - rail / 2.;
                        pane.extend([Vec2::new(x1, top), Vec2::new(x0, top)]);
                    }
                    Some(rise) => pane.extend(arch::under(size, rise, around, [x0, x1])),
                    None => pane.extend([Vec2::new(x1, high.y), Vec2::new(x0, high.y)]),
                }
                panes.push(pane);
            }
        }
        panes
    }
}

/// Where a fixed window may bend along the first or second tangent of its wall, for each of its
/// panes to be in one plane: at its ends and at one edge of each bar across it, the outer one. A
/// bar in the middle bends at both, so it is in a plane of its own.
pub(crate) fn knots(area: Rect, panes: &[&[Vec2]], run: usize) -> Vec<f32> {
    let middle = (area.min + area.max) / 2.;
    let mut spans: Vec<(f32, f32)> = panes
        .iter()
        .map(|p| bounds(p))
        .map(|(lo, hi)| (lo[run] + middle[run], hi[run] + middle[run]))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut bars: Vec<(f32, f32)> = Vec::new();
    let mut end = f32::INFINITY;
    for (lo, hi) in spans {
        if lo > end {
            bars.push((end, lo));
            end = hi;
        } else {
            end = if end.is_finite() { end.max(hi) } else { hi };
        }
    }
    let mut knots = vec![area.min[run]];
    for (i, &(lo, hi)) in bars.iter().enumerate() {
        let (before, after) = (i, bars.len() - 1 - i);
        if before <= after {
            knots.push(lo);
        }
        if before >= after {
            knots.push(hi);
        }
    }
    knots.push(area.max[run]);
    knots
}
