//! The slanted planks that carry the ends of hollow steps, shaped as the station's own stairs
//! (d1_trainstation_02) have them: from the front edge of each step down to its back underside.

use crate::format::Panel;
use crate::geometry::{Aabb, Facing};
use glam::{Vec2, Vec3};
use hl2_map_edit::polygon;
use modkit_core::{Brush, Plane, Surface, Vertex, World};

const SOLID: u32 = 1;

/// A flight seen from its side: how many steps, how deep and how high each is, and how thick
/// its slabs are.
pub struct Profile {
    pub steps: usize,
    pub step: Vec2,
    pub thickness: f32,
}

impl Profile {
    /// The plank's outline along the climb and up from the foot: a slab along the slope, cut
    /// level with both floors so its ends are level.
    fn outline(&self) -> Vec<Vec2> {
        let end = self.step * self.steps as f32;
        let margin = self.step * 2.;
        let (start, far) = (-margin, end + margin);
        let (up, down) = (self.step.y, self.thickness);
        let slab = [
            Vec3::new(start.x, start.y - down, 0.),
            Vec3::new(far.x, far.y - down, 0.),
            Vec3::new(far.x, far.y + up, 0.),
            Vec3::new(start.x, start.y + up, 0.),
        ];
        let level = |normal: Vec3, distance| Plane { normal, distance };
        let between = [level(-Vec3::Y, 0.), level(Vec3::Y, end.y)];
        let cut = polygon::inside(&slab, &between);
        cut.into_iter().map(Vec3::truncate).collect()
    }

    /// Adds the plank between `near` and `far` across the flight, where `point` gives the place
    /// of a spot along it, across it and up. Faces on the walls and floor of `room` stay out.
    pub fn build(
        &self,
        point: impl Fn([f32; 3]) -> Vec3,
        [near, far]: [f32; 2],
        (panel, room): (&Panel, Aabb),
        world: &mut World,
    ) -> Vec<Surface> {
        let outline = self.outline();
        let end_of = self.step * self.steps as f32;
        let end = |across: f32| -> Vec<Vec3> {
            (outline.iter())
                .map(|p| point([p.x, across, p.y]))
                .collect()
        };
        let (a, b) = (end(near), end(far));
        let middle = a.iter().chain(&b).sum::<Vec3>() / (a.len() + b.len()) as f32;
        let edges = (0..a.len()).map(|i| {
            let next = (i + 1) % a.len();
            let corners = [a[i], a[next], b[next], b[i]];
            // Past the last step its top lies in the floor above.
            let top = outline[i].y.min(outline[next].y) > end_of.y - 1e-3;
            let back = |p: f32| match top {
                true => p - p.min(end_of.x),
                false => 0.,
            };
            let (here, there) = (back(outline[i].x), back(outline[next].x));
            let level = point([1., 0., 0.]) - point([0.; 3]);
            let by = [here, there, there, here];
            (corners.into_iter().zip(by))
                .map(|(p, by)| p - level * by)
                .collect::<Vec<_>>()
        });
        let sides: Vec<_> = (edges.chain([a.clone(), b.clone()]))
            .map(|corners| {
                let normal = (corners[1] - corners[0])
                    .cross(corners[2] - corners[0])
                    .normalize();
                let out = normal.dot(corners[0] - middle).signum();
                (corners, normal * out)
            })
            .collect();
        let planes = sides.iter().map(|(corners, normal)| Plane {
            normal: *normal,
            distance: normal.dot(corners[0]),
        });
        world.brushes.push(Brush {
            planes: planes.collect(),
            contents: SOLID,
        });
        let material = panel.material.to_ascii_lowercase();
        world.brush_side_materials.push(vec![material; sides.len()]);
        let along = (point([self.step.x, 0., self.step.y]) - point([0.; 3])).normalize();
        (sides.iter())
            .filter(|(corners, _)| !corners.iter().all(|&p| on_shell(p, corners, room)))
            .map(|(corners, normal)| face(corners, *normal, along, panel))
            .collect()
    }
}

/// Whether `p` and all of `corners` lie on or past one wall or the floor of `room`, or on its
/// ceiling. The top end of the plank is past that, level with the floor above, and shows.
fn on_shell(p: Vec3, corners: &[Vec3], room: Aabb) -> bool {
    (0..3).any(|axis| {
        let flat = corners.iter().all(|c| (c[axis] - p[axis]).abs() < 1e-3);
        let top = p[axis] - room.max[axis];
        flat && (p[axis] <= room.min[axis] || top >= 0. && (axis < 2 || top < 1e-3))
    })
}

/// One side of the plank, its grain running `along` it.
fn face(corners: &[Vec3], normal: Vec3, along: Vec3, panel: &Panel) -> Surface {
    // An end of the plank has no such direction in it.
    let grain = along.reject_from(normal);
    let axis = normal.abs().max_position();
    let grain = match grain.length() > 0.5 {
        true => grain.normalize(),
        false => Facing { axis, sign: 1. }.normal().any_orthonormal_vector(),
    };
    let across = normal.cross(grain);
    let vertices = (corners.iter()).map(|&position| Vertex {
        position,
        uv: Vec2::new(position.dot(across), position.dot(grain)) / panel.repeat,
        color: [255; 4],
        light_uv: Vec2::ZERO,
        skin: None,
        normal,
    });
    let clockwise = polygon::is_clockwise([corners[0], corners[1], corners[2]], normal);
    let fan = (1..corners.len() as u32 - 1).flat_map(|i| match clockwise {
        true => [0, i, i + 1],
        false => [0, i + 1, i],
    });
    Surface {
        background: false,
        material: panel.material.clone(),
        vertices: vertices.collect(),
        indices: fan.collect(),
        lightmap: None,
        flex_source: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hl2_map_edit::polygon::{area, is_clockwise};

    /// A 64 by 48 flight, as the station's: its plank takes in every slab, seen from the side,
    /// is cut level with both floors, and its faces close it on every side.
    #[test]
    fn a_plank_takes_in_the_ends_of_all_the_steps() {
        let profile = Profile {
            steps: 4,
            step: Vec2::new(12., 8.),
            thickness: 2.,
        };
        let panel = Panel {
            id: "p".into(),
            material: "Wood/P".into(),
            thickness: 1.,
            repeat: 32.,
            offset: [0.; 2],
        };
        let room = Aabb {
            min: Vec3::splat(-100.),
            max: Vec3::splat(100.),
        };
        // The four ways a flight climbs.
        for turn in 0..4 {
            let angle = turn as f32 * std::f32::consts::FRAC_PI_2;
            let (s, c) = (angle.sin().round(), angle.cos().round());
            let point = |[f, l, u]: [f32; 3]| Vec3::new(c * f - s * l, s * f + c * l, u);
            let mut world = World::default();
            let faces = profile.build(point, [-2., 0.], (&panel, room), &mut world);
            let planes = &world.brushes[0].planes;
            assert_eq!(world.brush_side_materials[0], vec!["wood/p"; planes.len()]);
            let climb = point([1., 0., 0.]) - point([0.; 3]);
            assert_eq!(planes.len(), 6);
            assert!(
                planes
                    .iter()
                    .all(|plane| plane.normal.cross(climb).length() > 0.1),
                "a plane stands across the climb"
            );
            let holds =
                |p: Vec3| (planes.iter()).all(|plane| plane.normal.dot(p) <= plane.distance + 1e-3);
            for i in 1..=4 {
                let (f, u) = (i as f32 * 12., i as f32 * 8.);
                assert!(holds(point([f - 12., -1., u])), "nose of step {i}");
                assert!(holds(point([f, -1., u - 2.])), "back of step {i}");
                assert!(!holds(point([f, -1., u - 2.5])), "under step {i}");
                assert!(!holds(point([f - 1., 0.5, u - 1.])), "beside step {i}");
            }
            assert!(!holds(point([0., -1., 8.5])) && !holds(point([48., -1., 32.5])));
            assert!(!holds(point([0., -1., -0.5])));
            // Each face shows outwards, and together they enclose what the planes do.
            assert_eq!(faces.len(), planes.len());
            let mut sum = Vec3::ZERO;
            for face in &faces {
                for t in face.indices.chunks(3) {
                    let corners = [0, 1, 2].map(|i| face.vertices[t[i] as usize].position);
                    let normal = face.vertices[0].normal;
                    assert!(is_clockwise(corners, normal));
                    sum += normal * area(corners);
                }
            }
            // But for what lies in the floor above: 3 long, 2 wide.
            assert!(sum.distance(Vec3::NEG_Z * 6.) < 1e-2, "{sum}");
            // In a room with its ceiling under that floor, only its foot is out of sight.
            let room = Aabb {
                min: Vec3::new(-100., -100., 0.),
                max: Vec3::new(100., 100., 24.),
            };
            let faces = profile.build(point, [-2., 0.], (&panel, room), &mut world);
            assert_eq!(faces.len(), 5);
            let top = |s: &Surface| s.vertices.iter().all(|v| (v.position.z - 32.).abs() < 1e-3);
            assert!(faces.iter().any(top));
        }
    }
}
