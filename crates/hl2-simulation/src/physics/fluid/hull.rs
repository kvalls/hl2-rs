//! What a body displaces: its hull cut exactly at the water's surface.
use glam::Vec3;
use rapier3d::prelude::{Collider, ColliderSet, Pose, RigidBody};
use std::sync::Arc;

/// The triangles of a body's colliders in its own frame (metres), counterclockwise from outside.
#[derive(Clone, Debug)]
pub struct Hull {
    triangles: Arc<[[Vec3; 3]]>,
    /// What they enclose (m^3).
    pub volume: f32,
}

/// The part of a hull under water, in the world.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Displaced {
    pub volume: f32,
    /// Its middle, where the water pushes.
    pub middle: Vec3,
}

/// A collider's surface; the box around a shape that has none of its own here.
fn surface(collider: &Collider) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let shape = collider.shape();
    if let Some(hull) = shape.as_convex_polyhedron() {
        hull.to_trimesh()
    } else if let Some(cuboid) = shape.as_cuboid() {
        cuboid.to_trimesh()
    } else if let Some(ball) = shape.as_ball() {
        ball.to_trimesh(10, 10)
    } else {
        shape.compute_local_aabb().to_trimesh()
    }
}

/// The space between a triangle and `apex`, and its middle.
fn cone([a, b, c]: [Vec3; 3], apex: Vec3) -> (f32, Vec3) {
    let volume = (a - apex).dot((b - a).cross(c - a)) / 6.;
    (volume, (a + b + c + apex) / 4.)
}

/// The parts of a triangle under `surface`, up to two.
fn under(triangle: [Vec3; 3], surface: f32) -> impl Iterator<Item = [Vec3; 3]> {
    let mut corners = [Vec3::ZERO; 4];
    let mut count = 0;
    let mut add = |at: Vec3| {
        corners[count] = at;
        count += 1;
    };
    for (i, a) in triangle.into_iter().enumerate() {
        let b = triangle[(i + 1) % 3];
        if a.z < surface {
            add(a);
        }
        if (a.z < surface) != (b.z < surface) {
            add(a.lerp(b, (surface - a.z) / (b.z - a.z)));
        }
    }
    (2..count).map(move |i| [corners[0], corners[i - 1], corners[i]])
}

impl Hull {
    pub(super) fn of(body: &RigidBody, colliders: &ColliderSet) -> Self {
        let mut triangles = Vec::new();
        for collider in body.colliders().iter().filter_map(|c| colliders.get(*c)) {
            let place = collider.position_wrt_parent().copied();
            let place = place.unwrap_or_else(Pose::identity);
            let (points, faces) = surface(collider);
            let corner = |i: u32| place * points[i as usize];
            triangles.extend(faces.iter().map(|face| face.map(corner)));
        }
        let volume = triangles.iter().map(|t| cone(*t, Vec3::ZERO).0).sum();
        Self {
            triangles: triangles.into(),
            volume,
        }
    }

    /// What of it is under `surface` with the body at `place`.
    pub(super) fn displaced(&self, place: &Pose, surface: f32) -> Displaced {
        // Cones from a point on the surface: what closes the hull there adds nothing.
        let apex = Vec3::new(place.translation.x, place.translation.y, surface);
        let (mut volume, mut moment) = (0., Vec3::ZERO);
        for triangle in self.triangles.iter() {
            for part in under(triangle.map(|corner| *place * corner), surface) {
                let (share, middle) = cone(part, apex);
                volume += share;
                moment += middle * share;
            }
        }
        if volume <= 0. {
            return Displaced::default();
        }
        Displaced {
            volume,
            middle: moment / volume,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder, RigidBodySet};

    #[test]
    fn a_triangle_is_cut_at_the_surface() {
        let triangle = [Vec3::ZERO, Vec3::X * 2., Vec3::Z * 2.];
        let area = |part: [Vec3; 3]| (part[1] - part[0]).cross(part[2] - part[0]).length() / 2.;
        let total: f32 = under(triangle, 1.).map(area).sum();
        assert!((total - 1.5).abs() < 1e-5);
        assert_eq!(under(triangle, 0.).count(), 0);
        assert_eq!(under(triangle, 3.).count(), 1);
    }

    /// A barrel on its side displaces the segment of its circle, not that of the box around it.
    #[test]
    fn a_lying_barrel_displaces_its_own_shape() {
        let (mut bodies, mut colliders) = (RigidBodySet::new(), ColliderSet::new());
        let body = bodies.insert(RigidBodyBuilder::dynamic());
        let rim = |i: usize| {
            let (y, z) = (i as f32 * std::f32::consts::TAU / 32.).sin_cos();
            [Vec3::new(-1., y, z), Vec3::new(1., y, z)]
        };
        let points: Vec<Vec3> = (0..32).flat_map(rim).collect();
        let collider = ColliderBuilder::convex_hull(&points).unwrap();
        colliders.insert_with_parent(collider, body, &mut bodies);
        let hull = Hull::of(&bodies[body], &colliders);
        let share = |z: f32| {
            let part = hull.displaced(&Pose::identity(), z);
            (part.volume / hull.volume, part.middle)
        };
        let (half, middle) = share(0.);
        assert!((half - 0.5).abs() < 1e-3);
        // The middle of half a circle: 4 / (3 pi) under its diameter.
        assert!((middle.z + 0.4244).abs() < 0.01 && middle.truncate().length() < 1e-3);
        // A quarter of the way up a box would hold a quarter.
        assert!((share(-0.5).0 - 0.1955).abs() < 0.005);
        assert!((share(2.).0 - 1.).abs() < 1e-3);
        assert_eq!(share(-2.).0, 0.);
    }
}
