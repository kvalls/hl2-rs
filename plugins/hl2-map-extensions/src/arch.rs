//! Fixed arched window: an arched hole lined with a trim band, a 3 x 3 grid of bars and
//! glass cells whose upper row follows the arch.

use crate::format::Panel;
use crate::geometry::{Facing, Rect, polygon_brush};
use crate::layout::Arch;
use crate::wall::sides::Line;
use glam::{Vec2, Vec3};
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

/// Where a frame may bend along the first or second tangent of its wall: at its ends and at the
/// outer edges of the two bars across it, so that each pane and each bar is in one plane. A
/// pane without an arch has no bars.
pub(crate) fn knots(area: Rect, arch: Option<&Arch>, run: usize) -> Vec<f32> {
    let (lo, hi) = (area.min[run], area.max[run]);
    let Some(arch) = arch else {
        return vec![lo, hi];
    };
    let (first, second) = if run == 0 {
        let step = (hi - lo - 2. * BAR) / COLUMNS as f32;
        (lo + BAR + step - BAR / 2., hi - BAR - step + BAR / 2.)
    } else {
        let step = arch.row_height.unwrap_or((hi - lo) / ROWS as f32);
        let half = arch.rail() / 2.;
        (lo + step - half, lo + 2. * step + half)
    };
    vec![lo, first, second, hi]
}

struct Trim<'a> {
    facing: Facing,
    /// Where the middle of the frame stands across the wall.
    middle: &'a Line,
    /// The middle of the opening, along the wall and up.
    centre: Vec2,
    size: Vec2,
    rise: f32,
    row_height: f32,
    rail: f32,
    half_depth: f32,
    /// The trim under the arch, about the middle line.
    band: (f32, f32),
    panel: &'a Panel,
}

impl Trim<'_> {
    fn row(&self, r: usize) -> f32 {
        -self.size.y / 2. + self.row_height * r as f32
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

    /// Trim over a convex outline of `points` (u, z) from `depth.0` to `depth.1` about the
    /// middle line, a solid for each straight piece of that. The edges that start at the
    /// `exposed` points show a face.
    fn prism(&self, world: &mut World, points: &[Vec2], depth: (f32, f32), exposed: &[usize]) {
        let outline: Vec<Vec2> = points.iter().map(|&p| p + self.centre).collect();
        let shown: Vec<bool> = (0..points.len()).map(|i| exposed.contains(&i)).collect();
        for (points, shown) in self.middle.cut(&outline, &shown) {
            self.solid(world, &points, depth, &shown);
        }
    }

    fn solid(&self, world: &mut World, points: &[Vec2], depth: (f32, f32), shown: &[bool]) {
        let facing = self.facing;
        let Some(mut brush) = polygon_brush(points, depth, facing, Vec3::ZERO, SOLID) else {
            return;
        };
        let inside = points.iter().sum::<Vec2>() / points.len() as f32;
        let slope = self.middle.slope(inside);
        slope.brush(&mut brush, facing);
        push_solid(world, brush, self.panel);
        let (a, b) = facing.tangents();
        let (along, up, across) = (Vec3::AXES[a], Vec3::AXES[b], Vec3::AXES[facing.axis]);
        let outline = |d: f32| -> Vec<Vec3> {
            let place = |&p: &Vec2| along * p.x + up * p.y + across * (d + slope.at(p));
            points.iter().map(place).collect()
        };
        let (near, far) = (outline(depth.0), outline(depth.1));
        let normal = slope.normal(across, facing);
        push_face(world, &far, normal, along, self.panel);
        push_face(world, &near, -normal, along, self.panel);
        for i in (0..points.len()).filter(|&i| shown[i]) {
            let j = (i + 1) % points.len();
            let edge = points[j] - points[i];
            let corners = [near[i], near[j], far[j], far[i]];
            let normal = along * edge.y - up * edge.x;
            push_face(world, &corners, normal, across, self.panel);
        }
    }

    /// One segment of the band along the arch.
    fn band(&self, world: &mut World, x0: f32, x1: f32) {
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
        self.prism(world, &points, self.band, &[1]);
    }

    /// A bar over a span along the wall and one up. The edges it shows are under it, to the
    /// right, over it and to the left, from 0.
    fn bar(&self, world: &mut World, [u0, u1]: [f32; 2], [z0, z1]: [f32; 2], shown: &[usize]) {
        let points = [
            Vec2::new(u0, z0),
            Vec2::new(u1, z0),
            Vec2::new(u1, z1),
            Vec2::new(u0, z1),
        ];
        self.prism(world, &points, self.across(), shown);
    }

    fn across(&self) -> (f32, f32) {
        (-self.half_depth, self.half_depth)
    }

    /// A bar between two columns, from the sill to the band.
    fn muntin(&self, world: &mut World, x: f32) {
        let (x0, x1) = (x - BAR / 2., x + BAR / 2.);
        let bottom = -self.size.y / 2. + BAR;
        let mut points = vec![Vec2::new(x0, bottom), Vec2::new(x1, bottom)];
        points.extend(self.top_points(x0, x1));
        self.prism(world, &points, self.across(), &[1, points.len() - 1]);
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

/// Builds the trim and bars of an arched window over `area` of a wall that faces `facing`, about
/// its middle line, and returns its glass cells, each a convex outline from the middle of
/// `area`. The trim under the arch goes across the wall as far as `band` says, or is as deep as
/// the frame.
pub(crate) fn build(
    world: &mut World,
    (facing, middle): (Facing, &Line),
    area: Rect,
    arch: &Arch,
    panel: &Panel,
    band: Option<(f32, f32)>,
) -> Vec<Vec<Vec2>> {
    let (size, centre) = (area.max - area.min, (area.min + area.max) / 2.);
    let half_depth = arch.half_depth();
    let at = middle.at(centre);
    let trim = Trim {
        facing,
        middle,
        centre,
        size,
        rise: arch.rise,
        row_height: arch.row_height.unwrap_or(size.y / ROWS as f32),
        rail: arch.rail(),
        half_depth,
        band: band.map_or((-half_depth, half_depth), |(a, b)| (a - at, b - at)),
        panel,
    };
    for k in 0..SEGMENTS {
        trim.band(world, sample(k, size), sample(k + 1, size));
    }
    let (left, right) = (-size.x / 2., size.x / 2.);
    let bottom = -size.y / 2.;
    let spring = size.y / 2. - arch.rise;
    trim.bar(world, [left, left + BAR], [bottom, spring], &[0, 1, 2]);
    trim.bar(world, [right - BAR, right], [bottom, spring], &[0, 2, 3]);
    let between = [left + BAR, right - BAR];
    trim.bar(world, between, [bottom, bottom + BAR], &[0, 2]);
    for column in 1..COLUMNS {
        let x = left + BAR + (size.x - 2. * BAR) * column as f32 / COLUMNS as f32;
        trim.muntin(world, x);
    }
    for row in 1..ROWS {
        let (z, half) = (trim.row(row), trim.rail / 2.);
        trim.bar(world, between, [z - half, z + half], &[0, 2]);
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
    use super::{Arch, BAR, SEGMENTS, build, chord_at, height_at, sample};
    use crate::format::Panel;
    use crate::geometry::{Facing, Rect};
    use crate::wall::sides::{Hole, Line, Wall};
    use glam::{Vec2, Vec3};
    use modkit_core::{Brush, World};

    const SIZE: Vec2 = Vec2::new(64., 96.);
    const RISE: f32 = 16.;

    fn area(middle: Vec2, size: Vec2) -> Rect {
        Rect {
            min: middle - size / 2.,
            max: middle + size / 2.,
        }
    }

    fn arch(rise: f32, row_height: Option<f32>) -> Arch {
        Arch {
            rise,
            row_height,
            panel: "trim".into(),
            rail_width: None,
            frame_depth: None,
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

    #[test]
    fn cells_are_three_by_three_with_the_upper_row_arched() {
        let mut world = World::default();
        let facing = Facing { axis: 1, sign: -1. };
        let cells = build(
            &mut world,
            (facing, &Line::flat(200.)),
            area(Vec2::new(100., 300.), SIZE),
            &arch(RISE, None),
            &panel(),
            Some((192., 208.)),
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
            (Facing { axis: 0, sign: -1. }, &Line::flat(0.)),
            area(Vec2::ZERO, Vec2::new(61., 80.)),
            &custom,
            &panel(),
            None,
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
