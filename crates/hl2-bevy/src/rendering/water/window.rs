//! The part of its picture that a mirror has to draw: what the surface covers of the screen, and as
//! far beside it as the waves bend what they mirror.
use bevy::{
    camera::Viewport,
    math::{Mat4, UVec2, Vec2, Vec3, Vec4},
};

/// A part begins and ends on a multiple of this many pixels, so that a calm view keeps it.
const STEP: f32 = 16.;
/// What lies nearer to the eye's plane than this is behind it.
const NEAR: f32 = 1e-3;

/// A part of a square picture, in pixels from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Window {
    at: UVec2,
    size: UVec2,
}

impl Window {
    /// All of a picture of `size` pixels.
    pub fn whole(size: u32) -> Self {
        Self {
            at: UVec2::ZERO,
            size: UVec2::splat(size),
        }
    }
    /// What a mirror's picture of `size` pixels has to show for a flat surface with these corners,
    /// looked at through `clip_from_world`, whose waves bend it by `bend` of the picture at most.
    /// None: nothing of the surface is in sight.
    pub fn of(corners: [Vec3; 4], clip_from_world: Mat4, bend: f32, size: u32) -> Option<Self> {
        let clip = corners.map(|corner| clip_from_world * corner.extend(1.));
        let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        let mut meet = |at: Vec4| {
            let at = at.truncate().truncate() / at.w;
            (low, high) = (low.min(at), high.max(at));
        };
        for (index, &from) in clip.iter().enumerate() {
            let to = clip[(index + 1) % clip.len()];
            if from.w >= NEAR {
                meet(from);
            }
            if (from.w >= NEAR) != (to.w >= NEAR) {
                meet(from.lerp(to, (NEAR - from.w) / (to.w - from.w)));
            }
        }
        let shown = low.cmplt(Vec2::ONE).all() && high.cmpgt(Vec2::NEG_ONE).all();
        if !shown {
            return None;
        }
        // The picture is upside down: what is low on the screen is high in it.
        let pixels = |clip: Vec2| (clip.clamp(Vec2::NEG_ONE, Vec2::ONE) + 1.) / 2. * size as f32;
        let beside = Vec2::splat(bend * size as f32 + 2.);
        let whole = Vec2::splat(size as f32);
        let low = ((pixels(low) - beside) / STEP).floor() * STEP;
        let high = ((pixels(high) + beside) / STEP).ceil() * STEP;
        let (low, high) = (low.max(Vec2::ZERO), high.min(whole));
        Some(Self {
            at: low.as_uvec2(),
            size: (high - low).as_uvec2(),
        })
    }

    pub fn viewport(self) -> Viewport {
        Viewport {
            physical_position: self.at,
            physical_size: self.size,
            ..Default::default()
        }
    }

    /// The part that holds both.
    pub fn join(self, other: Self) -> Self {
        let low = self.at.min(other.at);
        let high = (self.at + self.size).max(other.at + other.size);
        Self {
            at: low,
            size: high - low,
        }
    }

    /// Puts this part of a picture of `size` pixels where the whole of it was.
    pub fn enlarge(self, size: u32) -> Mat4 {
        let scale = size as f32 / self.size.as_vec2();
        let middle = (self.at.as_vec2() + self.size.as_vec2() / 2.) / size as f32 * 2. - 1.;
        Mat4::from_cols(
            Vec4::X * scale.x,
            Vec4::Y * scale.y,
            Vec4::Z,
            Vec4::new(-middle.x * scale.x, middle.y * scale.y, 0., 1.),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{math::proj::perspective_infinite_reverse, prelude::Transform};

    const SIZE: u32 = 1024;

    /// A square of water at height 0 from `low` to `high`, and the eye's lens and place.
    fn water(low: Vec2, high: Vec2, eye: Transform) -> ([Vec3; 4], Mat4) {
        let corners = [
            (low.x, low.y),
            (high.x, low.y),
            (high.x, high.y),
            (low.x, high.y),
        ];
        let lens = perspective_infinite_reverse(1.2, 1.5, 4.);
        let corners = corners.map(|(x, z)| Vec3::new(x, 0., z));
        (corners, lens * eye.to_matrix().inverse())
    }

    /// Where a place of the world is in the picture, in pixels.
    fn pixel(clip: Vec4, at: Vec2, size: Vec2) -> Vec2 {
        let ndc = clip.truncate().truncate() / clip.w;
        at + Vec2::new(ndc.x + 1., 1. - ndc.y) / 2. * size
    }

    #[test]
    fn a_strip_of_water_needs_a_strip_of_the_picture() {
        let eye = Transform::from_xyz(0., 100., 0.);
        let (corners, clip) = water(Vec2::new(200., -3000.), Vec2::new(900., -2000.), eye);
        let window = Window::of(corners, clip, 0.02, SIZE).unwrap();
        let area = window.size.x * window.size.y;
        assert!(area > 0 && area < SIZE * SIZE / 20, "{window:?}");
        // On the right and below the middle of the screen: above it in the mirrored picture.
        let below = window.at.y + window.size.y;
        assert!(below <= SIZE / 2 && window.at.x >= SIZE / 2, "{window:?}");
        // What it draws lies on the same pixels as in the whole picture.
        let mirrored = Transform::from_xyz(0., -100., 0.);
        let lens = perspective_infinite_reverse(1.2, 1.5, 4.);
        let part = window.enlarge(SIZE) * lens;
        for place in [Vec3::new(300., 40., -2500.), Vec3::new(700., 90., -2100.)] {
            let seen = mirrored.to_matrix().inverse() * place.extend(1.);
            let whole = pixel(lens * seen, Vec2::ZERO, Vec2::splat(SIZE as f32));
            let own = pixel(part * seen, window.at.as_vec2(), window.size.as_vec2());
            assert!(whole.distance(own) < 0.05, "{whole} {own}");
        }
    }

    #[test]
    fn water_around_the_eye_needs_all_of_it_and_water_behind_nothing() {
        let eye = Transform::from_xyz(0., 60., 0.).looking_to(Vec3::new(0., -0.6, -1.), Vec3::Y);
        let (corners, clip) = water(Vec2::splat(-4000.), Vec2::splat(4000.), eye);
        let window = Window::of(corners, clip, 0., SIZE).unwrap();
        assert_eq!((window.at.x, window.size.x), (0, SIZE));
        let (corners, clip) = water(Vec2::new(-400., 500.), Vec2::new(400., 900.), eye);
        assert_eq!(Window::of(corners, clip, 0.1, SIZE), None);
    }

    #[test]
    fn two_parts_join_into_one_that_holds_both() {
        let part = |x, y, w, h| Window {
            at: UVec2::new(x, y),
            size: UVec2::new(w, h),
        };
        let both = part(0, 64, 32, 32).join(part(128, 16, 16, 64));
        assert_eq!(both, part(0, 16, 144, 80));
    }
}
