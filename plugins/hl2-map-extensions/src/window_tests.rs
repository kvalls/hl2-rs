//! Windows from their descriptor to the world: grids and arches in straight and bent walls, glass
//! of their own for some panes, motion, and what does not go together.

use crate::contents::Glazed;
use crate::{DESCRIPTORS, MapExtensions};
use glam::{Vec2, Vec3};
use modkit_core::world_extension::WorldExtension;
use modkit_core::{BrushModel, Entity, World};

const RED: &str = r#"{ "id": "glass.red", "kind": "glass", "classname": "func_breakable", "thickness": 0.4,
    "material": { "base": "glass/clear", "tint": [255, 0, 0] } }"#;
const FRAME: &str = r#""frame": { "panel": "trim.wood", "width": 2, "depth": 2 }"#;

/// The window `keys` 64 by 96 in a facade 128 wide around the origin that faces `facing`, with
/// `more` of the map file at it, over a street wall that is flat or bends in the middle.
fn built(keys: &str, facing: i32, bent: bool, more: &str) -> Result<World, String> {
    let corner = match facing {
        0 => [0, -64],
        90 => [64, 0],
        180 => [0, 64],
        _ => [-64, 0],
    };
    let (min, max) = match facing {
        0 => ([-216, -64], [-16, 64]),
        90 => ([-64, -216], [64, -16]),
        180 => ([16, -64], [216, 64]),
        _ => ([-64, 16], [64, 216]),
    };
    let profile = match bent {
        true => r#""profile": [[0, 6], [44, 0], [84, 0], [128, 6]], "#,
        false => "",
    };
    let [x, y] = corner;
    let map = format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "room.basic",
        "facades": [{{ "facade_id": "f", "corner": [{x}, {y}, 0], "facing": {facing}, {profile}
            "width": 128, "height": 128,
            "openings": [{{ "opening": "w", "x": 32, "y": 16, "to": "a"{more} }}] }}],
        "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "a", "min": {min:?}, "max": {max:?} }}] }}] }}] }}"#
    );
    let window = format!(r#"{{ "id": "w", "kind": "window", "width": 64, "height": 96, {keys} }}"#);
    let descriptors = [DESCRIPTORS, &[RED, &window]].concat();
    let extensions = MapExtensions::parse(&descriptors, &[&map])?;
    let mut world = World::default();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    Ok(world)
}

fn panes(world: &World) -> Vec<(&Entity, &BrushModel)> {
    let glass = world.entities.iter();
    let glass = glass.filter(|e| e.class() == "func_breakable");
    glass.map(|e| (e, model(world, e))).collect()
}

fn model<'a>(world: &'a World, entity: &Entity) -> &'a BrushModel {
    let id: usize = entity.get("model").unwrap()[1..].parse().unwrap();
    world.brush_models.iter().find(|m| m.id == id).unwrap()
}

fn name(entity: &Entity) -> &str {
    entity.get("targetname").unwrap()
}

fn blocked(world: &World, from: Vec3, to: Vec3) -> bool {
    let hit = world.trace(from, to, Vec3::ZERO, Vec3::ZERO);
    hit.fraction < 1. || hit.start_solid
}

/// Every pane of a grid is flat and on its own, whatever the wall and the number of panes, and
/// one looks and shoots between the bars, not through them.
#[test]
fn a_grid_of_any_size_stands_in_any_wall() {
    for shape in [r#""rectangle""#, r#"{ "arch": { "rise": 12 } }"#] {
        for (columns, rows) in [(2, 4), (4, 2), (1, 3), (3, 1), (5, 5)] {
            for bent in [false, true] {
                let keys = format!(
                    r#""shape": {shape}, "glass": "glass.window", {FRAME},
                    "grid": {{ "columns": {columns}, "rows": {rows} }}"#
                );
                let world = built(&keys, 0, bent, "").unwrap();
                let what = format!("{shape} {columns} {rows} {bent}");
                let panes = panes(&world);
                assert_eq!(panes.len(), columns * rows, "{what}");
                for (n, (entity, pane)) in panes.iter().enumerate() {
                    assert_eq!(name(entity), format!("f_0_glass_{n}"));
                    let [front, back] = &pane.surfaces[..] else {
                        panic!("{what}: a pane has two sides");
                    };
                    let normal = front.vertices[0].normal;
                    assert!((normal + back.vertices[0].normal).length() < 1e-4);
                    let at = front.vertices[0].position.dot(normal);
                    for v in &front.vertices {
                        assert!((v.position.dot(normal) - at).abs() < 0.01, "{what}");
                    }
                    // Its front looks the way of the side that is further out.
                    assert!(at > back.vertices[0].position.dot(normal), "{what}");
                    let origin = entity.origin();
                    let points = front.vertices.iter().map(|v| v.position);
                    let middle = origin + points.sum::<Vec3>() / front.vertices.len() as f32;
                    let (from, to) = (middle + Vec3::X * 20., middle - Vec3::X * 40.);
                    assert!(!blocked(&world, from, to), "{what}: pane {n}");
                }
                let bar = |y: f32, z: f32| {
                    let from = Vec3::new(20., y, 16. + z);
                    assert!(
                        blocked(&world, from, from - Vec3::X * 60.),
                        "{what} {y} {z}"
                    );
                };
                bar(-31., 40.);
                bar(31., 40.);
                bar(3., 1.);
                for column in 1..columns {
                    bar(-30. + 60. / columns as f32 * column as f32, 50.3);
                }
                for row in 1..rows {
                    bar(-28., 2. + 92. / rows as f32 * row as f32);
                }
            }
        }
    }
}

/// A column counts from the left as one faces the window, on every side of a building, and the
/// other panes keep the glass of the window or of the map file.
#[test]
fn one_pane_of_a_grid_has_glass_of_its_own() {
    let keys = format!(
        r#""glass": "glass.window", {FRAME}, "shape": {{ "arch": {{ "rise": 12 }} }},
        "grid": {{ "columns": 3, "rows": 2, "panes": [{{ "column": 1, "row": 2, "glass": "glass.red" }}] }}"#
    );
    let frosted = r#", "glass": "glass.frosted", "angle": 90"#;
    for (facing, left) in [
        (0, Vec3::NEG_Y),
        (90, Vec3::X),
        (180, Vec3::Y),
        (270, Vec3::NEG_X),
    ] {
        for (more, rest) in [("", "clock_glass001"), (frosted, "frostedglass_01a")] {
            let world = built(&keys, facing, false, more).unwrap();
            let mut red = 0;
            for (_, pane) in panes(&world) {
                let material = &pane.surfaces[0].material;
                let middle = (pane.mins + pane.maxs) / 2.;
                if middle.dot(left) > 10. && middle.z > 10. {
                    assert_eq!(material, "glass/clear?tint=255,0,0", "{facing}");
                    red += 1;
                } else {
                    assert!(material.contains(rest), "{facing}: {material}");
                }
            }
            assert_eq!(red, 1, "{facing}");
        }
    }
}

/// A window that turns or slides is a door with panes, each a part of it.
#[test]
fn a_window_moves_as_its_descriptor_says() {
    let grid = r#""grid": { "columns": 2, "rows": 2 }"#;
    for (motion, class, room) in [
        (
            r#"{ "turn": { "hinge": "bottom", "degrees": 15 } }"#,
            "func_door_rotating",
            4.,
        ),
        (r#"{ "slide": "up" }"#, "func_door", 0.),
    ] {
        let casing = match room > 0. {
            true => r#", "casing": { "panel": "trim.painted", "width": 2, "depth": 8, "stop": 1 }"#,
            false => "",
        };
        let keys = format!(r#""glass": "glass.red", {FRAME}, {grid}, "motion": {motion}{casing}"#);
        let world = built(&keys, 180, false, "").unwrap();
        let sash = world.entities.iter().find(|e| e.class() == class).unwrap();
        let size = model(&world, sash).maxs - model(&world, sash).mins;
        assert!(size.distance(Vec3::new(2., 64. - room, 96. - room)) < 1e-3);
        let panes = panes(&world);
        assert_eq!(panes.len(), 4);
        for (entity, pane) in panes {
            assert_eq!(entity.get("parentname"), Some("f_0"));
            assert_eq!(pane.surfaces[0].material, "glass/clear?tint=255,0,0");
            assert!((pane.mins + pane.maxs).length() < 1e-3, "about its middle");
        }
        let frames = world.entities.iter();
        let frames = frames.filter(|e| name(e) == "f_0_frame").count();
        assert_eq!(frames, usize::from(room > 0.));
    }
}

/// A fixed window shows a picture on its bars as one that moves does, once over all of them.
#[test]
fn a_fixed_frame_shows_a_picture() {
    let keys = format!(
        r#""glass": "glass.window", {FRAME}, "grid": {{ "columns": 2, "rows": 1 }}, "picture":
        {{ "material": "a/picture", "texture_px": [100, 200], "face_px": [10, 20, 60, 120] }}"#
    );
    for facing in [0, 90, 180, 270] {
        let world = built(&keys, facing, false, "").unwrap();
        let shown = world.surfaces.iter().filter(|s| s.material == "a/picture");
        let mut sides = [false; 2];
        for face in shown {
            let normal = face.vertices[0].normal;
            sides[usize::from(normal.x + normal.y > 0.)] = true;
            let right = Vec3::Z.cross(normal);
            for v in &face.vertices {
                let u = 0.35 + v.position.dot(right) * 0.5 / 64.;
                let v_down = 0.35 - (v.position.z - 64.) * 0.5 / 96.;
                assert!(v.uv.distance(Vec2::new(u, v_down)) < 1e-4, "{facing}");
            }
        }
        assert_eq!(sides, [true; 2]);
    }
}

/// The turn of a pane's texture is about its own middle, wherever that is in the window.
#[test]
fn the_glass_of_a_grid_turns_pane_by_pane() {
    let keys = format!(
        r#""glass": "glass.frosted", "angle": 90, {FRAME}, "grid": {{ "columns": 2, "rows": 2,
           "panes": [{{ "column": 1, "row": 1, "angle": -90 }}] }}"#
    );
    for (more, angle) in [("", 90.), (r#", "angle": 30"#, 30.)] {
        let world = built(&keys, 180, false, more).unwrap();
        for (entity, pane) in panes(&world) {
            let degrees: f32 = if name(entity) == "f_0_glass_1" {
                -90.
            } else {
                angle
            };
            let (sin, cos) = degrees.to_radians().sin_cos();
            for face in &pane.surfaces {
                let middle = face.vertices.iter().map(|v| v.uv).sum::<Vec2>() / 4.;
                assert!(middle.distance(Vec2::splat(0.5)) < 1e-4, "{middle}");
                // The bottom edge runs along +Y, to the left as seen from the street.
                let delta = face.vertices[1].uv - face.vertices[0].uv;
                let side = face.vertices[0].normal.x;
                assert!(delta.distance(Vec2::new(cos * side, sin)) < 1e-4, "{delta}");
            }
        }
    }
}

#[test]
fn a_fixed_pane_and_a_moving_leaf_can_share_an_opening() {
    let door = r#"{ "id": "d", "kind": "opening", "width": 48, "height": 108,
        "glass": "glass.window", "leaf": "door.hinged.leaf" }"#;
    let catalog = crate::Catalog::parse(&[DESCRIPTORS, &[door]].concat()).unwrap();
    let listed = crate::json::parse(r#"{ "opening": "d", "x": 4 }"#).unwrap();
    let contents = crate::contents::of(&listed, &catalog, 1.).unwrap();
    assert!(contents.leaf.is_some());
    assert!(contents.leaf_panes.is_empty());
    assert_eq!(contents.panes.len(), 1);
    assert_eq!(contents.panes[0].glass, "glass.window");
}

#[test]
fn fixed_arch_has_a_face_under_every_chord() {
    let keys =
        format!(r#""glass": "glass.window", {FRAME}, "shape": {{ "arch": {{ "rise": 12 }} }}"#);
    let world = built(&keys, 0, false, "").unwrap();
    let trim = crate::Catalog::parse(DESCRIPTORS)
        .unwrap()
        .panel("trim.wood")
        .unwrap()
        .material
        .clone();
    let underside = world.surfaces.iter().filter(|s| {
        s.material == trim && s.vertices[0].normal.z < 0. && s.vertices[0].position.z > 80.
    });
    assert_eq!(underside.count(), 8);
    assert_eq!(world.brushes.len(), world.brush_side_materials.len());
}

#[test]
fn what_does_not_go_together_is_refused_by_name() {
    let turn = r#""motion": { "turn": { "hinge": "left", "degrees": 30 } }"#;
    let arch = r#""shape": { "arch": { "rise": 12 } }"#;
    let grid = |keys: &str| format!(r#"{FRAME}, "grid": {{ {keys} }}"#);
    let three = r#""columns": 3, "rows": 3"#;
    let pane = |x: i32, y: i32| {
        format!(r#"{FRAME}, "panes": [{{ "x": {x}, "y": {y}, "width": 20, "height": 20 }}]"#)
    };
    let cases = [
        (format!("{arch}, {FRAME}, {turn}"), "it is fixed"),
        (turn.to_owned(), "needs a frame"),
        (format!(r#"{FRAME}, "panes": []"#), "at least one pane"),
        (format!("{FRAME}, {}", turn.replace("30", "91")), "up to 90"),
        (
            r#""keyvalues": { "health": "5" }"#.into(),
            "belong on its glass",
        ),
        (
            format!(
                r#"{FRAME}, {turn}, "casing": {{ "panel": "trim.wood", "width": 2, "depth": 1, "stop": 1 }}"#
            ),
            "room behind",
        ),
        (format!(r#""grid": {{ {three} }}"#), "needs a frame"),
        (
            format!(r#"{}, "panes": []"#, grid(three)),
            "takes one of them",
        ),
        (
            format!(
                r#"{FRAME}, "casing": {{ "panel": "trim.wood", "width": 2, "depth": 8, "stop": 1 }}"#
            ),
            "takes no casing",
        ),
        (grid(r#""columns": 0, "rows": 3"#), "0 by 3 panes"),
        (grid(r#""columns": 3, "rows": 99"#), "3 by 99 panes"),
        (
            grid(r#""columns": 30, "rows": 3, "bar": 2.5"#),
            "no room for its panes",
        ),
        (grid(&format!(r#"{three}, "rail": 0"#)), "is not over 0"),
        (
            grid(&format!(
                r#"{three}, "panes": [{{ "column": 4, "row": 1 }}]"#
            )),
            "no pane in column 4 of row 1",
        ),
        (
            grid(&format!(
                r#"{three}, "panes": [{{ "column": 1, "row": 1 }}, {{ "column": 1, "row": 1 }}]"#
            )),
            "twice",
        ),
        (
            grid(&format!(
                r#"{three}, "panes": [{{ "column": 1, "row": 1, "glass": "nope" }}]"#
            )),
            "unknown glass nope",
        ),
        (
            format!(
                r#"{arch}, {}"#,
                grid(&format!(r#"{three}, "row_height": 45"#))
            ),
            "no room for its panes",
        ),
        (
            r#""shape": { "arch": { "rise": 0 } }"#.to_owned(),
            "rise over 0",
        ),
        (
            r#""shape": { "arch": { "rise": 96 } }"#.to_owned(),
            "only 96 high",
        ),
        (pane(50, 20), "does not fit inside its frame, 64 by 96"),
        (format!("{arch}, {}", pane(2, 74)), "does not fit inside"),
        (
            r#""frame": { "panel": "nope", "width": 2, "depth": 2 }"#.to_owned(),
            "unknown panel nope",
        ),
        (
            r#""frame": { "panel": "trim.wood", "width": 32, "depth": 2 }"#.to_owned(),
            "does not fit 64 by 96",
        ),
    ];
    for (keys, expected) in cases {
        let e = built(&format!(r#""glass": "glass.window", {keys}"#), 0, false, "");
        let e = e.err().unwrap_or_else(|| panic!("accepted: {keys}"));
        assert!(e.starts_with("w ") && e.contains(expected), "{keys}: {e}");
    }
}

#[test]
fn a_bad_size_override_names_the_opening_in_the_map() {
    let e = built(
        &format!(r#""glass": "glass.window", {FRAME}, "grid": {{ "columns": 3, "rows": 3 }}"#),
        0,
        false,
        r#", "width": 8"#,
    );
    let e = e.err().unwrap();
    assert!(
        e.contains("b/facades/f/openings/0: w does not fit 8 by 96"),
        "{e}"
    );
}

/// The original dimensions of the bay arch's panes, in entity order.
#[test]
fn the_station_arch_keeps_its_nine_panes() {
    let catalog = crate::Catalog::parse(DESCRIPTORS).unwrap();
    let kit = catalog.window("window.arched").unwrap();
    let glazing = (kit.glass.as_str(), 0.);
    let window = crate::contents::window(kit, Vec2::new(61., 80.), glazing, -1.).unwrap();
    let corner = |p: &Glazed| crate::bars::bounds(&p.outline);
    assert_eq!(window.panes.len(), 9);
    for (n, pane) in window.panes.iter().enumerate() {
        let (low, high) = corner(pane);
        let x = [-29., -8.916_67, 10.416_67][n % 3];
        let wide = [18.583_33, 17.833_33, 18.583_33][n % 3];
        let z = [-38.5, -7.9, 23.7][n / 3];
        assert!(low.distance(Vec2::new(x, z)) < 0.01, "{n}: {low}");
        assert!((high.x - low.x - wide).abs() < 0.01, "{n}: {high}");
    }
}
