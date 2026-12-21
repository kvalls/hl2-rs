//! Fixed arched window: an arched hole lined with a trim band, a 3 x 3 grid of bars and
//! glass cells whose upper row follows the arch.

mod bend;
use crate::format::Panel;
use crate::geometry::{Facing, polygon_brush};
use crate::layout::Arch;
pub(crate) use bend::{Bend, Slope};
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::SIDES;
use modkit_core::{Brush, Surface, Vertex, World};

const SOLID: u32 = 1;
/// Across the wall: the trim's thickness.
const DEPTH: f32 = 4.;
/// The trim band, jambs, bars and sill width in the opening's plane.
const BAR: f32 = 1.5;
/// Straight segments of the arch.
const SEGMENTS: usize = 8;
const ROWS: usize = 3;
const COLUMNS: usize = 3;

impl Arch {
    pub(crate) fn half_depth(&self) -> f32 {
        self.frame_depth.unwrap_or(DEPTH) / 2.
    }

    fn rail(&self) -> f32 {
        self.rail_width.unwrap_or(BAR)
    }
}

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

/// Whether an arch of this rise fits an opening `size`: the band over the upper row at its
/// edges, and three columns and rows between the bars.
pub(crate) fn fits(size: Vec2, arch: &Arch) -> Result<(), String> {
    let rise = arch.rise;
    if arch.half_depth() <= 0. || arch.rail() <= 0. {
        return Err("arch frame depth and rail width must be positive".into());
    }
    if rise <= 0. {
        return Err("the arch needs a rise over 0".into());
    }
    let step = arch.row_height.unwrap_or(size.y / ROWS as f32);
    let margin = BAR + arch.rail() / 2.;
    if step <= margin.max(arch.rail()) || rise + (ROWS - 1) as f32 * step + margin >= size.y {
        return Err(format!(
            "the arch rise {rise} leaves no room for the upper row of a {} high window",
            size.y
        ));
    }
    if size.x < 6. * BAR + 12. || size.y < 6. * BAR {
        return Err(format!(
            "the opening {} x {} is too small for an arched window",
            size.x, size.y
        ));
    }
    Ok(())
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

/// The volume of the arched hole through the wall from `depth.0` to `depth.1`, about
/// `centre`, whose facing axis coordinate is the middle of the two.
pub(crate) fn hole(
    centre: Vec3,
    facing: Facing,
    size: Vec2,
    rise: f32,
    depth: (f32, f32),
) -> Option<Brush> {
    let mid = (depth.0 + depth.1) / 2.;
    polygon_brush(
        &outline(size, rise),
        (depth.0 - mid, depth.1 - mid),
        facing,
        centre,
        SOLID,
    )
}

struct Trim<'a> {
    bend: Bend,
    centre: Vec3,
    facing: Facing,
    size: Vec2,
    rise: f32,
    row_height: f32,
    rail: f32,
    half_depth: f32,
    /// Across the wall, from one face to the other, about the centre.
    span: (f32, f32),
    panel: &'a Panel,
}

impl Trim<'_> {
    fn row(&self, r: usize) -> f32 {
        -self.size.y / 2. + self.row_height * r as f32
    }

    fn place(&self, u: f32, z: f32, depth: f32) -> Vec3 {
        let (h, vertical) = self.facing.tangents();
        let mut p = self.centre;
        p[h] += u;
        p[vertical] += z;
        p[self.facing.axis] += depth + self.bend.offset(u);
        p
    }

    /// The height of the trim band's underside at `x`.
    fn band_bottom(&self, x: f32) -> f32 {
        chord_at(x, self.size, self.rise) - BAR
    }

    /// The band's underside between `x0` and `x1`, from the right to the left.
    fn top_points(&self, x0: f32, x1: f32) -> Vec<Vec2> {
        let mut points = vec![Vec2::new(x1, self.band_bottom(x1))];
        for k in (0..=SEGMENTS).rev() {
            let x = sample(k, self.size);
            if x0 < x && x < x1 {
                points.push(Vec2::new(x, self.band_bottom(x)));
            }
        }
        points.push(Vec2::new(x0, self.band_bottom(x0)));
        points
    }

    /// A convex solid of `points` (u, z) from `depth.0` to `depth.1` across the facing axis,
    /// in the trim panel, with a face on each side.
    fn prism(
        &self,
        world: &mut World,
        points: &[Vec2],
        depth: (f32, f32),
        exposed: &[usize],
    ) -> bool {
        let Some(mut brush) = polygon_brush(points, depth, self.facing, self.centre, SOLID) else {
            return false;
        };
        let lo = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let hi = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        let slope = self.bend.segment(lo, hi);
        slope.brush(&mut brush, self.facing, self.centre);
        push_solid(world, brush, self.panel);
        let ea = Vec3::AXES[self.facing.axis];
        let eh = Vec3::AXES[self.facing.tangents().0];
        let outline =
            |d: f32| -> Vec<Vec3> { points.iter().map(|p| self.place(p.x, p.y, d)).collect() };
        let (near, far) = (outline(depth.0), outline(depth.1));
        let normal = slope.normal(ea, self.facing);
        push_face(world, &far, normal, eh, self.panel);
        push_face(world, &near, -normal, eh, self.panel);
        for &i in exposed {
            let j = (i + 1) % points.len();
            let edge = points[j] - points[i];
            let normal = eh * edge.y - Vec3::Z * edge.x;
            push_face(
                world,
                &[near[i], near[j], far[j], far[i]],
                normal,
                ea,
                self.panel,
            );
        }
        true
    }

    /// One segment of the band along the arch, through the wall.
    fn band(&self, world: &mut World, x0: f32, x1: f32) -> bool {
        let (y0, y1) = (
            chord_at(x0, self.size, self.rise),
            chord_at(x1, self.size, self.rise),
        );
        let points = [
            Vec2::new(x0, y0),
            Vec2::new(x0, y0 - BAR),
            Vec2::new(x1, y1 - BAR),
            Vec2::new(x1, y1),
        ];
        self.prism(world, &points, self.span, &[1])
    }

    /// A solid trim bar in the opening's local horizontal span and height span.
    fn bar(&self, world: &mut World, [u0, u1]: [f32; 2], [z0, z1]: [f32; 2]) -> bool {
        if u1 <= u0 || z1 <= z0 {
            return false;
        }
        if self.bend.active() {
            for (a, b) in self.bend.spans(u0, u1) {
                let points = [
                    Vec2::new(a, z0),
                    Vec2::new(b, z0),
                    Vec2::new(b, z1),
                    Vec2::new(a, z1),
                ];
                // Close the jamb edges facing the glass. Rail segments meet at
                // the mullions, so they need no faces across their joints.
                let edges: &[usize] = if u0 == -self.size.x / 2. {
                    &[0, 1, 2]
                } else if u1 == self.size.x / 2. {
                    &[0, 2, 3]
                } else {
                    &[0, 2]
                };
                self.prism(world, &points, (-self.half_depth, self.half_depth), edges);
            }
            return true;
        }
        let (h, _) = self.facing.tangents();
        let mut min = self.centre;
        let mut max = self.centre;
        min[h] = self.centre[h] + u0;
        max[h] = self.centre[h] + u1;
        min[2] = self.centre.z + z0;
        max[2] = self.centre.z + z1;
        min[self.facing.axis] = self.centre[self.facing.axis] - self.half_depth;
        max[self.facing.axis] = self.centre[self.facing.axis] + self.half_depth;
        let b = crate::geometry::Aabb { min, max };
        push_solid(world, b.brush(SOLID), self.panel);
        for side in SIDES {
            let at = if side.sign > 0. {
                b.max[side.axis]
            } else {
                b.min[side.axis]
            };
            world.surfaces.push(self.panel.box_face(side, at, b));
        }
        true
    }

    /// A bar between two columns, from the sill to the band.
    fn muntin(&self, world: &mut World, x: f32) -> bool {
        let (x0, x1) = (x - BAR / 2., x + BAR / 2.);
        let bottom = -self.size.y / 2. + BAR;
        let mut points = vec![Vec2::new(x0, bottom), Vec2::new(x1, bottom)];
        points.extend(self.top_points(x0, x1));
        self.prism(
            world,
            &points,
            (-self.half_depth, self.half_depth),
            &[1, points.len() - 1],
        )
    }

    /// The glass cells, each a convex outline (u, z) from the bottom row up; the upper row
    /// follows the band.
    fn cells(&self) -> Vec<Vec<Vec2>> {
        let left = -self.size.x / 2. + BAR;
        let right = self.size.x / 2. - BAR;
        let width = (right - left) / COLUMNS as f32;
        let columns: Vec<[f32; 2]> = (0..COLUMNS)
            .map(|c| {
                let x0 = left + width * c as f32;
                let left_inset = if c == 0 { 0. } else { BAR / 2. };
                let right_inset = if c + 1 == COLUMNS { 0. } else { BAR / 2. };
                [x0 + left_inset, x0 + width - right_inset]
            })
            .collect();
        let rows: Vec<[f32; 2]> = (0..ROWS)
            .map(|r| {
                let z0 = self.row(r);
                let z1 = self.row(r + 1);
                let inset = if r == 0 { BAR } else { self.rail / 2. };
                [z0 + inset, z1 - self.rail / 2.]
            })
            .collect();
        let mut cells = Vec::new();
        for (r, [z0, z1]) in rows.iter().enumerate() {
            for [x0, x1] in &columns {
                if r + 1 < ROWS {
                    cells.push(vec![
                        Vec2::new(*x0, *z0),
                        Vec2::new(*x1, *z0),
                        Vec2::new(*x1, *z1),
                        Vec2::new(*x0, *z1),
                    ]);
                } else {
                    let mut cell = vec![Vec2::new(*x0, *z0), Vec2::new(*x1, *z0)];
                    cell.extend(self.top_points(*x0, *x1));
                    cells.push(cell);
                }
            }
        }
        cells
    }
}

/// Builds the trim and bars of an arched window centred on `centre`, its band through the
/// wall from `span.0` to `span.1` across the facing axis, and returns its glass cells, each a
/// convex outline (u, z) in the opening's plane.
pub(crate) fn build(
    world: &mut World,
    centre: Vec3,
    facing: Facing,
    size: Vec2,
    arch: &Arch,
    panel: &Panel,
    span: (f32, f32),
) -> Vec<Vec<Vec2>> {
    let rise = arch.rise;
    let trim = Trim {
        bend: arch.bend,
        centre,
        facing,
        size,
        rise,
        row_height: arch.row_height.unwrap_or(size.y / ROWS as f32),
        rail: arch.rail(),
        half_depth: arch.half_depth(),
        span: (span.0 - centre[facing.axis], span.1 - centre[facing.axis]),
        panel,
    };
    for k in 0..SEGMENTS {
        for (a, b) in arch.bend.spans(sample(k, size), sample(k + 1, size)) {
            trim.band(world, a, b);
        }
    }
    let left = -size.x / 2.;
    let right = size.x / 2.;
    let spring = size.y / 2. - rise;
    trim.bar(world, [left, left + BAR], [-size.y / 2., spring]);
    trim.bar(world, [right - BAR, right], [-size.y / 2., spring]);
    trim.bar(
        world,
        [left + BAR, right - BAR],
        [-size.y / 2., -size.y / 2. + BAR],
    );
    for column in 1..COLUMNS {
        let x = left + BAR + (size.x - 2. * BAR) * column as f32 / COLUMNS as f32;
        trim.muntin(world, x);
    }
    for row in 1..ROWS {
        let z = trim.row(row);
        trim.bar(
            world,
            [left + BAR, right - BAR],
            [z - trim.rail / 2., z + trim.rail / 2.],
        );
    }
    trim.cells()
}

fn push_solid(world: &mut World, brush: Brush, panel: &Panel) -> usize {
    while world.brush_side_materials.len() < world.brushes.len() {
        world.brush_side_materials.push(Vec::new());
    }
    let sides = brush.planes.len();
    world.brushes.push(brush);
    world
        .brush_side_materials
        .push(vec![panel.material.to_ascii_lowercase(); sides]);
    world.brushes.len() - 1
}

fn push_face(world: &mut World, corners: &[Vec3], normal: Vec3, grain: Vec3, panel: &Panel) {
    if let Some(surface) = face(corners, normal, grain, panel) {
        world.surfaces.push(surface);
    }
}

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
    use super::{Arch, BAR, SEGMENTS, build, chord_at, height_at, hole, sample};
    use crate::format::Panel;
    use crate::geometry::Facing;
    use glam::{Vec2, Vec3};
    use modkit_core::{Brush, World};

    const SIZE: Vec2 = Vec2::new(64., 96.);
    const RISE: f32 = 16.;

    fn arch(rise: f32, row_height: Option<f32>) -> Arch {
        Arch {
            rise,
            row_height,
            panel: "trim".into(),
            rail_width: None,
            frame_depth: None,
            follow_profile: false,
            bend: Default::default(),
        }
    }

    fn fits(size: Vec2, rise: f32, row_height: Option<f32>) -> Result<(), String> {
        super::fits(size, &arch(rise, row_height))
    }

    fn panel() -> Panel {
        Panel {
            id: "trim".into(),
            material: "building_template/building_trainstation_template002b".into(),
            thickness: 1.,
            repeat: 16.,
            offset: [2., 3.],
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
        let brush = hole(centre, facing, SIZE, RISE, (12., 30.)).unwrap();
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
        // It goes through the wall's depth only.
        assert!(holds(&brush, centre + Vec3::new(8.9, 0., 0.)));
        assert!(holds(&brush, centre + Vec3::new(-8.9, 0., 0.)));
        assert!(!holds(&brush, centre + Vec3::new(9.1, 0., 0.)));
        assert!(!holds(&brush, centre + Vec3::new(-9.1, 0., 0.)));
    }

    #[test]
    fn cells_are_three_by_three_with_the_upper_row_arched() {
        let mut world = World::default();
        let facing = Facing { axis: 1, sign: -1. };
        let centre = Vec3::new(100., 200., 300.);
        let cells = build(
            &mut world,
            centre,
            facing,
            SIZE,
            &arch(RISE, None),
            &panel(),
            (192., 208.),
        );
        let underside = world
            .surfaces
            .iter()
            .filter(|s| {
                s.vertices[0].normal.z < 0.
                    && s.vertices.iter().any(|v| v.position.y == 192.)
                    && s.vertices.iter().any(|v| v.position.y == 208.)
            })
            .count();
        assert_eq!(underside, SEGMENTS);
        assert!((cells[3][0].y - cells[0][2].y - BAR).abs() < 1e-4);
        assert!((cells[1][0].x - cells[0][1].x - BAR).abs() < 1e-4);
        assert_eq!(cells.len(), 9);
        assert!(world.brushes.len() > SEGMENTS);
        assert_eq!(world.brush_side_materials.len(), world.brushes.len());
        for cell in &cells[..6] {
            assert_eq!(cell.len(), 4);
            let [a, b, c, d] = [cell[0], cell[1], cell[2], cell[3]];
            assert!((b - a).dot(c - b).abs() < 1e-3, "a rectangle");
            assert!((c - b).dot(d - c).abs() < 1e-3, "a rectangle");
        }
        for cell in &cells[6..] {
            assert!(cell.len() > 4, "the upper row follows the arch");
            for p in cell.iter().skip(2) {
                assert!((p.y - chord_at(p.x, SIZE, RISE) + BAR).abs() < 1e-3);
            }
        }
        // Every cell is inside the band and its neighbours' bars.
        for cell in &cells {
            for p in cell {
                assert!(p.y <= height_at(p.x, SIZE, RISE) - BAR + 1e-3, "{p:?}");
                assert!(p.y >= -SIZE.y / 2. + BAR - 1e-3, "{p:?}");
            }
        }
    }

    #[test]
    fn recessed_sash_and_cells_share_the_rail_edges() {
        let mut world = World::default();
        let mut custom = arch(12., Some(31.6));
        custom.rail_width = Some(0.65);
        custom.frame_depth = Some(2.);
        let cells = build(
            &mut world,
            Vec3::ZERO,
            Facing { axis: 0, sign: -1. },
            Vec2::new(61., 80.),
            &custom,
            &panel(),
            (-1., 1.),
        );
        assert_eq!(cells.len(), 9);
        for row in 1..3 {
            let z = -40. + 31.6 * row as f32;
            assert!((cells[row * 3][0].y - z - 0.325).abs() < 1e-4);
            assert!((cells[row * 3 - 3][2].y - z + 0.325).abs() < 1e-4);
        }
        assert!(
            world
                .surfaces
                .iter()
                .flat_map(|s| &s.vertices)
                .all(|v| v.position.x.abs() <= 1.)
        );
    }

    #[test]
    fn fits_needs_a_rise_with_room_for_the_upper_row() {
        assert!(fits(SIZE, RISE, None).is_ok());
        assert!(fits(SIZE, RISE, Some(38.)).is_ok());
        assert!(fits(SIZE, RISE, Some(39.)).is_err());
        assert!(fits(SIZE, 0., None).is_err());
        assert!(fits(SIZE, SIZE.y / 3., None).is_err());
        assert!(fits(Vec2::new(10., SIZE.y), RISE, None).is_err());
        assert!(fits(Vec2::new(SIZE.x, 8.), RISE, None).is_err());
    }
}
