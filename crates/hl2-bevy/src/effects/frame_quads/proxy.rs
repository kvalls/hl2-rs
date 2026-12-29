//! Screen coverage of world-space glow proxies. All clipping is in view-plane
//! units at the proxy depth, where area ratios equal their projected values.
use super::super::sun_depth::Cone;
use super::{Cover, sample_grid};
use crate::startup_cameras::WORLD_NEAR;
use glam::{Vec2, Vec3};
use hl2_simulation::env_lightglow::Coverage;

pub(super) struct View {
    pub eye: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    limits: Vec2,
    min_radius: f32,
}

impl View {
    pub fn new((eye, right, up): (Vec3, Vec3, Vec3), aspect: f32, fov: f32, height: u32) -> Self {
        let half = (fov * 0.5).tan();
        Self {
            eye,
            right,
            up,
            forward: up.cross(right),
            limits: Vec2::new(half * aspect, half),
            // SDK c_pixel_visibility.cpp measures the diameter of a sphere of unit radius.
            min_radius: if height == 0 {
                0.
            } else {
                5. * half / height as f32
            },
        }
    }

    pub fn past_near(&self, point: Vec3) -> bool {
        (point - self.eye).dot(self.forward) >= WORLD_NEAR
    }

    pub fn clipped(&self, center: Vec3, radius: f32, aspect: f32) -> Option<Rect> {
        let delta = center - self.eye;
        let depth = delta.dot(self.forward);
        let radius = radius.max(0.);
        if depth <= 0. || delta.length_squared() <= radius * radius {
            return None;
        }
        // Enlarge only the footprint. A distant glow must stay behind the same obstruction.
        let size = radius.max(depth * self.min_radius) * std::f32::consts::FRAC_1_SQRT_2;
        let span = Vec2::new(size, size / aspect.max(0.01));
        let offset = delta - delta.normalize() * radius;
        let proxy_depth = offset.dot(self.forward);
        if proxy_depth < WORLD_NEAR {
            return None;
        }
        let half = self.limits * proxy_depth;
        let xy = Vec2::new(offset.dot(self.right), offset.dot(self.up));
        let low = (-half - xy).max(-span);
        let high = (half - xy).min(span);
        let extent = (high - low) * 0.5;
        if extent.min_element() <= 0. {
            return None;
        }
        let shift = (high + low) * 0.5;
        let share = extent / span;
        Some(Rect {
            center: self.eye + offset + self.right * shift.x + self.up * shift.y,
            right: self.right * extent.x,
            up: self.up * extent.y,
            on_screen: share.x * share.y,
            near_fraction: WORLD_NEAR / proxy_depth,
        })
    }
}

/// Visible part of the view-parallel rectangle, before occlusion.
pub(super) struct Rect {
    center: Vec3,
    right: Vec3,
    up: Vec3,
    on_screen: f32,
    /// Every sample lies in the same view-parallel plane.
    pub near_fraction: f32,
}

impl Rect {
    /// Bound all sample rays with a sphere reaching the farthest corner.
    pub fn cone(&self, eye: Vec3) -> Cone {
        let delta = self.center - eye;
        let distance = delta.length();
        let reach = (self.right + self.up).length();
        Cone {
            eye,
            dir: delta.normalize_or(Vec3::X),
            spread: if distance > reach {
                reach / (distance - reach)
            } else {
                f32::INFINITY
            },
            length: distance + reach,
        }
    }

    pub fn coverage<T: Eq>(&self, occluder: impl Fn(Vec3) -> Option<Cover<T>>) -> Coverage {
        Coverage {
            open: sample_grid(|x, y| occluder(self.center + self.right * x + self.up * y)),
            on_screen: self.on_screen,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::View;
    use glam::Vec3;

    fn view(height: u32) -> View {
        View::new(
            (Vec3::ZERO, -Vec3::Y, Vec3::Z),
            2.,
            std::f32::consts::FRAC_PI_2,
            height,
        )
    }

    #[test]
    fn only_sample_the_part_inside_the_frame() {
        let view = view(600);
        let center = Vec3::new(100., -200., 100.);
        let corner = view.clipped(center, 8., 2.).unwrap();
        let seen = corner.coverage::<()>(|point| {
            assert!(point.y >= -2. * point.x && point.z <= point.x);
            None
        });
        assert!((seen.on_screen - 0.25).abs() < 0.0001);
        assert_eq!(seen.open, 1.);
        let edge = view.clipped(center.with_z(0.), 8., 2.).unwrap();
        assert!((edge.on_screen - 0.5).abs() < 0.0001);
        assert!(
            view.clipped(center * Vec3::new(1., 2., 2.), 8., 1.)
                .is_none()
        );
        assert!(view.clipped(-center, 8., 1.).is_none());
    }

    #[test]
    fn near_plane_clips_the_offset_proxy_and_uses_forward_depth() {
        let view = view(600);
        assert!(view.clipped(Vec3::X * 8., 2., 1.).is_none());
        assert!(!view.past_near(Vec3::new(6., 6., 0.)));
        assert!(view.past_near(Vec3::new(7., 7., 0.)));
        let rect = view.clipped(Vec3::new(80., 80., 0.), 2., 1.).unwrap();
        rect.coverage::<()>(|point| {
            assert!((point.x * rect.near_fraction - 7.).abs() < 0.0001);
            None
        });
    }

    #[test]
    fn minimum_uses_render_height_and_preserves_depth() {
        let at = Vec3::X * 1000.;
        let small = view(500).clipped(at, 1., 2.).unwrap();
        let large = view(1000).clipped(at, 1., 2.).unwrap();
        assert_eq!(small.center, Vec3::X * 999.);
        assert_eq!(small.center, large.center);
        assert!((small.right.length() - 10. * std::f32::consts::FRAC_1_SQRT_2).abs() < 0.0001);
        assert_eq!(small.right, large.right * 2.);
        assert_eq!(small.up.length(), large.right.length());
    }
}
