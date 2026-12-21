//! Piecewise planar sash. The bends sit at the outside edges of the two mullions,
//! so each pane and each mullion belongs to just one plane.
use crate::geometry::{Facing, Rect};
use crate::wall::Profile;
use glam::Vec3;
use modkit_core::{Brush, Surface};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Bend {
    joint: f32,
    slopes: [Slope; 3],
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Slope {
    rate: f32,
    base: f32,
}

impl Bend {
    pub(crate) fn fit(
        profile: &Profile,
        facing: Facing,
        face: f32,
        rect: Rect,
        thickness: f32,
        depth: f32,
        half: f32,
    ) -> Result<Self, String> {
        if profile.is_empty() || profile.hollow {
            return Err("follow_profile needs a convex facade profile".into());
        }
        let radius = (rect.max.x - rect.min.x) / 2.;
        let joint = (radius - super::BAR) / super::COLUMNS as f32 + super::BAR / 2.;
        let middle = rect.min.x + radius;
        let knots = [-radius, -joint, joint, radius];
        let mut offsets = [0.; 4];
        for (u, value) in knots.into_iter().zip(&mut offsets) {
            let mut point = Vec3::ZERO;
            point[facing.axis] = face;
            point[1 - facing.axis] = middle + u;
            // Intersect the inward ray with every half-space. The deepest entry
            // is the wall. Convexity keeps each connecting chord behind it.
            let inset = profile
                .planes
                .iter()
                .map(|p| (p.normal.dot(point) - p.distance) / p.normal.dot(facing.normal()))
                .fold(f32::NEG_INFINITY, f32::max);
            if !inset.is_finite() || depth < half || inset + depth + half > thickness {
                return Err("frame extends outside the wall profile".into());
            }
            *value = -facing.sign * inset;
        }
        let slopes = std::array::from_fn(|i| {
            let rate = (offsets[i + 1] - offsets[i]) / (knots[i + 1] - knots[i]);
            Slope {
                rate,
                base: offsets[i] - knots[i] * rate,
            }
        });
        Ok(Self { joint, slopes })
    }

    pub(super) fn active(self) -> bool {
        self.joint > 0.
    }

    pub(super) fn spans(self, lo: f32, hi: f32) -> impl Iterator<Item = (f32, f32)> {
        let mut start = lo;
        [-self.joint, self.joint, hi]
            .into_iter()
            .filter_map(move |end| {
                if end <= start || end > hi || (!self.active() && end != hi) {
                    return None;
                }
                Some((std::mem::replace(&mut start, end), end))
            })
    }

    pub(crate) fn segment(self, left: f32, right: f32) -> Slope {
        let x = (left + right) * 0.5;
        self.slopes[if x < -self.joint {
            0
        } else if x > self.joint {
            2
        } else {
            1
        }]
    }

    pub(super) fn offset(self, x: f32) -> f32 {
        self.segment(x, x).offset(x)
    }
}

impl Slope {
    pub(crate) fn offset(self, x: f32) -> f32 {
        self.base + self.rate * x
    }

    // Inverse transpose of the depth shear. Keep the length for plane distances.
    pub(super) fn normal(self, mut n: Vec3, facing: Facing) -> Vec3 {
        n[1 - facing.axis] -= self.rate * n[facing.axis];
        n
    }

    pub(crate) fn brush(self, brush: &mut Brush, facing: Facing, centre: Vec3) {
        let translation = self.offset(-centre[1 - facing.axis]);
        for p in &mut brush.planes {
            let normal = self.normal(p.normal, facing);
            p.distance = (p.distance + translation * p.normal[facing.axis]) / normal.length();
            p.normal = normal.normalize();
        }
    }

    pub(crate) fn surface(self, surface: &mut Surface, facing: Facing, centre: Vec3) {
        for v in &mut surface.vertices {
            v.position[facing.axis] +=
                self.offset(v.position[1 - facing.axis] - centre[1 - facing.axis]);
            v.normal = self.normal(v.normal, facing).normalize();
        }
    }
}
