//! The arch over a window or a hole: straight segments under a half ellipse, and what is over and
//! under them.

use crate::format::Panel;
use glam::{Vec2, Vec3};
use modkit_core::{Surface, Vertex};

/// Straight segments of the arch.
const SEGMENTS: usize = 8;

/// Height of the arch underside at `x` from the pane centre, in an opening `size`.
fn height_at(x: f32, size: Vec2, rise: f32) -> f32 {
    let k = (2. * x / size.x).clamp(-1., 1.);
    size.y / 2. - rise + rise * (1. - k * k).max(0.).sqrt()
}

/// The x of arch sample `k`, from the left edge.
fn sample(k: usize, size: Vec2) -> f32 {
    let angle = (k as f32 / SEGMENTS as f32 - 0.5) * std::f32::consts::PI;
    0.5 * size.x * angle.sin()
}

/// One convex piece above each chord. A single polygon over the crown
/// would be concave and touch itself in the middle.
pub(crate) fn caps(size: Vec2, rise: f32) -> impl Iterator<Item = [Vec2; 4]> {
    (0..SEGMENTS).map(move |i| {
        let (a, b) = (sample(i, size), sample(i + 1, size));
        let top = size.y / 2.;
        [
            Vec2::new(a, height_at(a, size, rise)),
            Vec2::new(b, height_at(b, size, rise)),
            Vec2::new(b, top),
            Vec2::new(a, top),
        ]
    })
}

/// The height at `x` of the straight segment over it, the arch as its chords.
fn chord_at(x: f32, size: Vec2, rise: f32) -> f32 {
    let angle = (2. * x / size.x).clamp(-1., 1.).asin();
    let t =
        ((angle / std::f32::consts::PI + 0.5) * SEGMENTS as f32).clamp(0., SEGMENTS as f32 - 1.);
    let k = t.floor() as usize;
    let (x0, x1) = (sample(k, size), sample(k + 1, size));
    let (y0, y1) = (height_at(x0, size, rise), height_at(x1, size, rise));
    y0 + (y1 - y0) * ((x - x0) / (x1 - x0))
}

/// The outline of the arched hole, from its bottom left round the arch.
pub(crate) fn outline(size: Vec2, rise: f32) -> Vec<Vec2> {
    let mut points = vec![
        Vec2::new(-size.x / 2., -size.y / 2.),
        Vec2::new(size.x / 2., -size.y / 2.),
    ];
    for k in (0..=SEGMENTS).rev() {
        let x = sample(k, size);
        points.push(Vec2::new(x, height_at(x, size, rise)));
    }
    points
}

/// The line `by` under the arch between `x0` and `x1`, from the right to the left.
pub(crate) fn under(size: Vec2, rise: f32, by: f32, [x0, x1]: [f32; 2]) -> Vec<Vec2> {
    let at = |x: f32| Vec2::new(x, chord_at(x, size, rise) - by);
    let bends = (0..=SEGMENTS).rev().map(|k| sample(k, size));
    let bends = bends.filter(|x| x0 < *x && *x < x1);
    let places = [x1].into_iter().chain(bends).chain([x0]);
    places.map(at).collect()
}

/// A convex face of `panel`, its texture along `grain`.
pub(crate) fn face(corners: &[Vec3], normal: Vec3, grain: Vec3, panel: &Panel) -> Option<Surface> {
    let mut unique: Vec<Vec3> = Vec::with_capacity(corners.len());
    for &corner in corners {
        if unique.iter().all(|&p| p.distance_squared(corner) > 1e-8) {
            unique.push(corner);
        }
    }
    if unique.len() < 3 || normal.length_squared() < 1e-8 {
        return None;
    }
    let normal = normal.normalize();
    let grain = grain.reject_from(normal);
    let grain = if grain.length_squared() > 1e-6 {
        grain.normalize()
    } else {
        normal.any_orthonormal_vector()
    };
    let across = normal.cross(grain);
    let offset = Vec2::new(panel.offset[0], panel.offset[1]);
    let vertices = unique
        .iter()
        .map(|&position| Vertex {
            position,
            uv: (Vec2::new(position.dot(grain), position.dot(across)) + offset) / panel.repeat,
            color: [255; 4],
            light_uv: Vec2::ZERO,
            skin: None,
            normal,
        })
        .collect::<Vec<_>>();
    let clockwise = hl2_map_edit::polygon::is_clockwise([unique[0], unique[1], unique[2]], normal);
    let mut indices = Vec::new();
    for i in 1..unique.len() - 1 {
        let tri = if clockwise {
            [0, i, i + 1]
        } else {
            [0, i + 1, i]
        };
        if hl2_map_edit::polygon::area(tri.map(|k| unique[k])) > 1e-4 {
            indices.extend(tri.map(|k| k as u32));
        }
    }
    if indices.is_empty() {
        return None;
    }
    Some(Surface {
        background: false,
        material: panel.material.clone(),
        vertices,
        indices,
        lightmap: None,
        flex_source: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{SEGMENTS, chord_at, height_at, sample};
    use crate::geometry::{Facing, Rect};
    use crate::wall::sides::{Hole, Wall};
    use glam::{Vec2, Vec3};
    use modkit_core::Brush;

    const SIZE: Vec2 = Vec2::new(64., 96.);
    const RISE: f32 = 16.;

    fn area(middle: Vec2, size: Vec2) -> Rect {
        Rect {
            min: middle - size / 2.,
            max: middle + size / 2.,
        }
    }

    fn holds(brush: &Brush, p: Vec3) -> bool {
        brush
            .planes
            .iter()
            .all(|plane| plane.normal.dot(p) <= plane.distance + 1e-3)
    }

    #[test]
    fn chord_is_below_the_ellipse_and_meets_it_at_the_samples() {
        for k in 0..=SEGMENTS {
            let x = sample(k, SIZE);
            assert!((chord_at(x, SIZE, RISE) - height_at(x, SIZE, RISE)).abs() < 1e-3);
        }
        for x in [3.1, -7.7, 20.5] {
            assert!(
                chord_at(x, SIZE, RISE) <= height_at(x, SIZE, RISE) + 1e-4,
                "{x}"
            );
        }
    }

    #[test]
    fn the_hole_is_arched_through_the_wall() {
        let facing = Facing { axis: 0, sign: 1. };
        let centre = Vec3::new(21., 20., 30.);
        let hole = Hole {
            rect: area(Vec2::new(20., 30.), SIZE),
            rise: Some(RISE),
        };
        let brush = Wall::flat(facing, 30., 12.).volume(hole, 30.).unwrap();
        for (u, z) in [(0., 40.), (30., 20.), (-30., 20.)] {
            let p = centre + Vec3::new(0., u, z);
            for plane in &brush.planes {
                assert!(
                    plane.normal.dot(p) <= plane.distance + 1e-3,
                    "{u} {z}: {:?} at {} over {}",
                    plane.normal,
                    plane.normal.dot(p),
                    plane.distance
                );
            }
        }
        // Above the chord, under the ellipse: the straight segment leaves it solid.
        let x = sample(3, SIZE) + 1.;
        let z = height_at(x, SIZE, RISE) - 0.01;
        assert!(!holds(&brush, centre + Vec3::new(0., x, z)));
        // It goes through the wall's depth only, and the faces on both ends of it.
        assert!(holds(&brush, centre + Vec3::new(9.4, 0., 0.)));
        assert!(holds(&brush, centre + Vec3::new(-9.4, 0., 0.)));
        assert!(!holds(&brush, centre + Vec3::new(9.6, 0., 0.)));
        assert!(!holds(&brush, centre + Vec3::new(-9.6, 0., 0.)));
    }
}
