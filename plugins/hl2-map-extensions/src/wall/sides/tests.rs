use super::{Filling, Hole, Line, Wall};
use crate::arch;
use crate::bars::Bars;
use crate::format::Panel;
use crate::geometry::{Facing, Rect};
use crate::window::{Grid, knots};
use glam::{Vec2, Vec3};
use hl2_map_edit::polygon;
use modkit_core::Brush;

/// The opening stands far from the map's origin, where a leaning plane shows rounding.
const MIN: Vec2 = Vec2::new(-2005., 1503.);
const SIZE: Vec2 = Vec2::new(64., 80.);
const RISE: f32 = 12.;
const FACE: f32 = 700.;

/// Depths along a wall: flat, slanted, out, in, and both ways.
const SHAPES: [&[[f32; 2]]; 6] = [
    &[[0., 1.], [100., 1.]],
    &[[0., 1.], [100., 3.]],
    &[[0., 6.], [30., 1.], [60., 1.5], [100., 7.]],
    &[[0., 1.], [31., 5.], [55., 4.5], [100., 0.]],
    &[[0., 1.], [25., 5.], [50., 0.], [70., 4.], [100., 1.]],
    &[[0., 0.], [40., 0.], [42., 4.], [100., 4.]],
];

fn panel() -> Panel {
    let text = r#"{ "id": "w", "material": "m", "thickness": 8, "repeat": 64 }"#;
    serde_json::from_str(text).unwrap()
}

fn area() -> Rect {
    Rect {
        min: MIN,
        max: MIN + SIZE,
    }
}

fn line(shape: &[[f32; 2]], run: usize, facing: Facing, from: f32) -> Line {
    let place = |&[x, d]: &[f32; 2]| Vec2::new(MIN[run] - 9. + x, FACE - facing.sign * (from + d));
    Line::through(run, shape.iter().map(place).collect()).unwrap()
}

/// Every pair of shapes as front and back, on each axis, either way, along either tangent.
fn walls() -> impl Iterator<Item = Wall> {
    let ways = (0..3).flat_map(|axis| [1., -1.].map(|sign| Facing { axis, sign }));
    let runs = [(0, 0), (0, 1), (1, 0), (1, 1)];
    ways.flat_map(move |facing| {
        runs.into_iter().flat_map(move |(a, b)| {
            SHAPES.into_iter().flat_map(move |front| {
                SHAPES.into_iter().map(move |back| Wall {
                    facing,
                    front: line(front, a, facing, 0.),
                    back: line(back, b, facing, 20.),
                })
            })
        })
    })
}

/// Those of a window of three by three panes under an arch.
fn panes() -> Vec<Vec<Vec2>> {
    let text = r#"{ "columns": 3, "rows": 3, "rail": 1, "row_height": 31.6 }"#;
    let grid: Grid = serde_json::from_str(text).unwrap();
    grid.panes(SIZE, Some(RISE), 1.5)
}

fn vertices(brush: &Brush) -> Vec<Vec3> {
    let sides = 0..brush.planes.len();
    sides.flat_map(|i| polygon::side(brush, i)).collect()
}

fn flat(facing: Facing, p: Vec3) -> Vec2 {
    let (a, b) = facing.tangents();
    Vec2::new(p[a], p[b])
}

#[test]
fn the_sides_of_a_hole_run_from_line_to_line() {
    let panel = panel();
    for wall in walls() {
        for rise in [None, Some(12.)] {
            let hole = Hole { rect: area(), rise };
            let outline = hole.outline();
            let sides = wall.sides(hole, |_| &panel);
            assert_eq!(sides.len(), outline.len());
            for (i, side) in sides.iter().enumerate() {
                let (p, q) = (outline[i], outline[(i + 1) % outline.len()]);
                let at = |v: &modkit_core::Vertex| {
                    let place = flat(wall.facing, v.position);
                    let across = v.position[wall.facing.axis];
                    let on = |l: &Line| (l.at(place) - across).abs() < 0.01;
                    assert!(on(&wall.front) || on(&wall.back), "{wall:?}");
                    assert!((q - p).normalize().perp_dot(place - p).abs() < 0.01);
                    assert!(v.normal[wall.facing.axis].abs() < 1e-5);
                    assert!(flat(wall.facing, v.normal).dot(MIN + SIZE / 2. - place) > 0.);
                };
                side.vertices.iter().for_each(at);
                let corner = |i: u32| side.vertices[i as usize].position;
                let triangles = side.indices.as_chunks::<3>().0.iter();
                let covered: f32 = triangles.map(|t| polygon::area(t.map(corner))).sum();
                let steps = 400;
                let depth = |k: i32| {
                    let place = p.lerp(q, (k as f32 + 0.5) / steps as f32);
                    (wall.front.at(place) - wall.back.at(place)) * wall.facing.sign
                };
                let whole = (0..steps).map(depth).sum::<f32>() / steps as f32 * p.distance(q);
                assert!(
                    (covered - whole).abs() < 0.02 * whole.max(1.),
                    "{covered} {whole} {wall:?}"
                );
            }
        }
    }
}

#[test]
fn the_volume_of_a_hole_is_convex_and_goes_past_both_sides() {
    for wall in walls() {
        for rise in [None, Some(12.)] {
            let hole = Hole { rect: area(), rise };
            let brush = wall.volume(hole, FACE).unwrap();
            assert!(!vertices(&brush).is_empty());
            let middle = MIN + SIZE / 2.;
            for corner in hole.outline() {
                let place = corner.lerp(middle, 0.001);
                for across in [wall.front.at(place), wall.back.at(place), FACE] {
                    let (a, b) = wall.facing.tangents();
                    let mut p = Vec3::ZERO;
                    (p[a], p[b], p[wall.facing.axis]) = (place.x, place.y, across);
                    let inside = |q: &modkit_core::Plane| q.normal.dot(p) <= q.distance + 0.01;
                    assert!(brush.planes.iter().all(inside));
                }
            }
        }
    }
}

/// What is refused is what comes out of the wall anywhere, and nothing else.
#[test]
fn what_stands_in_a_wall_comes_out_of_neither_side() {
    let panes = panes();
    let views: Vec<&[Vec2]> = panes.iter().map(Vec::as_slice).collect();
    for wall in walls() {
        let follows = wall.front.chords(|run| knots(area(), &views, run));
        for from in [follows, Line::flat(FACE)] {
            for depth in [0.5, 1.5, 3., 5.5, 8., 14., 18.5, 21.5, 25.] {
                let filling = Filling {
                    from: from.clone(),
                    depth: Some(depth),
                    half: 1.,
                };
                let stood = wall.stand(area(), filling);
                let mut out = f32::NEG_INFINITY;
                for (i, j) in (0..=32).flat_map(|i| (0..=20).map(move |j| (2 * i, 4 * j))) {
                    let place = MIN + Vec2::new(i as f32, j as f32);
                    let middle = from.at(place) - depth * wall.facing.sign;
                    let before = (middle - wall.front.at(place)) * wall.facing.sign + 1.;
                    let after = (wall.back.at(place) - middle) * wall.facing.sign + 1.;
                    out = out.max(before).max(after);
                }
                if out > 0.02 {
                    assert!(stood.is_err(), "{out} out at {depth}: {wall:?}");
                } else if out < -0.2 {
                    assert!(stood.is_ok(), "{out} at {depth}: {stood:?} {wall:?}");
                }
            }
        }
    }
}

#[test]
fn a_window_follows_its_wall_in_convex_pieces_inside_it() {
    let (panes, panel) = (panes(), panel());
    let views: Vec<&[Vec2]> = panes.iter().map(Vec::as_slice).collect();
    let pose = crate::angled::Pose::new([0.; 3]);
    for wall in walls() {
        let from = wall.front.chords(|run| knots(area(), &views, run));
        let filling = Filling {
            from,
            depth: None,
            half: 1.,
        };
        let middle = wall.stand(area(), filling).unwrap();
        let bars = Bars {
            facing: wall.facing,
            middle: &middle,
            at: MIN + SIZE / 2.,
            depth: (-1., 1.),
            panel: &panel,
            paint: None,
        };
        let (surfaces, mut brushes) = bars.build(&arch::outline(SIZE, RISE), &views, false);
        assert_eq!(panes.len(), 9);
        let within = |p: Vec3| {
            let (place, across) = (flat(wall.facing, p), p[wall.facing.axis]);
            let depth = |l: &Line| (l.at(place) - across) * wall.facing.sign;
            assert!(depth(&wall.front) > -0.02 && depth(&wall.back) < 0.02);
            assert!((depth(&middle).abs() - 1.).abs() < 0.02, "{p} {wall:?}");
        };
        for brush in &mut brushes {
            let built = vertices(brush);
            assert!(built.len() >= 18, "{wall:?}");
            built.iter().copied().for_each(within);
            // It stays solid with the axial sides that the game adds.
            pose.solid(brush);
            assert!(vertices(brush).len() >= 18, "{wall:?}");
        }
        for face in &surfaces {
            let on = |b: &Brush| {
                let on = |p: Vec3| {
                    b.planes
                        .iter()
                        .all(|q| q.normal.dot(p) <= q.distance + 0.02)
                };
                face.vertices.iter().all(|v| on(v.position))
            };
            assert!(brushes.iter().any(on), "a face on no bar: {wall:?}");
        }
        // Each pane is in one straight piece of the line.
        for cell in &panes {
            let shown = vec![true; cell.len()];
            let cell: Vec<Vec2> = cell.iter().map(|p| p + MIN + SIZE / 2.).collect();
            assert_eq!(middle.cut(&cell, &shown).len(), 1);
        }
    }
}

#[test]
fn points_in_one_plane_make_a_flat_line() {
    let line = |points: &[[f32; 2]]| Line::through(0, points.iter().map(|&p| p.into()).collect());
    assert_eq!(line(&[[0., 4.], [9., 4.], [20., 4.]]), Ok(Line::flat(4.)));
    assert_eq!(
        line(&[[20., 9.], [10., 5.], [0., 1.]]),
        line(&[[0., 1.], [20., 9.]])
    );
    assert!(!line(&[[0., 1.], [20., 9.]]).unwrap().is_flat());
    for bad in [
        &[[0., 1.], [0., 2.]][..],
        &[[0., 1.], [9., 2.], [5., 3.]],
        &[],
    ] {
        assert!(line(bad).is_err());
    }
}

#[test]
fn the_edges_of_a_cut_are_not_shown() {
    let line = Line::through(0, vec![Vec2::ZERO, Vec2::new(10., 0.), Vec2::new(20., 5.)]).unwrap();
    let square = [[2., 0.], [18., 0.], [18., 9.], [2., 9.]].map(Vec2::from);
    let parts = line.cut(&square, &[true; 4]);
    assert_eq!(parts.len(), 2);
    for (points, shown) in parts {
        assert_eq!(points.len(), 4);
        for i in 0..4 {
            let along = points[i].x == 10. && points[(i + 1) % 4].x == 10.;
            assert_eq!(shown[i], !along, "{points:?}");
        }
    }
}
