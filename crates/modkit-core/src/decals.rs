//! Projected, triangle-clipped impact marks. Positions stay in the receiver's local space.
use crate::Surface;
use glam::{Vec2, Vec3};
#[derive(Clone, Copy, Debug)]
pub struct DecalVertex {
    pub position: Vec3,
    pub uv: Vec2,
}
const EMPTY_POLYGON: [DecalVertex; 16] = [DecalVertex {
    position: Vec3::ZERO,
    uv: Vec2::ZERO,
}; 16];
/// The world directions of a decal's texture axes, u to the right and v down, for whoever looks at
/// a surface with this normal. Only the normal counts, not the surface's own texture axes, which
/// are mirrored on half of all walls (retail engine.dll 0x10107b70).
pub fn axes(normal: Vec3) -> (Vec3, Vec3) {
    if normal.z.abs() <= std::f32::consts::FRAC_1_SQRT_2 {
        let u = normal.cross(Vec3::NEG_Z).normalize_or_zero();
        (u, u.cross(normal))
    } else {
        let v = Vec3::X.cross(normal).normalize_or_zero();
        (normal.cross(v), v)
    }
}
/// A square mark of half-width `radius` around `center`, facing `normal`.
struct Frame {
    center: Vec3,
    normal: Vec3,
    u: Vec3,
    v: Vec3,
    radius: f32,
}
impl Frame {
    fn new(center: Vec3, normal: Vec3, radius: f32) -> Option<Self> {
        if !radius.is_finite() || radius <= 0. || normal.length_squared() < 0.5 {
            return None;
        }
        let normal = normal.normalize();
        let (u, v) = axes(normal);
        Some(Self {
            center,
            normal,
            u,
            v,
            radius,
        })
    }
    /// The part of triangle `p` inside the mark (mark-plane uv, not yet normalized): writes up
    /// to 16 vertices into `out` and returns the count (`0` for a triangle turned away from the
    /// mark or more than half a unit off its plane).
    fn clip(&self, p: [Vec3; 3], out: &mut [DecalVertex; 16]) -> usize {
        let tri_normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        if tri_normal.dot(self.normal).abs() < 0.85
            || p.iter()
                .any(|p| (*p - self.center).dot(self.normal).abs() > 0.5)
        {
            return 0;
        }
        self.cut(p, out)
    }
    /// The part of triangle `p` inside the mark's square, seen along the mark's normal; output as
    /// in `clip`.
    fn cut(&self, p: [Vec3; 3], out: &mut [DecalVertex; 16]) -> usize {
        let mut len = 3;
        for (i, position) in p.into_iter().enumerate() {
            let offset = position - self.center;
            out[i] = DecalVertex {
                position,
                uv: Vec2::new(offset.dot(self.u), offset.dot(self.v)),
            };
        }
        for (axis, sign) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
            if len == 0 {
                break;
            }
            let mut next = EMPTY_POLYGON;
            let mut next_len = 0;
            for i in 0..len {
                let a = out[i];
                let b = out[(i + 1) % len];
                let da = a.uv[axis] * sign - self.radius;
                let db = b.uv[axis] * sign - self.radius;
                if da <= 0. && next_len < next.len() {
                    next[next_len] = a;
                    next_len += 1;
                }
                if (da <= 0.) != (db <= 0.) && next_len < next.len() {
                    let t = da / (da - db);
                    next[next_len] = DecalVertex {
                        position: a.position.lerp(b.position, t),
                        uv: a.uv.lerp(b.uv, t),
                    };
                    next_len += 1;
                }
            }
            *out = next;
            len = next_len;
        }
        len
    }
    /// Appends the first `len` corners of a clipped polygon as triangles, lifted off the surface.
    fn push(
        &self,
        polygon: &[DecalVertex; 16],
        len: usize,
        lift: Vec3,
        out: &mut Vec<DecalVertex>,
    ) {
        for i in 1..len.saturating_sub(1) {
            for mut vertex in [polygon[0], polygon[i], polygon[i + 1]] {
                vertex.position += lift;
                vertex.uv = vertex.uv / (self.radius * 2.) + Vec2::splat(0.5);
                out.push(vertex);
            }
        }
    }
}
/// Slack around `reach` for rounding: a box a little too large only adds triangles to test.
const REACH_MARGIN: f32 = 1.;
/// Every triangle of `surfaces` as (surface, triangle) indices, in order.
pub fn all_triangles(surfaces: &[Surface]) -> impl Iterator<Item = (usize, usize)> + '_ {
    (surfaces.iter().enumerate())
        .flat_map(|(s, surface)| (0..surface.indices.len() / 3).map(move |t| (s, t)))
}
fn triangle(surface: &Surface, t: usize) -> [Vec3; 3] {
    [0, 1, 2].map(|k| surface.vertices[surface.indices[3 * t + k] as usize].position)
}
/// A world box around everything a mark of half-width `radius` at `center`, facing `normal`,
/// reaches at any turn: the in-plane square (within `radius` x sqrt 2 of the center) and up to
/// `FACE_DISTANCE` off its plane. Only a triangle whose box meets it can take part of the mark.
pub fn reach(center: Vec3, normal: Vec3, radius: f32) -> (Vec3, Vec3) {
    let n = normal.normalize_or_zero().to_array();
    let half = n.map(|c| {
        radius * std::f32::consts::SQRT_2 * (1. - c * c).max(0.).sqrt() + FACE_DISTANCE * c.abs()
    });
    let half = Vec3::from_array(half) + Vec3::splat(REACH_MARGIN);
    (center - half, center + half)
}
/// How near a face's plane has to be to a mark's center to take it (retail engine.dll 0x10151f10
/// and 0x10152680).
const FACE_DISTANCE: f32 = 4.;

fn receiver_normal([a, b, c]: [Vec3; 3], center: Vec3) -> Option<Vec3> {
    let normal = (b - a).cross(c - a).normalize_or_zero();
    (normal != Vec3::ZERO && (center - a).dot(normal).abs() < FACE_DISTANCE).then_some(normal)
}

/// A mark on the world's or a brush model's faces. As in the engine every face near its center
/// takes the mark, upright by its own normal and centered on the point nearest the hit, so a mark
/// beside a corner runs on over the next wall, and one on a thin wall shows on its back as well.
/// Faces turned less than about 30 degrees from the one that was hit keep that one's axes: terrain
/// is cut into triangles here where the engine has one face.
pub fn on_faces(surfaces: &[Surface], center: Vec3, normal: Vec3, radius: f32) -> Vec<DecalVertex> {
    on_faces_triangles(surfaces, all_triangles(surfaces), center, normal, radius)
}
/// `on_faces` on the given (surface, triangle) indices, in their order.
pub fn on_faces_triangles(
    surfaces: &[Surface],
    triangles: impl IntoIterator<Item = (usize, usize)>,
    center: Vec3,
    normal: Vec3,
    radius: f32,
) -> Vec<DecalVertex> {
    on_faces_with_spans(surfaces, triangles, center, normal, radius, |_, _, _, _| {})
}
/// As `on_faces_triangles`, reporting the surface and triangle, face normal and range
/// of output vertices for each triangle that contributed to the mark.
pub fn on_faces_with_spans(
    surfaces: &[Surface],
    triangles: impl IntoIterator<Item = (usize, usize)>,
    center: Vec3,
    normal: Vec3,
    radius: f32,
    mut record: impl FnMut(usize, usize, Vec3, std::ops::Range<usize>),
) -> Vec<DecalVertex> {
    let mut result = Vec::new();
    let Some(hit) = Frame::new(center, normal, radius) else {
        return result;
    };
    let mut polygon = EMPTY_POLYGON;
    for (s, t) in triangles {
        let surface = &surfaces[s];
        if surface.lightmap.is_none() || surface.background {
            continue;
        }
        let p = triangle(surface, t);
        let Some(face) = receiver_normal(p, center) else {
            continue;
        };
        let own = (face.dot(hit.normal) < 0.85)
            .then(|| Frame::new(center, face, radius))
            .flatten();
        let frame = own.as_ref().unwrap_or(&hit);
        let len = frame.cut(p, &mut polygon);
        let start = result.len();
        frame.push(&polygon, len, face * 0.06, &mut result);
        if result.len() > start {
            record(s, t, face, start..result.len());
        }
    }
    result
}
/// A mark on a model's drawn mesh: only what lies flat in the mark's plane takes it.
pub fn project(surfaces: &[Surface], center: Vec3, normal: Vec3, radius: f32) -> Vec<DecalVertex> {
    project_triangles(surfaces, all_triangles(surfaces), center, normal, radius)
}
/// `project` on the given (surface, triangle) indices, in their order: the same mark when they
/// include every triangle `reach` meets.
pub fn project_triangles(
    surfaces: &[Surface],
    triangles: impl IntoIterator<Item = (usize, usize)>,
    center: Vec3,
    normal: Vec3,
    radius: f32,
) -> Vec<DecalVertex> {
    let Some(frame) = Frame::new(center, normal, radius) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    let mut polygon = EMPTY_POLYGON;
    for (s, t) in triangles {
        let surface = &surfaces[s];
        if surface.background {
            continue;
        }
        let len = frame.clip(triangle(surface, t), &mut polygon);
        frame.push(&polygon, len, frame.normal * 0.06, &mut result);
    }
    result
}
/// Whether `project_triangles` would put any of a mark on the given triangles of `surface`,
/// without building it: stops at the first triangle the mark reaches.
pub fn touches_triangles(
    surface: &Surface,
    triangles: impl IntoIterator<Item = usize>,
    center: Vec3,
    normal: Vec3,
    radius: f32,
) -> bool {
    !surface.background
        && Frame::new(center, normal, radius).is_some_and(|frame| {
            let mut polygon = EMPTY_POLYGON;
            (triangles.into_iter()).any(|t| frame.clip(triangle(surface, t), &mut polygon) >= 3)
        })
}
/// Static map decal (infodecal) on lightmapped world faces: centered on the plane point
/// nearest `center`, `size` world units wide/high, upright (`axes`), clipped to the decal
/// rectangle and lit by the receiver's lightmap. As with impacts, its center must be
/// strictly less than four units from each receiving plane.
pub fn static_decal(
    surfaces: &[Surface],
    center: Vec3,
    size: Vec2,
    material: &str,
) -> Vec<Surface> {
    use crate::Vertex;
    if !center.is_finite() || size.min_element() <= 0. || !size.is_finite() {
        return Vec::new();
    }
    let half = size * 0.5;
    let mut out: Vec<Surface> = Vec::new();
    for surface in surfaces
        .iter()
        .filter(|s| s.lightmap.is_some() && !s.background)
    {
        let mut decal = Surface {
            background: false,
            material: material.into(),
            vertices: Vec::new(),
            indices: Vec::new(),
            lightmap: surface.lightmap,
            flex_source: None,
        };
        for tri in surface.indices.as_chunks::<3>().0 {
            let v = tri.map(|i| &surface.vertices[i as usize]);
            let (p0, p1, p2) = (v[0].position, v[1].position, v[2].position);
            let Some(normal) = receiver_normal([p0, p1, p2], center) else {
                continue;
            };
            let (u_axis, v_axis) = axes(normal);
            let origin = center - normal * normal.dot(center - p0);
            let local = |p: Vec3| Vec2::new((p - origin).dot(u_axis), (p - origin).dot(v_axis));
            // Clip in decal space, carrying barycentric weights for lightmap/color.
            let mut polygon: Vec<(Vec2, Vec3)> = vec![
                (local(p0), Vec3::X),
                (local(p1), Vec3::Y),
                (local(p2), Vec3::Z),
            ];
            for (axis, sign) in [(0, 1.), (0, -1.), (1, 1.), (1, -1.)] {
                let input = std::mem::take(&mut polygon);
                for i in 0..input.len() {
                    let (a, b) = (input[i], input[(i + 1) % input.len()]);
                    let da = a.0[axis] * sign - half[axis];
                    let db = b.0[axis] * sign - half[axis];
                    if da <= 0. {
                        polygon.push(a);
                    }
                    if (da <= 0.) != (db <= 0.) {
                        let t = da / (da - db);
                        polygon.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t)));
                    }
                }
                if polygon.is_empty() {
                    break;
                }
            }
            if polygon.len() < 3 {
                continue;
            }
            let base = decal.vertices.len() as u32;
            for (uv, w) in &polygon {
                let position = p0 * w.x + p1 * w.y + p2 * w.z;
                let color = std::array::from_fn(|c| {
                    (f32::from(v[0].color[c]) * w.x
                        + f32::from(v[1].color[c]) * w.y
                        + f32::from(v[2].color[c]) * w.z)
                        .round() as u8
                });
                decal.vertices.push(Vertex {
                    position: position + normal * 0.1,
                    uv: *uv / size + Vec2::splat(0.5),
                    color,
                    light_uv: v[0].light_uv * w.x + v[1].light_uv * w.y + v[2].light_uv * w.z,
                    skin: None,
                    normal,
                });
            }
            for i in 1..polygon.len() as u32 - 1 {
                decal.indices.extend([base, base + i, base + i + 1]);
            }
        }
        if !decal.indices.is_empty() {
            out.push(decal);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_decal_is_upright_and_never_mirrored_on_any_surface() {
        let (east, west) = (axes(Vec3::X), axes(Vec3::NEG_X));
        assert_eq!(east, (Vec3::Y, Vec3::NEG_Z));
        assert_eq!(west, (Vec3::NEG_Y, Vec3::NEG_Z));
        // Floors and ceilings start from +X.
        assert_eq!(axes(Vec3::Z), (Vec3::X, Vec3::NEG_Y));
        assert_eq!(axes(Vec3::NEG_Z), (Vec3::X, Vec3::Y));
        for normal in [Vec3::new(0.6, 0., 0.8), Vec3::new(0.8, 0., 0.6)] {
            let (u, v) = axes(normal);
            assert!(v.cross(u).distance(normal) < 1e-5, "{normal}: {u} {v}");
        }
    }
    #[test]
    fn impact_is_clipped_at_surface_edge_and_never_spills_to_parallel_wall() {
        let surface = Surface {
            flex_source: None,
            background: false,
            material: String::new(),
            lightmap: None,
            vertices: [Vec3::ZERO, Vec3::X * 10., Vec3::Y * 10.]
                .into_iter()
                .map(|position| crate::Vertex {
                    normal: Default::default(),
                    position,
                    uv: Vec2::ZERO,
                    color: [255; 4],
                    light_uv: Vec2::ZERO,
                    skin: None,
                })
                .collect(),
            indices: vec![0, 1, 2],
        };
        let vertices = project(
            std::slice::from_ref(&surface),
            Vec3::new(1., 1., 0.),
            Vec3::Z,
            3.,
        );
        assert!(!vertices.is_empty());
        assert!(vertices.iter().all(|v| v.position.x >= 0.
            && v.position.y >= 0.
            && v.position.x + v.position.y <= 10.01
            && v.uv.min_element() >= -0.001
            && v.uv.max_element() <= 1.001));
        let touches = |center, normal| {
            let all = 0..surface.indices.len() / 3;
            touches_triangles(&surface, all, center, normal, 0.15)
        };
        assert!(touches(Vec3::new(1., 1., 0.), Vec3::Z));
        assert!(!touches(Vec3::new(1., 1., 3.), Vec3::Z));
        assert!(!touches(Vec3::new(20., 20., 0.), Vec3::Z));
        assert!(!touches(Vec3::new(1., 1., 0.), Vec3::X));
        assert!(project(&[surface], Vec3::new(1., 1., 3.), Vec3::Z, 3.).is_empty());
    }
    /// A floor (z = 0) that ends at a wall (x = 0), the wall's back 3 units behind it and another
    /// face 5 units behind.
    #[test]
    fn a_mark_beside_a_corner_runs_on_over_the_next_wall() {
        let face = |corners: [Vec3; 3]| Surface {
            flex_source: None,
            background: false,
            material: String::new(),
            lightmap: Some(0),
            vertices: corners
                .map(|position| crate::Vertex {
                    normal: Vec3::ZERO,
                    position,
                    uv: Vec2::ZERO,
                    color: [255; 4],
                    light_uv: Vec2::ZERO,
                    skin: None,
                })
                .to_vec(),
            indices: vec![0, 1, 2],
        };
        let wall = |x: f32, y: f32| {
            face([
                Vec3::new(x, -y, 0.),
                Vec3::new(x, y, 0.),
                Vec3::new(x, 0., 90.),
            ])
        };
        let floor = face([
            Vec3::ZERO,
            Vec3::new(90., -90., 0.),
            Vec3::new(90., 90., 0.),
        ]);
        let mut world = [floor, wall(0., 50.), wall(-3., -50.), wall(-5., -50.)];
        // On the wall, 1 unit above the floor and 2 units wide to each side.
        let marks = on_faces(&world, Vec3::new(0., 0., 1.), Vec3::X, 2.);
        let on = |x: f32| {
            marks
                .iter()
                .filter(move |v| (v.position.x - x).abs() < 0.07)
        };
        assert!(
            on(0.06).filter(|v| v.position.z > 0.1).count() >= 3,
            "{marks:?}"
        );
        assert!(
            on(-3.06).count() >= 3,
            "the back of a thin wall takes it too"
        );
        assert_eq!(on(-5.06).count(), 0, "a face 5 units away does not");
        let floor = marks
            .iter()
            .filter(|v| (v.position.z - 0.06).abs() < 1e-3 && v.position.x > 0.5);
        assert!(floor.clone().count() >= 1);
        assert!(floor.clone().all(|v| v.position.x <= 2.01));
        // The wall's piece keeps its height on the texture: v runs down, the floor is below.
        let lowest = on(0.06).map(|v| v.uv.y).fold(0., f32::max);
        assert!((lowest - 0.75).abs() < 0.01, "{lowest}");
        // Faces without a lightmap (models among the world's surfaces) take nothing.
        world.iter_mut().for_each(|s| s.lightmap = None);
        assert!(on_faces(&world, Vec3::new(0., 0., 1.), Vec3::X, 2.).is_empty());
    }
    fn lit_wall() -> Surface {
        // Wall in the XZ plane facing +Y; its texture u runs +X, so its own texture is mirrored.
        let corner = |x: f32, z: f32| crate::Vertex {
            normal: Default::default(),
            position: Vec3::new(x, 0., z),
            uv: Vec2::new(x / 100., -z / 100.),
            color: [255; 4],
            light_uv: Vec2::new(x / 100., z / 100.),
            skin: None,
        };
        Surface {
            flex_source: None,
            background: false,
            material: "wall".into(),
            lightmap: Some(3),
            vertices: vec![
                corner(0., 0.),
                corner(100., 100.),
                corner(100., 0.),
                corner(0., 100.),
            ],
            indices: vec![0, 1, 2, 0, 3, 1],
        }
    }

    #[test]
    fn clipping_reports_only_the_vertices_added_by_each_triangle() {
        let wall = [lit_wall()];
        let mut spans = Vec::new();
        let vertices = on_faces_with_spans(
            &wall,
            [(0, 0), (0, 1)],
            Vec3::new(10., 0., 80.),
            Vec3::Y,
            5.,
            |s, t, n, range| spans.push((s, t, n, range)),
        );
        assert!(!vertices.is_empty());
        assert_eq!(spans, [(0, 1, Vec3::Y, 0..vertices.len())]);
    }

    #[test]
    fn static_decal_requires_less_than_four_units_to_either_side_of_a_face() {
        let wall = [lit_wall()];
        for side in [-1., 1.] {
            for (distance, expected) in [(3.99, 1), (4., 0), (4.58, 0)] {
                let center = Vec3::new(50., side * distance, 50.);
                let decals = static_decal(&wall, center, Vec2::splat(256.), "ivy");
                assert_eq!(decals.len(), expected, "center {center:?}");
            }
        }
    }

    #[test]
    fn static_decal_is_upright_clips_to_its_rectangle_and_keeps_lightmap() {
        let decals = static_decal(
            &[lit_wall()],
            Vec3::new(50., 2., 50.),
            Vec2::new(20., 10.),
            "decal",
        );
        assert_eq!(decals.len(), 1);
        let d = &decals[0];
        assert_eq!((d.lightmap, d.material.as_str()), (Some(3), "decal"));
        for v in &d.vertices {
            assert!((v.position.x - 50.).abs() <= 10.01 && (v.position.z - 50.).abs() <= 5.01);
            assert!(v.uv.min_element() >= -1e-4 && v.uv.max_element() <= 1. + 1e-4);
            // To the right of whoever looks at it, along -Y, is -X.
            assert!((v.uv.x - (60. - v.position.x) / 20.).abs() < 1e-3, "{v:?}");
            // Top of the decal (high z) maps to texture v = 0.
            if v.position.z > 54.9 {
                assert!(v.uv.y < 1e-3, "{v:?}");
            }
            assert!((v.light_uv.x - v.position.x / 100.).abs() < 1e-4);
        }
    }

    #[test]
    fn static_decal_reads_left_to_right_on_mirrored_face_textures() {
        // A wall facing -Y seen from the front: the viewer looks along +Y, so +X is to the right.
        // Hammer's default mapping has u along +X there (u x v = -normal); a mirrored face
        // has u along -X. Both put the decal's u = 0 edge on the viewer's left (-X side).
        let wall = |u_sign: f32| {
            let corner = |x: f32, z: f32| crate::Vertex {
                normal: Default::default(),
                position: Vec3::new(x, 0., z),
                uv: Vec2::new(u_sign * x / 100., -z / 100.),
                color: [255; 4],
                light_uv: Vec2::ZERO,
                skin: None,
            };
            let vertices = vec![
                corner(0., 0.),
                corner(100., 0.),
                corner(100., 100.),
                corner(0., 100.),
            ];
            let normal = (vertices[1].position - vertices[0].position)
                .cross(vertices[2].position - vertices[0].position)
                .normalize();
            assert_eq!(normal, Vec3::NEG_Y);
            Surface {
                flex_source: None,
                background: false,
                material: "wall".into(),
                lightmap: Some(0),
                vertices,
                indices: vec![0, 1, 2, 0, 2, 3],
            }
        };
        for u_sign in [-1., 1.] {
            let decals = static_decal(
                &[wall(u_sign)],
                Vec3::new(50., -2., 50.),
                Vec2::new(20., 10.),
                "poster",
            );
            assert_eq!(decals.len(), 1);
            for v in &decals[0].vertices {
                if v.position.x < 40.1 {
                    assert!(v.uv.x < 1e-3, "u_sign {u_sign}: {v:?}");
                }
                if v.position.x > 59.9 {
                    assert!(v.uv.x > 1. - 1e-3, "u_sign {u_sign}: {v:?}");
                }
                if v.position.z > 54.9 {
                    assert!(v.uv.y < 1e-3, "u_sign {u_sign}: {v:?}");
                }
            }
        }
    }
}
