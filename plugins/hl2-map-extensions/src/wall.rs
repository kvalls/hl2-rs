//! A wall as someone in front of it sees it: places on it are measured from its bottom left
//! corner, `x` to the right and `y` up.

pub(crate) mod sides;
use crate::geometry::{Facing, Rect};
use glam::{Vec2, Vec3};
use sides::Line;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Front {
    /// The way the wall faces: towards whoever looks at it.
    pub facing: Facing,
    /// World coordinate of its left end, along the wall.
    pub left: f32,
    pub bottom: f32,
}

impl Front {
    /// The line of its side that is `samples` (distance right, inset) behind the plane at `face`.
    pub fn line(self, face: f32, samples: &[[f32; 2]]) -> Result<Line, String> {
        let right = self.facing.right();
        let [[first, _], .., [last, _]] = samples else {
            return match samples {
                [] => Ok(Line::flat(face)),
                _ => Err("a wall profile needs at least two samples".into()),
            };
        };
        if last <= first || samples.iter().any(|[_, inset]| *inset < 0.) {
            return Err("expected a wall profile ordered from left to right".into());
        }
        let place = |&[x, inset]: &[f32; 2]| {
            Vec2::new(self.left + right * x, face - self.facing.sign * inset)
        };
        Line::through(0, samples.iter().map(place).collect())
            .map_err(|_| "expected a wall profile ordered from left to right".into())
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
