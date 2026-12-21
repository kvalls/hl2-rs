//! A wall as someone in front of it sees it: places on it are measured from its bottom left
//! corner, `x` to the right and `y` up.

use crate::geometry::{Facing, Rect};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Front {
    /// The way the wall faces: towards whoever looks at it.
    pub facing: Facing,
    /// World coordinate of its left end, along the wall.
    pub left: f32,
    pub bottom: f32,
}

impl Front {
    /// Each segment bounds a half-space. Intersecting them keeps the inside of a convex bay.
    pub fn profile(
        self,
        face: f32,
        samples: &[[f32; 2]],
    ) -> Result<Vec<modkit_core::Plane>, String> {
        if samples.len() == 1 {
            return Err("a wall profile needs at least two samples".into());
        }
        let mut planes = Vec::new();
        let mut previous = f32::NEG_INFINITY;
        let right = self.facing.right();
        for pair in samples.windows(2) {
            let ([x, d], [end, inset]) = (pair[0], pair[1]);
            let slope = (inset - d) / (end - x);
            if end <= x || d < 0. || inset < 0. || !slope.is_finite() || slope < previous {
                return Err("expected a convex wall profile ordered from left to right".into());
            }
            previous = slope;
            let mut normal = self.facing.normal();
            normal[1 - self.facing.axis] = slope * right;
            let distance = face * self.facing.sign + slope * (self.left * right + x) - d;
            planes.push(modkit_core::Plane {
                normal: normal.normalize(),
                distance: distance / normal.length(),
            });
        }
        Ok(planes)
    }

    /// The wall on side `out` of a box over `min..max` (x, y) that stands on `bottom`, seen
    /// from inside.
    pub fn inside(out: Facing, (min, max): ([f32; 2], [f32; 2]), bottom: f32) -> Self {
        let facing = Facing {
            axis: out.axis,
            sign: -out.sign,
        };
        let along = 1 - out.axis;
        let left = match facing.right() > 0. {
            true => min[along],
            false => max[along],
        };
        Self {
            facing,
            left,
            bottom,
        }
    }
    /// A `size` rectangle whose bottom left corner is at `(x, y)`: along the wall and up, in
    /// world units.
    pub fn rect(&self, [x, y]: [f32; 2], size: Vec2) -> Rect {
        let near = self.left + self.facing.right() * x;
        let far = near + self.facing.right() * size.x;
        let low = self.bottom + y;
        Rect {
            min: Vec2::new(near.min(far), low),
            max: Vec2::new(near.max(far), low + size.y),
        }
    }
    /// Where a place along the wall and up, in world units, is from its corner: `rect`'s inverse.
    #[cfg(any(test, feature = "bevy"))]
    pub fn local(&self, at: Vec2) -> Vec2 {
        let x = (at.x - self.left) * self.facing.right();
        Vec2::new(x, at.y - self.bottom)
    }
    /// The frame `x` and `y` are measured in, on the wall whose plane is at `at`.
    pub fn frame(&self, at: f32) -> modkit_core::Frame {
        let along = 1 - self.facing.axis;
        let mut origin = Vec3::new(0., 0., self.bottom);
        (origin[self.facing.axis], origin[along]) = (at, self.left);
        modkit_core::Frame {
            origin,
            axes: [Vec3::AXES[along] * self.facing.right(), Vec3::Z],
        }
    }
}
