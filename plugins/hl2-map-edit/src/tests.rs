use crate::brush::{self, Paint, SIDES, Sides, Texture};
use crate::edit::{self, Edit, TextureSpec, apply, takes_live};
use crate::geometry::{Aabb, Facing, Rect, rect_minus, triangle_minus_rect};
use glam::{Vec2, Vec3};
use modkit_core::{Vertex, World};

fn vertex(position: Vec3, uv: Vec2) -> Vertex {
    Vertex {
        position,
        uv,
        color: [255; 4],
        light_uv: uv * 0.5,
        skin: None,
        normal: Vec3::X,
    }
}

fn cube(min: f32, max: f32) -> Aabb {
    Aabb {
        min: Vec3::splat(min),
        max: Vec3::splat(max),
    }
}

fn side(text: &str) -> Facing {
    Facing::parse(text).unwrap()
}

/// Area of the faces on the plane `facing.axis = at` that face `facing`.
fn face_area(world: &World, facing: Facing, at: f32) -> f32 {
    let mut area = 0.;
    for s in &world.surfaces {
        for t in s.indices.chunks(3) {
            let p: Vec<Vec3> = t.iter().map(|&i| s.vertices[i as usize].position).collect();
            if p.iter().any(|v| (v[facing.axis] - at).abs() > 0.01) {
                continue;
            }
            let front = -(p[1] - p[0]).cross(p[2] - p[0]);
            if front.dot(facing.normal()) > 0. {
                area += front.length() / 2.;
            }
        }
    }
    area
}

/// A world holding one 64-unit plaster cube, brush 0.
fn one_cube() -> World {
    let mut world = World::default();
    brush::add(
        &mut world,
        cube(0., 64.),
        &Sides::all("Plaster/Wall", Texture::default()),
        brush::SOLID,
    );
    world
}

#[test]
fn rect_minus_covers_outer_area_once() {
    let outer = Rect {
        min: Vec2::ZERO,
        max: Vec2::new(10., 10.),
    };
    let holes = [
        Rect {
            min: Vec2::new(2., 2.),
            max: Vec2::new(4., 8.),
        },
        Rect {
            min: Vec2::new(6., 1.),
            max: Vec2::new(8., 3.),
        },
    ];
    let pieces = rect_minus(outer, &holes);
    let area: f32 = pieces
        .iter()
        .map(|r| (r.max - r.min).x * (r.max - r.min).y)
        .sum();
    assert!((area - (100. - 12. - 4.)).abs() < 1e-4);
}

#[test]
fn triangle_minus_rect_keeps_affine_uvs() {
    let tri = [
        vertex(Vec3::new(0., 0., 0.), Vec2::new(0., 0.)),
        vertex(Vec3::new(0., 10., 0.), Vec2::new(1., 0.)),
        vertex(Vec3::new(0., 0., 10.), Vec2::new(0., 1.)),
    ];
    let hole = Rect {
        min: Vec2::new(1., 1.),
        max: Vec2::new(3., 3.),
    };
    let pieces = triangle_minus_rect(tri, Facing::parse("+x").unwrap().tangents(), hole);
    for v in pieces.iter().flatten() {
        assert!(
            (v.uv.x - v.position.y / 10.).abs() < 1e-5
                && (v.uv.y - v.position.z / 10.).abs() < 1e-5
        );
    }
}

#[test]
fn box_subtraction_and_brush_round_trip() {
    let a = Aabb {
        min: Vec3::ZERO,
        max: Vec3::splat(10.),
    };
    let hole = Aabb {
        min: Vec3::new(2., -1., 2.),
        max: Vec3::new(4., 11., 4.),
    };
    let pieces = a.subtract(hole);
    let volume: f32 = pieces
        .iter()
        .map(|p| (p.max - p.min).x * (p.max - p.min).y * (p.max - p.min).z)
        .sum();
    assert!((volume - (1000. - 40.)).abs() < 1e-3);
    assert_eq!(Aabb::of_brush(&a.brush(1)), Some(a));
}

#[test]
fn quads_are_wound_like_decoded_bsp_faces() {
    let rect = Rect {
        min: Vec2::ZERO,
        max: Vec2::new(10., 10.),
    };
    for text in ["+x", "-x", "+y", "-y", "+z", "-z"] {
        let facing = Facing::parse(text).unwrap();
        let q = crate::geometry::quad("m", facing, 0., rect, 64.);
        for t in q.indices.chunks(3) {
            let p: Vec<Vec3> = t.iter().map(|&i| q.vertices[i as usize].position).collect();
            assert!(
                (p[1] - p[0]).cross(p[2] - p[0]).dot(facing.normal()) < 0.,
                "{text}"
            );
        }
    }
}

#[test]
fn added_brush_has_six_outward_faces_and_is_found() {
    let world = one_cube();
    assert_eq!(world.brushes.len(), 1);
    assert_eq!(world.brush_side_materials[0], vec!["plaster/wall"; 6]);
    for facing in SIDES {
        let at = brush::side_at(cube(0., 64.), facing);
        assert!(
            (face_area(&world, facing, at) - 64. * 64.).abs() < 1e-2,
            "{facing:?}"
        );
    }
    assert_eq!(brush::find(&world, cube(60., 100.)), vec![0]);
    assert!(brush::find(&world, cube(65., 100.)).is_empty());
    assert_eq!(brush::by_bounds(&world, cube(0.4, 63.6)), Some(0));
    let hit = brush::hit(
        &world,
        (Vec3::new(-100., 32., 32.), Vec3::X),
        500.,
        brush::VISIBLE,
    )
    .unwrap();
    assert_eq!(hit.brush, 0);
    assert!((hit.distance - 100.).abs() < 0.5 && hit.normal.x < -0.9);
    assert!(
        brush::hit(
            &world,
            (Vec3::new(-100., 32., 32.), -Vec3::X),
            500.,
            brush::VISIBLE
        )
        .is_none()
    );
}

#[test]
fn removed_brush_keeps_its_index_and_loses_its_faces() {
    let mut world = one_cube();
    brush::add(
        &mut world,
        cube(100., 132.),
        &Sides::all("m", Texture::default()),
        brush::SOLID,
    );
    brush::remove(&mut world, 0).unwrap();
    assert_eq!(world.brushes.len(), 2);
    assert!(world.brushes[0].planes.is_empty() && world.brushes[0].contents == 0);
    assert!(world.brush_side_materials[0].is_empty());
    assert!(face_area(&world, side("+z"), 64.) < 1e-3);
    assert!((face_area(&world, side("+z"), 132.) - 32. * 32.).abs() < 1e-2);
    assert!(
        brush::hit(
            &world,
            (Vec3::new(-100., 32., 32.), Vec3::X),
            150.,
            brush::VISIBLE
        )
        .is_none()
    );
    assert!(brush::remove(&mut world, 0).is_err());
}

#[test]
fn a_cut_through_a_brush_opens_both_faces_and_lines_the_hole() {
    let mut world = one_cube();
    // Through x, 16 wide and 32 tall.
    let hole = Aabb {
        min: Vec3::new(-10., 24., 16.),
        max: Vec3::new(74., 40., 48.),
    };
    let walls = Sides::all("concrete/reveal", Texture::default());
    brush::cut(&mut world, 0, hole, &walls).unwrap();
    let volume: f32 = brush::find(&world, cube(-1., 65.))
        .iter()
        .map(|&i| {
            let b = brush::bounds(&world, i).unwrap();
            let d = b.max - b.min;
            d.x * d.y * d.z
        })
        .sum();
    assert!((volume - (64f32.powi(3) - 64. * 16. * 32.)).abs() < 1e-1);
    for (facing, at) in [(side("-x"), 0.), (side("+x"), 64.)] {
        assert!((face_area(&world, facing, at) - (64. * 64. - 16. * 32.)).abs() < 1e-2);
    }
    // The hole's four walls face into it.
    assert!((face_area(&world, side("+z"), 16.) - 64. * 16.).abs() < 1e-2);
    assert!((face_area(&world, side("-z"), 48.) - 64. * 16.).abs() < 1e-2);
    assert!((face_area(&world, side("+y"), 24.) - 64. * 32.).abs() < 1e-2);
    assert!((face_area(&world, side("-y"), 40.) - 64. * 32.).abs() < 1e-2);
    // Every piece keeps the cube's side materials on the cube's planes; new sides get walls.
    for i in brush::find(&world, cube(-1., 65.)) {
        assert!(
            world.brush_side_materials[i]
                .iter()
                .all(|m| m == "plaster/wall" || m == "concrete/reveal")
        );
    }
    let miss = cube(100., 120.);
    assert!(brush::cut(&mut world, 0, miss, &walls).is_err());
}

#[test]
fn a_turned_texture_maps_its_axes_the_other_way() {
    let facing = Facing { axis: 2, sign: 1. };
    let p = Vec3::new(4., 2., 0.);
    let flat = Texture {
        repeat: 2.,
        ..Texture::default()
    };
    assert_eq!(flat.uv(p, facing), Vec2::new(2., -1.));
    let turned = Texture { angle: 90., ..flat };
    // (x, -y) turned a quarter clockwise is (y, x).
    assert!((turned.uv(p, facing) - Vec2::new(1., 2.)).length() < 1e-5);
}

#[test]
fn paint_changes_one_side_material_and_texture() {
    let mut world = one_cube();
    let paint = Paint {
        material: Some("Metal/Floor".into()),
        texture: Some(Texture {
            repeat: 32.,
            offset: Vec2::new(8., 0.),
            angle: 0.,
        }),
    };
    brush::paint(&mut world, 0, side("+z"), &paint).unwrap();
    let sides = brush::sides(&world, 0).unwrap();
    let top = sides.iter().find(|s| s.facing == side("+z")).unwrap();
    assert_eq!(top.material, "metal/floor");
    let (face, repeat) = top.face.clone().unwrap();
    assert_eq!(face, "metal/floor");
    assert!((repeat - 32.).abs() < 1e-3, "{repeat}");
    let bottom = sides.iter().find(|s| s.facing == side("-z")).unwrap();
    assert_eq!(bottom.material, "plaster/wall");
    assert!((bottom.face.clone().unwrap().1 - 128.).abs() < 1e-3);
    assert!((face_area(&world, side("+z"), 64.) - 64. * 64.).abs() < 1e-2);
}

#[test]
fn reshape_moves_a_brush_and_keeps_its_materials() {
    let mut world = one_cube();
    brush::paint(
        &mut world,
        0,
        side("-x"),
        &Paint {
            material: Some("wood/a".into()),
            texture: None,
        },
    )
    .unwrap();
    let to = Aabb {
        min: Vec3::new(100., 0., 0.),
        max: Vec3::new(120., 64., 200.),
    };
    brush::reshape(&mut world, 0, to, None).unwrap();
    assert_eq!(brush::bounds(&world, 0), Some(to));
    assert_eq!(world.brush_side_materials[0][0], "wood/a");
    assert!(face_area(&world, side("+z"), 64.) < 1e-3);
    assert!((face_area(&world, side("+z"), 200.) - 20. * 64.).abs() < 1e-2);
}

#[test]
fn edits_apply_from_json_and_name_their_brush_by_bounds() {
    let mut world = World::default();
    let edits: Vec<Edit> = serde_json::from_str(
        r#"[
          { "op": "add", "min": [0, 0, 0], "max": [64, 64, 64], "material": "a", "sides": { "+z": "b" } },
          { "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "-z", "material": "c" },
          { "op": "cut", "brush": [[0, 0, 0], [64, 64, 64]], "hole": [[-1, 16, 16], [65, 48, 48]], "material": "r" },
          { "op": "reshape", "brush": [[0, 0, 0], [64, 16, 64]], "min": [0, 0, 0], "max": [64, 8, 64] },
          { "op": "add", "min": [200, 0, 0], "max": [210, 10, 10], "material": "x" },
          { "op": "remove", "brush": [[200, 0, 0], [210, 10, 10]] }
        ]"#,
    )
    .unwrap();
    for e in &edits {
        edit::apply(&mut world, e).unwrap();
    }
    let b = brush::by_bounds(&world, Aabb::from_bounds([[0., 0., 0.], [64., 8., 64.]])).unwrap();
    let top = brush::sides(&world, b).unwrap()[5].clone();
    assert_eq!(top.material, "b");
    assert!(
        brush::by_bounds(
            &world,
            Aabb::from_bounds([[200., 0., 0.], [210., 10., 10.]])
        )
        .is_none()
    );
    // Round trip: what a command appends is what a map file lists.
    let text = serde_json::to_string(&edits).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Edit>>(&text).unwrap(), edits);
}

#[test]
fn bad_edits_are_refused_with_a_reason() {
    let mut world = one_cube();
    let bad = [
        (
            r#"{ "op": "remove", "brush": [[1, 1, 1], [9, 9, 9]] }"#,
            "no brush",
        ),
        (
            r#"{ "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "up", "material": "m" }"#,
            "side up",
        ),
        (
            r#"{ "op": "paint", "brush": [[0, 0, 0], [64, 64, 64]], "side": "+z" }"#,
            "give a material",
        ),
        (
            r#"{ "op": "add", "min": [0, 0, 0], "max": [0, 10, 10], "material": "m" }"#,
            "empty box",
        ),
        (
            r#"{ "op": "add", "min": [0, 0, 0], "max": [8, 10, 10], "material": "m", "texture": { "repeat": 0 } }"#,
            "repeat",
        ),
    ];
    for (text, reason) in bad {
        let e: Edit = serde_json::from_str(text).unwrap();
        let error = edit::apply(&mut world, &e).unwrap_err();
        assert!(error.contains(reason), "{text}: {error}");
    }
    assert_eq!(world.brushes.len(), 1);
}

#[test]
fn erase_cuts_only_faces_facing_the_side() {
    let mut world = one_cube();
    // A face on the +x plane of the cube facing the other way (a neighbour's face).
    brush::add(
        &mut world,
        Aabb {
            min: Vec3::new(64., 0., 0.),
            max: Vec3::new(80., 64., 64.),
        },
        &Sides::all("n", Texture::default()),
        brush::SOLID,
    );
    let rect = Rect {
        min: Vec2::ZERO,
        max: Vec2::splat(64.),
    };
    brush::erase(&mut world, side("+x"), 64., rect);
    assert!(face_area(&world, side("+x"), 64.) < 1e-3);
    assert!((face_area(&world, side("-x"), 64.) - 64. * 64.).abs() < 1e-2);
}

#[test]
fn moving_keeps_each_face_material_and_texture_scale_and_flipped_winding_reads_the_same() {
    let mut world = one_cube();
    let paint = Paint {
        material: Some("tile/a".into()),
        texture: Some(Texture {
            repeat: 32.,
            offset: Vec2::ZERO,
            angle: 0.,
        }),
    };
    brush::paint(&mut world, 0, side("+z"), &paint).unwrap();
    let to = Aabb {
        min: Vec3::new(0., 0., 100.),
        max: Vec3::splat(64.) + Vec3::Z * 100.,
    };
    brush::reshape(&mut world, 0, to, None).unwrap();
    // A host may wind triangles the other way for rendering; sides read the same.
    for s in &mut world.surfaces {
        for t in s.indices.chunks_mut(3) {
            t.swap(1, 2);
        }
    }
    let sides = brush::sides(&world, 0).unwrap();
    let top = sides[5].face.clone().unwrap();
    assert_eq!(top.0, "tile/a");
    assert!((top.1 - 32.).abs() < 1e-3);
    assert!((sides[4].face.clone().unwrap().1 - 128.).abs() < 1e-3);
}

#[test]
fn commands_parse_and_resolve_against_the_world() {
    use crate::command::{self, Command, Outcome, Target, View};
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(String::from).collect() };
    let world = one_cube();
    let ray = View {
        origin: Vec3::new(32., 32., 200.),
        direction: -Vec3::Z,
        grid: 8.,
    };
    let resolve =
        |text: &str| command::resolve(&command::parse(&words(text)).unwrap(), &world, ray);

    let paint = command::parse(&words("paint look look - 64 8 0")).unwrap();
    assert!(matches!(
        &paint,
        Command::Paint {
            brush: Target::Look,
            side: None,
            material: None,
            texture: Some(_)
        }
    ));
    match resolve("paint look look metal/a").unwrap() {
        Outcome::Edit(Edit::Paint {
            brush,
            side,
            material,
            ..
        }) => {
            assert_eq!(brush, [[0.; 3], [64.; 3]]);
            assert_eq!(side, "+z");
            assert_eq!(material.as_deref(), Some("metal/a"));
        }
        other => panic!("{other:?}"),
    }
    match resolve("move 0 0 0 64 64 64 10 0 0").unwrap() {
        Outcome::Edit(Edit::Reshape {
            min, max, texture, ..
        }) => {
            assert_eq!((min, max, texture), ([10., 0., 0.], [74., 64., 64.], None));
        }
        other => panic!("{other:?}"),
    }
    let Outcome::Report(lines) = resolve("look").unwrap() else {
        panic!("look reports")
    };
    assert_eq!(lines[0], "brush 0  64 along x, 64 along y, 64 thick");
    assert!(lines[2].starts_with("  on its +z side: "), "{lines:?}");
    assert!(lines[9].contains("bounds 0 0 0 64 64 64 "), "{lines:?}");
    assert_eq!(lines.len(), 10);
    let Outcome::Report(lines) = resolve("find 200 200 200").unwrap() else {
        panic!("find reports")
    };
    assert_eq!(lines, ["no brush there"]);
    assert!(
        resolve("remove 1 1 1 9 9 9")
            .unwrap_err()
            .contains("no brush")
    );
    for bad in [
        "",
        "paint look",
        "add 0 0 0 1 1 1",
        "remove look extra",
        "find 0 0 x",
    ] {
        assert!(command::parse(&words(bad)).is_err(), "{bad}");
    }
    assert!(!command::parse(&words("look")).unwrap().edits());
    assert!(command::parse(&words("remove look")).unwrap().edits());
}

#[test]
fn look_boxes_stand_on_or_sink_into_the_surface_and_snap_along_it() {
    use crate::command::{self, Outcome, View};
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(String::from).collect() };
    let world = one_cube();
    // Looking down at the top at (30, 35): snapped to (32, 32) on an 8-unit grid.
    let view = View {
        origin: Vec3::new(30., 35., 200.),
        direction: -Vec3::Z,
        grid: 8.,
    };
    let resolve =
        |text: &str| command::resolve(&command::parse(&words(text)).unwrap(), &world, view);
    match resolve("add @look 16 8 32 metal/a").unwrap() {
        Outcome::Edit(Edit::Add { min, max, .. }) => {
            assert_eq!((min, max), ([24., 28., 64.], [40., 36., 96.]));
        }
        other => panic!("{other:?}"),
    }
    match resolve("cut look @look 16 16 20 wood/a").unwrap() {
        Outcome::Edit(Edit::Cut { hole, .. }) => {
            assert_eq!(hole, [[24., 24., 44.], [40., 40., 65.]])
        }
        other => panic!("{other:?}"),
    }
    let Outcome::Report(lines) = resolve("look").unwrap() else {
        panic!("look reports")
    };
    assert!(lines[1].contains("crosshair: 30 35 64, "), "{lines:?}");
    assert_eq!(resolve("grid 16").unwrap(), Outcome::Grid(16.));
    assert!(command::parse(&words("add @look 0 8 8 m")).is_err());
    assert!(command::parse(&words("grid -1")).is_err());
    assert!(!command::parse(&words("grid 4")).unwrap().edits());
}

#[test]
fn spawn_and_kill_resolve_to_live_brush_entity_outcomes() {
    use crate::command::{Outcome, View, parse, resolve};
    let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
    let view = View {
        origin: Vec3::ZERO,
        direction: Vec3::X,
        grid: 1.,
    };
    let world = World::default();
    let spawn = parse(&words("spawn 0 0 0 64 32 16 dev/dev_measuregeneric01 64")).unwrap();
    assert!(!spawn.edits(), "live, not stored");
    let Outcome::Spawn(spec) = resolve(&spawn, &world, view).unwrap() else {
        panic!("a spawn")
    };
    assert_eq!((spec.min, spec.max), ([0., 0., 0.], [64., 32., 16.]));
    assert_eq!(
        (spec.material.as_str(), spec.texture.repeat),
        ("dev/dev_measuregeneric01", 64.)
    );
    let kill = parse(&words("kill 12")).unwrap();
    assert_eq!(resolve(&kill, &world, view).unwrap(), Outcome::Kill(12));
    assert!(
        parse(&words("kill twelve"))
            .unwrap_err()
            .contains("not an entity id")
    );
}

/// `move <entity> <x y z>` and `rotate` set a brush entity's pose live; `move` with a map
/// brush (bounds or `look`) and an offset stays a stored edit.
#[test]
fn move_and_rotate_take_an_entity_id_and_a_map_brush_still_moves_by_an_offset() {
    use crate::command::{Command, Outcome, Target, View, parse, resolve};
    use crate::entity::Pose;
    let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
    let view = View {
        origin: Vec3::ZERO,
        direction: Vec3::X,
        grid: 1.,
    };
    let pose = |origin, angles| Pose {
        entity: 12,
        origin,
        angles,
    };
    for (text, expected) in [
        ("move 12 1 -2 3.5", pose(Some([1., -2., 3.5]), None)),
        ("rotate 12 0 45 -10", pose(None, Some([0., 45., -10.]))),
    ] {
        let command = parse(&words(text)).unwrap();
        assert!(!command.edits(), "{text}: live, not stored");
        let outcome = resolve(&command, &World::default(), view).unwrap();
        assert_eq!(outcome, Outcome::Place(expected), "{text}");
    }
    let size = parse(&words("size 12 -8 -8 0 8 8 64")).unwrap();
    assert!(!size.edits(), "live, not stored");
    let expected = crate::entity::Size {
        entity: 12,
        min: [-8., -8., 0.],
        max: [8., 8., 64.],
    };
    let outcome = resolve(&size, &World::default(), view).unwrap();
    assert_eq!(outcome, Outcome::Size(expected));
    assert_eq!(parse(&words("list")), Ok(Command::List));
    assert!(parse(&words("list all")).is_err());
    // An id then a side names an entity; six numbers still name a map brush.
    let paint = parse(&words("paint 12 all wood/a 64 8")).unwrap();
    assert!(!paint.edits(), "live, not stored");
    let expected = crate::entity::Painting {
        entity: 12,
        side: "all".into(),
        material: Some("wood/a".into()),
        texture: Some(TextureSpec {
            repeat: 64.,
            offset: [8., 0.],
            angle: 0.,
        }),
    };
    let outcome = resolve(&paint, &World::default(), view).unwrap();
    assert_eq!(outcome, Outcome::PaintEntity(expected));
    let map = parse(&words("paint 0 0 0 64 64 64 +z wood/a")).unwrap();
    assert!(matches!(map, Command::Paint { .. }) && map.edits());
    assert!(parse(&words("paint 12 look wood/a")).is_err());
    let by = [1., 2., 3.];
    let look = parse(&words("move look 1 2 3")).unwrap();
    let brush = Target::Look;
    assert_eq!(look, Command::Move { brush, by });
    let brush = Target::Bounds([[0.; 3], [8.; 3]]);
    let bounds = parse(&words("move 0 0 0 8 8 8 1 2 3")).unwrap();
    assert_eq!(bounds, Command::Move { brush, by });
    for bad in [
        "rotate 12 0 45",
        "rotate look 0 45 0",
        "move 12 1 2",
        "rotate 12 0 nan 0",
        "size 12 0 0 0 8 8",
        "size look 0 0 0 8 8 8",
    ] {
        assert!(parse(&words(bad)).is_err(), "{bad}");
    }
}

/// What changes what is solid changes the light around it too, so the map is built again.
#[test]
fn the_live_map_takes_only_paint_as_it_is() {
    use crate::edit::{Edit, apply_live};
    let brush = [[0., 0., 0.], [64., 64., 64.]];
    let reshape = Edit::Reshape {
        brush,
        min: [0.; 3],
        max: [40.; 3],
        texture: None,
    };
    let mut live = one_cube();
    for edit in [Edit::Remove { brush }, reshape] {
        assert!(edit.relights(&live) && apply_live(&mut live, &edit).is_none());
    }
    assert_eq!(live.brushes[0].planes.len(), 6);
}

/// A live paint makes the surfaces the stored one does on load and lists them, but leaves a
/// decal lying on the side, which the running map keeps among its surfaces.
#[test]
fn a_live_paint_matches_the_stored_one_and_leaves_decals() {
    use crate::edit::{Edit, apply, apply_live};
    let brush = [[0., 0., 0.], [64., 64., 64.]];
    let paint = |side: &str, material: &str| Edit::Paint {
        brush,
        side: side.into(),
        material: Some(material.into()),
        texture: Some(TextureSpec {
            repeat: 32.,
            offset: [4., 0.],
            angle: 0.,
        }),
    };
    let mut stored = one_cube();
    let mut live = stored.clone();
    let edit = paint("+z", "Wood/Floor");
    apply(&mut stored, &edit).unwrap();
    let change = apply_live(&mut live, &edit).unwrap().unwrap();
    let shown = |w: &World| {
        let faces = w.surfaces.iter().map(|s| {
            let uv = s.vertices.iter().map(|v| v.uv).collect::<Vec<_>>();
            (s.material.clone(), s.indices.clone(), uv)
        });
        faces.collect::<Vec<_>>()
    };
    assert_eq!(shown(&live), shown(&stored));
    assert_eq!(live.brush_side_materials, stored.brush_side_materials);
    assert_eq!(change.painted, [0]);
    assert_eq!(change.surfaces.len(), 2, "the old face and the new one");
    assert_eq!(change.surfaces.last(), Some(&(live.surfaces.len() - 1)));

    // A decal on the painted side: the next paint moves the face alone.
    let mut decal = live.surfaces.last().unwrap().clone();
    decal.material = "decals/blood1".into();
    live.surfaces.push(decal);
    apply_live(&mut live, &paint("+z", "metal/a"))
        .unwrap()
        .unwrap();
    let drawn = |material: &str| {
        let own = live.surfaces.iter().filter(|s| s.material == material);
        own.map(|s| s.indices.len() / 3).sum::<usize>()
    };
    assert_eq!(drawn("decals/blood1"), 2);
    assert_eq!(drawn("metal/a"), 2);
    assert_eq!(drawn("wood/floor"), 0);

    let all = apply_live(&mut live, &paint("all", "metal/b")).unwrap();
    assert_eq!(all.unwrap().surfaces.len(), 12);
    assert_eq!(live.brush_side_materials[0], ["metal/b"; 6]);

    // A hidden side with only a static prop's triangles on it: the prop stays as it is, even
    // one that shares the side's material.
    let bones = modkit_core::animation::Weights {
        bones: [0; 3],
        weights: [1., 0., 0.],
    };
    for material in ["props/fence", "metal/b"] {
        let mut hidden = live.clone();
        hidden.surfaces.retain(|s| s.material == "metal/b");
        hidden.surfaces.truncate(1);
        let prop = &mut hidden.surfaces[0];
        prop.material = material.into();
        for vertex in &mut prop.vertices {
            vertex.skin = Some(bones.clone());
        }
        let change = apply_live(&mut hidden, &paint("all", "metal/c")).unwrap();
        assert_eq!(change.unwrap().surfaces, [0usize; 0]);
        assert_eq!(hidden.surfaces.len(), 1);
        assert_eq!(hidden.surfaces[0].material, material);
        assert_eq!(hidden.brush_side_materials[0], ["metal/c"; 6]);
    }
    // A side that shows only another material, maybe a decal's, goes through a reload.
    let mut unsure = live.clone();
    for surface in &mut unsure.surfaces {
        surface.material = "decals/blood1".into();
    }
    let before = shown(&unsure);
    assert!(apply_live(&mut unsure, &paint("+z", "metal/c")).is_none());
    assert_eq!(shown(&unsure), before);
}

/// A point on a wall is measured as someone in front of it sees it, whichever way it faces; a
/// sloped brush has no such corner and says so.
#[test]
fn a_looked_at_brush_gives_its_size_and_the_point_on_its_side() {
    let mut world = World::default();
    let b = Aabb::from_bounds([[0., 0., 0.], [100., 20., 50.]]);
    let sides = Sides::all("wall/a", Default::default());
    brush::add(&mut world, b, &sides, brush::SOLID);
    let seen = |world: &World, from: Vec3, direction: Vec3| {
        let hit = brush::hit(world, (from, direction), 1000., brush::VISIBLE).unwrap();
        crate::command::info(world, hit.brush, Some((hit, "here")))
    };
    let lines = seen(&world, Vec3::new(30., -50., 10.), Vec3::Y);
    assert_eq!(lines[0], "brush 0  100 wide, 50 high, 20 deep");
    assert_eq!(lines[1], "  here: 30 0 10, 50 units away");
    let on = "  on its -y side: 30 right, 10 up from its bottom left corner";
    assert_eq!(lines[2], on);
    let lines = seen(&world, Vec3::new(30., 80., 10.), -Vec3::Y);
    assert!(lines[2].contains("+y side: 70 right, 10 up"), "{lines:?}");
    let lines = seen(&world, Vec3::new(-50., 5., 10.), Vec3::X);
    assert_eq!(lines[0], "brush 0  20 wide, 50 high, 100 deep");
    assert!(lines[2].contains("-x side: 15 right, 10 up"), "{lines:?}");

    let normal = Vec3::new(0., -1., 1.).normalize();
    let distance = normal.dot(Vec3::new(0., 0., 25.));
    world.brushes[0]
        .planes
        .push(modkit_core::Plane { normal, distance });
    let lines = seen(&world, Vec3::new(30., -50., 30.), Vec3::Y);
    assert_eq!(
        lines[0],
        "brush 0  not a box; around it 100 x 20 x 50 (x, y, z)"
    );
    assert_eq!(lines[2], "  from its lowest corner: 30 5 30");
}

/// Grass goes where an edit builds, takes away or repaints the ground, and stays elsewhere.
#[test]
fn changed_ground_is_bare() {
    use crate::edit::{Edit, apply, apply_live};
    let ground = [[0., 0., -16.], [128., 128., 0.]];
    let mut world = World::default();
    let sides = Sides::all("nature/dirt", Texture::default());
    brush::add(&mut world, crate::edit::aabb(ground).unwrap(), &sides, 1);
    world.bare.clear();
    let bare = |world: &World, p: Vec3| {
        let inside = |[min, max]: &[Vec3; 2]| p.cmpge(*min).all() && p.cmple(*max).all();
        world.bare.iter().any(inside)
    };
    let grass = Vec3::new(64., 64., 0.);
    let paint = |side: &str| Edit::Paint {
        brush: ground,
        side: side.into(),
        material: Some("concrete/floor".into()),
        texture: None,
    };
    let edited = |edit: &Edit| {
        let mut world = world.clone();
        apply(&mut world, edit).unwrap();
        world
    };
    assert!(!bare(&edited(&paint("+x")), grass));
    assert!(bare(&edited(&paint("+z")), grass));
    let mut live = world.clone();
    apply_live(&mut live, &paint("+z")).unwrap().unwrap();
    assert!(bare(&live, grass));
    assert!(bare(&edited(&Edit::Remove { brush: ground }), grass));
    let step = edited(&Edit::Add {
        min: [32., 32., 0.],
        max: [96., 96., 16.],
        material: "stone/a".into(),
        sides: Default::default(),
        texture: Default::default(),
    });
    assert!(bare(&step, grass) && !bare(&step, Vec3::new(16., 16., 0.)));
}

/// A look that lets light through makes an added box a window, as the map's compiler would, and
/// covering it solid again; what is uncovered beside it takes the material without the look.
/// Paint that glows, or takes a glow away, lights what is around: the map is built again for it.
#[test]
fn a_glow_is_not_painted_live() {
    let mut world = World::default();
    let edit = |text: &str| serde_json::from_str::<Edit>(text).unwrap();
    let paint = |material: &str| {
        edit(&format!(
            r#"{{ "op": "paint", "brush": [[0, 0, 0], [8, 8, 8]], "side": "+z", "material": "{material}" }}"#
        ))
    };
    let add = r#"{ "op": "add", "min": [0, 0, 0], "max": [8, 8, 8], "material": "a/b" }"#;
    apply(&mut world, &edit(add)).unwrap();
    assert!(takes_live(&world, &paint("a/c?tint=1,2,3")));
    let glowing = paint("a/c?glow=0.5");
    assert!(!takes_live(&world, &glowing));
    apply(&mut world, &glowing).unwrap();
    assert!(!takes_live(&world, &paint("a/c")));
}

#[test]
fn a_see_through_box_is_a_window_until_it_is_covered() {
    let mut world = World::default();
    let (min, max) = ([0., 0., 0.], [64., 64., 64.]);
    let glass = "a/glass?opacity=0.5";
    let add = Edit::plain_box([min, max], glass, TextureSpec::default());
    apply(&mut world, &add).unwrap();
    assert_eq!(world.brushes[0].contents, 2 | 0x1000_0000);
    assert!(brush::is_seen_through(&world, 0));
    let paint = |side: &str, material: &str| Edit::Paint {
        brush: [min, max],
        side: side.into(),
        material: Some(material.into()),
        texture: None,
    };
    let refused = apply(&mut world, &paint("+x", glass)).unwrap_err();
    assert!(refused.contains("opacity"), "{refused}");
    assert!(!takes_live(&world, &paint("+x", "a/wall")));
    apply(&mut world, &paint("+x", "a/wall")).unwrap();
    assert_eq!(world.brushes[0].contents, 2 | 0x1000_0000, "five are left");
    apply(&mut world, &paint("all", "a/wall?tint=1,2,3")).unwrap();
    assert_eq!(world.brushes[0].contents, brush::SOLID);
    assert!(takes_live(&world, &paint("+x", "a/wall")));
}
