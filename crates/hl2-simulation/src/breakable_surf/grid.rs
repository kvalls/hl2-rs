//! The pane grid CBreakableSurface::Die builds on the first break (Source SDK
//! `game/server/func_breakablesurf.cpp`): the window's frame, pane sizes and the support
//! array, with RecalcSupport's neighbour weights.
use glam::Vec3;

/// WINDOW_PANEL_SIZE: the nominal pane edge.
pub const PANEL_SIZE: f32 = 12.;
/// MAX_NUM_PANELS: panes per axis at most (larger windows stretch their panes).
pub const MAX_PANELS: usize = 16;
/// WINDOW_MAX_SUPPORT: the most support a pane can have.
pub const MAX_SUPPORT: f32 = 6.75;
/// WINDOW_BREAK_SUPPORT: a pane below this share of its support (times fragility / 100) goes.
pub const BREAK_SUPPORT: f32 = 0.2;
/// WINDOW_PANE_BROKEN; WINDOW_PANE_HEALTHY is 1.
const BROKEN: f32 = -1.;

/// VectorAngles (mathlib): pitch and yaw in degrees of a direction, roll 0.
fn vector_angles(forward: Vec3) -> (f32, f32) {
    if forward.x == 0. && forward.y == 0. {
        return (if forward.z > 0. { 270. } else { 90. }, 0.);
    }
    let mut yaw = forward.y.atan2(forward.x).to_degrees();
    if yaw < 0. {
        yaw += 360.;
    }
    let horizontal = (forward.x * forward.x + forward.y * forward.y).sqrt();
    let mut pitch = (-forward.z).atan2(horizontal).to_degrees();
    if pitch < 0. {
        pitch += 360.;
    }
    (pitch, yaw)
}

/// AngleVectors' right and up for a roll of 0: the in-plane width and height directions
/// PanePos measures along, from VectorAngles(-normal).
pub fn frame_directions(normal: Vec3) -> (Vec3, Vec3) {
    let (pitch, yaw) = vector_angles(-normal);
    let (sp, cp) = pitch.to_radians().sin_cos();
    let (sy, cy) = yaw.to_radians().sin_cos();
    (Vec3::new(sy, -cy, 0.), Vec3::new(sp * cy, sp * sy, cp))
}

/// A cracked window's panes.
#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub wide: usize,
    pub high: usize,
    pub panel_width: f32,
    pub panel_height: f32,
    /// m_vNormal: the side the window was built facing.
    pub normal: Vec3,
    /// m_vCorner: the corner pane (0, 0) starts at.
    pub corner: Vec3,
    pub width_dir: Vec3,
    pub height_dir: Vec3,
    /// m_flSupport by `w + h * wide`: BROKEN, or the share of support (1 when built).
    support: Vec<f32>,
    broken: usize,
}

impl Grid {
    /// Die's frame from the lower-left, lower-right and upper-left corners. m_vNormal is
    /// still zero on the first (only) Die, so its attack-direction flip never runs: the normal
    /// is always (LL - LR) x (LL - UL).
    pub fn new(ll: Vec3, lr: Vec3, ul: Vec3, ur: Vec3) -> Self {
        let mut width = ll - lr;
        let mut height = ll - ul;
        let normal = width.cross(height).normalize_or_zero();
        let (width_dir, height_dir) = frame_directions(normal);
        // flDir stays -1 without the flip: a frame turned a quarter swaps its axes.
        if width_dir.dot(width).abs() < 0.5 {
            (width, height) = (-height, -width);
        }
        let left = width_dir.dot(width) < 0.;
        let lower = height_dir.dot(height) < 0.;
        let corner = match (left, lower) {
            (true, true) => ll,
            (true, false) => ul,
            (false, true) => lr,
            (false, false) => ur,
        };
        let count = |length: f32| ((length / PANEL_SIZE) as usize).clamp(1, MAX_PANELS);
        let (wide, high) = (count(width.length()), count(height.length()));
        Self {
            wide,
            high,
            panel_width: width.length() / wide as f32,
            panel_height: height.length() / high as f32,
            normal,
            corner,
            width_dir,
            height_dir,
            broken: 0,
            support: vec![1.; wide * high],
        }
    }
    pub fn panes(&self) -> usize {
        self.wide * self.high
    }
    fn index(&self, w: i32, h: i32) -> Option<usize> {
        let inside = (0..self.wide as i32).contains(&w) && (0..self.high as i32).contains(&h);
        inside.then(|| w as usize + h as usize * self.wide)
    }
    /// IsBroken: outside the grid counts as broken.
    pub fn is_broken(&self, w: i32, h: i32) -> bool {
        self.index(w, h).is_none_or(|i| self.support[i] == BROKEN)
    }
    /// Top, right, bottom, left. The frame supports glass along the outer border.
    /// The atlas columns are isolated, continuous, left continuation, right continuation.
    pub fn edge_columns(&self, x: i32, y: i32) -> [Option<usize>; 4] {
        let hole = |dx, dy| self.index(x + dx, y + dy).is_some() && self.is_broken(x + dx, y + dy);
        if !hole(0, 0) {
            return [None; 4];
        }
        [(0, 1), (1, 0), (0, -1), (-1, 0)].map(|(dx, dy)| {
            if hole(dx, dy) {
                return None;
            }
            let continues = |u, v| hole(u, v) && !hole(dx + u, dy + v);
            Some(match (continues(-dy, dx), continues(dy, -dx)) {
                (false, false) => 0,
                (true, true) => 1,
                (true, false) => 2,
                (false, true) => 3,
            })
        })
    }
    pub fn broken_count(&self) -> usize {
        self.broken
    }
    /// The panes still whole, by `w + h * wide`.
    pub fn whole_mask(&self) -> Vec<bool> {
        self.support.iter().map(|s| *s != BROKEN).collect()
    }
    /// BreakPane's SetSupport(WINDOW_PANE_BROKEN); false outside the grid.
    pub(super) fn break_pane(&mut self, w: i32, h: i32) -> bool {
        let Some(i) = self.index(w, h) else {
            return false;
        };
        if self.support[i] == BROKEN {
            return false;
        }
        self.broken += 1;
        self.support[i] = BROKEN;
        true
    }
    /// PanePos: a point's position in panes along the width and height directions.
    pub fn pane_pos(&self, point: Vec3) -> (f32, f32) {
        let along = point - self.corner;
        (
            self.width_dir.dot(along) / self.panel_width,
            self.height_dir.dot(along) / self.panel_height,
        )
    }
    /// The pane's corner (vBreakPos): where its shards and dropped piece start.
    pub fn pane_origin(&self, w: i32, h: i32) -> Vec3 {
        self.corner
            + self.width_dir * (w as f32 * self.panel_width)
            + self.height_dir * (h as f32 * self.panel_height)
    }
    /// GetSupport: a broken pane gives none.
    pub fn support(&self, w: i32, h: i32) -> f32 {
        self.index(w, h).map_or(0., |i| self.support[i].max(0.))
    }
    /// RecalcSupport: 0.01, then top 1, bottom 1.25, sides 1, lower diagonals 1 and upper
    /// diagonals 0.25 times each neighbour's support; a window edge is fixed support.
    pub fn recalc_support(&self, w: i32, h: i32) -> f32 {
        let (top, right) = (h == self.high as i32 - 1, w == self.wide as i32 - 1);
        let (bottom, left) = (h == 0, w == 0);
        let side = |edge: bool, weight: f32, fixed: f32, dw: i32, dh: i32| {
            if edge {
                fixed
            } else {
                weight * self.support(w + dw, h + dh)
            }
        };
        0.01 + side(top, 1., 1., 0, 1)
            + side(bottom, 1.25, 1.25, 0, -1)
            + side(left, 1., 1., -1, 0)
            + side(right, 1., 1., 1, 0)
            + side(bottom || left, 1., 1., -1, -1)
            + side(bottom || right, 1., 1., 1, -1)
            + side(top || right, 0.25, 0.25, 1, 1)
            + side(top || left, 0.25, 0.25, -1, 1)
    }
    /// SetSupport for a whole pane.
    pub(super) fn set_support(&mut self, w: i32, h: i32, value: f32) {
        if let Some(i) = self.index(w, h) {
            self.support[i] = value;
        }
    }
}
