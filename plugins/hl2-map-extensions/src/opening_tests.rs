//! Openings of a map file in walls that are not flat, from the file to the world.

use crate::MapExtensions;
use crate::geometry::{Aabb, Facing, polygon_brush};
use crate::tests::digest;
use glam::{Vec2, Vec3};
use hl2_map_edit::polygon;
use modkit_core::world_extension::WorldExtension;
use modkit_core::{Surface, Vertex, World};

const DESCRIPTORS: &[&str] = &[
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
    r#"{ "id": "g", "kind": "glass", "classname": "func_breakable", "material": "glass/pane", "thickness": 0.4 }"#,
    r#"{ "id": "arched", "kind": "window", "shape": { "arch": { "rise": 12 } }, "glass": "g",
        "frame": { "panel": "w", "width": 1.5, "depth": 2 }, "grid": { "columns": 3, "rows": 3 } }"#,
    r#"{ "id": "hole", "kind": "opening", "width": 56, "height": 100 }"#,
];
/// Where the wall starts along y: far enough for a leaning plane to be misread as an axial one.
const LEFT: f32 = -2000.;
const ARCH: &str = r#""opening": "arched", "width": 56, "height": 100"#;

fn file(profile: &[[f32; 2]], opening: &str) -> String {
    let profile = match profile {
        [] => String::new(),
        _ => format!(r#""profile": {profile:?}, "#),
    };
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r",
        "facades": [{{ "facade_id": "f", "corner": [0, {LEFT}, 0], "facing": 0, "width": 128, "height": 256,
            "thickness": 24, {profile}"openings": [{{ "x": 20, "y": 64, "to": "a", {opening} }}] }}],
        "storeys": [{{ "z": [0, 256], "rooms": [{{ "room_id": "a", "min": [-216, {LEFT}], "max": [-24, {}] }}] }}] }}] }}"#,
        LEFT + 128.
    )
}

/// A wall of the map made of one brush and one face for each piece of `profile`.
fn world(profile: &[[f32; 2]]) -> World {
    let mut world = World::default();
    for pair in profile.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|[y, d]| Vec2::new(-d, LEFT + y));
        let points = [a, b, Vec2::new(-24., b.y), Vec2::new(-24., a.y)];
        let up = Facing { axis: 2, sign: 1. };
        let brush = polygon_brush(&points, (0., 256.), up, Vec3::ZERO, 1).unwrap();
        world
            .brush_side_materials
            .push(vec!["brick".into(); brush.planes.len()]);
        world.brushes.push(brush);
        let normal = Vec3::new(b.y - a.y, a.x - b.x, 0.).normalize();
        let corners = [a.extend(0.), b.extend(0.), b.extend(256.), a.extend(256.)];
        world.surfaces.push(Surface {
            background: false,
            material: "brick".into(),
            vertices: corners
                .map(|position| Vertex {
                    position,
                    uv: Vec2::ZERO,
                    color: [255; 4],
                    light_uv: Vec2::ZERO,
                    skin: None,
                    normal,
                })
                .into(),
            indices: vec![0, 2, 1, 0, 3, 2],
            lightmap: Some(0),
            flex_source: None,
        });
    }
    world
}

fn built(wall: &[[f32; 2]], profile: &[[f32; 2]], opening: &str) -> World {
    let mut world = world(wall);
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&file(profile, opening)]).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

/// Slanted map brushes open where the profile says, without a pose, an arch or an outline; a
/// piece of the wall in the facade's own plane opens too, and no brick is left over the hole.
#[test]
fn a_wall_of_slanted_brushes_opens() {
    let shapes: [&[[f32; 2]]; 4] = [
        &[[0., 0.], [40., 0.], [70., 8.], [128., 2.]],
        &[[0., 0.], [128., 3.]],
        &[[0., 9.], [50., 0.], [60., 0.], [128., 9.]],
        &[[0., 0.], [60., 9.], [128., 0.]],
    ];
    for shape in shapes {
        for (opening, high) in [(r#""opening": "hole""#, 163.), (ARCH, 151.)] {
            let world = built(shape, shape, opening);
            // The window's own bars stand between its panes, so it is looked through there.
            for y in [22.5, 30., 48., 66., 73.] {
                for z in [70., 80., high] {
                    let start = Vec3::new(20., LEFT + y, z);
                    let end = Vec3::new(-40., LEFT + y, z);
                    let hit = world.trace(start, end, Vec3::ZERO, Vec3::ZERO);
                    assert_eq!(hit.fraction, 1., "{shape:?} {y} {z}");
                }
            }
            for (y, z) in [(19., 100.), (77., 100.), (48., 63.), (48., 165.)] {
                let start = Vec3::new(20., LEFT + y, z);
                let end = Vec3::new(-40., LEFT + y, z);
                let hit = world.trace(start, end, Vec3::ZERO, Vec3::ZERO);
                assert!(hit.fraction < 0.6, "{shape:?} {y} {z}");
            }
            for face in world.surfaces.iter().filter(|s| s.material == "brick") {
                for t in face.indices.as_chunks::<3>().0 {
                    let t = t.map(|i| face.vertices[i as usize].position);
                    let middle = (t[0] + t[1] + t[2]) / 3.;
                    let (y, z) = (middle.y - LEFT, middle.z);
                    let open = 20. < y && y < 76. && 64. < z && z < high;
                    assert!(!open || polygon::area(t) < 0.01, "brick at {middle}");
                }
            }
            // The pieces and what is left of the brushes they are from say what cut them.
            let named = |i: usize| {
                let of = modkit_core::Provenance::of(&world.provenance, i);
                of.is_some_and(|p| p.path == "b/facades/f")
            };
            let walls = shape.len() - 1;
            let cut = (0..walls).filter(|&i| shape[i][0] < 76. && shape[i + 1][0] > 20.);
            assert!(
                cut.clone().count() > 0 && cut.into_iter().all(named),
                "{shape:?}"
            );
            assert!((walls..world.brushes.len()).any(named));
        }
    }
}

#[test]
fn a_flat_profile_builds_what_no_profile_does() {
    let flat = &[[0., 0.], [50., 0.], [128., 0.]];
    let wall = &[[0., 0.], [128., 0.]];
    for opening in [
        r#""opening": "hole""#,
        r#""opening": "g", "width": 56, "height": 100"#,
        ARCH,
    ] {
        let digest = |profile| digest(&built(wall, profile, opening));
        assert_eq!(digest(flat), digest(&[]), "{opening}");
    }
}

/// A pane without bars is one straight piece from end to end of its opening, under one name.
#[test]
fn a_pane_without_bars_leans_with_its_wall() {
    let shape = &[[0., 0.], [128., 12.8]];
    let pane = r#""opening": "g", "width": 56, "height": 100, "depth": 3"#;
    let world = built(shape, shape, pane);
    let [model] = &world.brush_models[..] else {
        panic!("{} panes", world.brush_models.len());
    };
    let origin = world.entities.last().unwrap().origin();
    assert!(
        origin.abs_diff_eq(Vec3::new(-7.8, LEFT + 48., 114.), 0.01),
        "{origin}"
    );
    let front = &model.surfaces[0];
    for v in &front.vertices {
        let p = v.position + origin;
        let depth = (p.y - LEFT) * 0.1 + 3. - 0.2;
        assert!((p.x + depth).abs() < 0.01, "{p}");
        let normal = Vec3::new(1., 0.1, 0.).normalize();
        assert!(v.normal.abs_diff_eq(normal, 1e-4), "{}", v.normal);
    }
    assert!(Aabb::of_brush(&model.brushes[0]).is_none());
}

/// A room's wall is as thick as the facade in front of each part of it lets it be: nowhere out
/// in the street, and not gone where the facade is thick or ends.
#[test]
fn a_room_wall_stays_behind_a_bent_facade() {
    let shape = &[[0., 0.], [64., 0.], [128., 24.]];
    let text = file(shape, r#""opening": "hole""#)
        .replace(
            &format!("[-24, {}]", LEFT + 128.),
            &format!("[-24, {}]", LEFT + 256.),
        )
        .replace(r#""z": [0, 256]"#, r#""z": [0, 400]"#);
    let mut world = world(shape);
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&text]).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let first = |y: f32, z: f32| {
        let (start, end) = (Vec3::new(40., LEFT + y, z), Vec3::new(-40., LEFT + y, z));
        40. - 80. * world.trace(start, end, Vec3::ZERO, Vec3::ZERO).fraction
    };
    // Before the wall, beside it and above it: the wall first, or the room's own 8 behind.
    for (y, z, at) in [
        (10., 100., 0.),
        (96., 100., -12.),
        (200., 100., -16.),
        (30., 300., -16.),
    ] {
        assert!((first(y, z) - at).abs() < 0.1, "{y} {z}: {}", first(y, z));
    }
}

#[test]
fn a_wall_behind_its_own_back_is_refused() {
    for inset in [24., 30.] {
        let flat = &[[0., inset], [128., inset]];
        let text = file(flat, r#""opening": "hole""#);
        let Err(e) = MapExtensions::parse(DESCRIPTORS, &[&text]) else {
            panic!("accepted {inset}");
        };
        assert!(e.contains("reaches its back"), "{e}");
    }
}

/// A brush of the map with a side that leans a hair is still the box that the plain cut takes.
#[test]
fn a_hair_off_straight_is_still_a_box() {
    let mut leaning = world(&[[0., 0.], [128., 0.4]]);
    let brush = &mut leaning.brushes[0];
    let bounds = Aabb {
        min: Vec3::new(-24., LEFT, 0.),
        max: Vec3::new(0., LEFT + 128., 256.),
    };
    brush.planes.extend(bounds.brush(1).planes);
    assert!(
        Aabb::of_brush(brush)
            .unwrap()
            .min
            .abs_diff_eq(bounds.min, 0.01)
    );
    assert!(
        Aabb::of_brush(brush)
            .unwrap()
            .max
            .abs_diff_eq(bounds.max, 0.01)
    );
    // One that leans more is not, wherever it is.
    let mut more = world(&[[0., 0.], [128., 2.]]);
    more.brushes[0].planes.extend(bounds.brush(1).planes);
    assert!(Aabb::of_brush(&more.brushes[0]).is_none());
    // What is built with such a side still has its box, so it stops light.
    let slight = &[[0., 0.], [128., 0.1]];
    let built = built(slight, slight, ARCH);
    assert!(
        built
            .brushes
            .iter()
            .all(|b| b.planes.is_empty() || Aabb::enclosing(b).is_some())
    );
}

/// An opening where the map has no wall is reported by its number, bent or not.
#[test]
fn an_opening_in_no_wall_is_reported() {
    let file: crate::format::MapExtension =
        crate::json::parse(&file(&[[0., 0.], [128., 3.]], r#""opening": "hole""#)).unwrap();
    let catalog = crate::Catalog::parse(DESCRIPTORS).unwrap();
    let mut empty = World::default();
    let (_, problems, _) = crate::compose::apply(&file, &catalog, &mut empty);
    let missing = "b/facades/f/openings/0: no wall of the map is there";
    assert!(
        problems.iter().any(|p| p.ends_with(missing)),
        "{problems:?}"
    );
}
