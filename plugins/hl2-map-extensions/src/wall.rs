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
    /// The wall on side `out` of a box over `min..max` (x, y) that stands on `bottom`, seen
    /// from inside.
    pub fn inside(out: Facing, (min, max): ([f32; 2], [f32; 2]), bottom: f32) -> Self {
        let facing = Facing {
            axis: out.axis,
            sign: -out.sign,
        };
        let along = 1 - out.axis;
        let left = match right(facing) > 0. {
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
        let near = self.left + right(self.facing) * x;
        let far = near + right(self.facing) * size.x;
        let low = self.bottom + y;
        Rect {
            min: Vec2::new(near.min(far), low),
            max: Vec2::new(near.max(far), low + size.y),
        }
    }
    /// The frame `x` and `y` are measured in, on the wall whose plane is at `at`.
    pub fn frame(&self, at: f32) -> modkit_core::Frame {
        let along = 1 - self.facing.axis;
        let mut origin = Vec3::new(0., 0., self.bottom);
        (origin[self.facing.axis], origin[along]) = (at, self.left);
        modkit_core::Frame {
            origin,
            axes: [Vec3::AXES[along] * right(self.facing), Vec3::Z],
        }
    }
}

/// Which way along its axis is right for someone who looks at a wall that faces `facing`.
pub(crate) fn right(facing: Facing) -> f32 {
    (-facing.normal()).cross(Vec3::Z)[1 - facing.axis]
}
