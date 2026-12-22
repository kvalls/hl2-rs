use super::*;
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use modkit_core::{OpenedRegion, Surface, Vertex};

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

/// A +x facade face at x = 0 over y 0..128, z 0..256, one texture copy, on a 16-unit brush.
fn facade_world() -> World {
    let corners = [(0., 0.), (128., 0.), (128., 256.), (0., 256.)];
    let vertices = corners
        .iter()
        .map(|&(y, z)| vertex(Vec3::new(0., y, z), Vec2::new(y / 128., 1. - z / 256.)))
        .collect();
    let mut world = World::default();
    world.surfaces.push(Surface {
        background: false,
        material: "maps/m/building/window_a_1_2_3".into(),
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3],
        lightmap: Some(0),
        flex_source: None,
    });
    let wall = Aabb {
        min: Vec3::new(-16., 0., 0.),
        max: Vec3::new(0., 128., 256.),
    };
    world.brushes.push(wall.brush(1));
    world
        .brush_side_materials
        .push(vec!["building/window_a".into(); 6]);
    world
}

const PANELS: &[&str] = &[
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
    r#"{ "id": "g", "kind": "glass", "classname": "func_breakable", "material": "glass/pane", "thickness": 0.4 }"#,
];

/// A map with one building of kit `r`, from JSON arrays of facades and storeys.
fn map_with(facades: &str, storeys: &str) -> String {
    format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r", "facades": {facades}, "storeys": {storeys} }}] }}"#
    )
}

const FACADE: &str = r#"{
    "facade_id": "f", "corner": [0, 0, 0], "facing": 0, "width": 128, "height": 256,
    "openings": [{ "opening": "g", "x": 32, "y": 64, "width": 64, "height": 128, "to": "room" }]
  }"#;

/// One storey holding one room behind the facade.
const ROOM: &str =
    r#"[{ "z": [0, 256], "rooms": [{ "room_id": "room", "min": [-216, 0], "max": [-16, 128] }] }]"#;

/// The facade with `openings` (a JSON array) into its room.
fn facade_with(openings: &str) -> String {
    format!(
        r#"{{ "facade_id": "f", "corner": [0, 0, 0], "facing": 0, "width": 128, "height": 256, "openings": {openings} }}"#
    )
}

/// The facade and its room.
fn map() -> String {
    map_with(&format!("[{FACADE}]"), ROOM)
}

#[test]
fn builtin_data_parses_and_names_known_descriptors() {
    MapExtensions::builtin().expect("built-in descriptors and maps");
}

#[test]
fn unknown_room_kit_is_rejected() {
    let bad = map().replace(r#""kit": "r""#, r#""kit": "missing""#);
    assert!(MapExtensions::parse(PANELS, &[&bad]).is_err());
}

#[test]
fn facade_opening_is_cut_from_face_and_brush_and_room_is_built() {
    let extensions = MapExtensions::parse(PANELS, &[&map()]).unwrap();
    let mut world = facade_world();
    assert_eq!(
        extensions.extend("hl2", "other", &mut world, &crate::NO_MODELS),
        0
    );
    let edits = extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    assert!(edits > 0);
    // The window: y 32..96, z 64..192.
    let face = &world.surfaces[0];
    let inside = Vec3::new(0., 64., 128.);
    for t in face.indices.chunks(3) {
        let c = t
            .iter()
            .map(|&i| face.vertices[i as usize].position)
            .sum::<Vec3>()
            / 3.;
        assert!(
            !(c.y > 32. && c.y < 96. && c.z > 64. && c.z < 192.),
            "triangle left in the opening"
        );
    }
    let area: f32 = face
        .indices
        .chunks(3)
        .map(|t| {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&i| face.vertices[i as usize].position)
                .collect();
            (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.
        })
        .sum();
    assert!(
        (area - (128. * 256. - 64. * 128.)).abs() < 0.5,
        "face area {area}"
    );
    // The brush became pieces around the hole, none covering its middle.
    assert_eq!(world.brushes.len(), world.brush_side_materials.len());
    for brush in &world.brushes {
        let b = Aabb::of_brush(brush).unwrap();
        assert!(
            !(b.contains(inside) && b.min.x < 0. && b.max.x > -16.),
            "brush still fills the opening"
        );
    }
    // Reveals (4) and room panels were appended; the facade wall has no slab. The room's
    // panels are baked into the one new page.
    assert!(world.surfaces.len() > 1 + 4 + 5);
    let page = Some(world.lightmaps.len() - 1);
    assert!(
        world
            .surfaces
            .iter()
            .skip(1)
            .all(|s| s.lightmap.is_none() || s.lightmap == page)
    );
    assert!(world.surfaces.iter().filter(|s| s.lightmap == page).count() >= 5);
}

/// The built-in plaza extension finds its facade on the installed map and cuts it.
#[test]
#[ignore = "needs the owned installation"]
fn owned_plaza_facade_is_found_and_cut() {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    let install = install::discover().unwrap();
    let vfs = Vfs::mount_game(&install, "hl2").unwrap();
    let map = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
    let mut world = Bsp::parse(&map)
        .unwrap()
        .world("d1_trainstation_02")
        .unwrap();
    let (surfaces, brushes) = (world.surfaces.len(), world.brushes.len());
    let edits = MapExtensions::builtin().unwrap().extend(
        "hl2",
        "d1_trainstation_02",
        &mut world,
        &crate::NO_MODELS,
    );
    eprintln!(
        "edits {edits}, surfaces {surfaces} -> {}, brushes {brushes} -> {}",
        world.surfaces.len(),
        world.brushes.len()
    );
    // Two cut brushes, the facade face and its backing, four reveals and the room.
    assert!(world.brushes.len() > brushes + 2, "brushes were not split");
    assert!(
        world.surfaces.len() >= surfaces + 4 + 5,
        "reveals and room missing"
    );
    assert_eq!(world.brushes.len(), world.brush_side_materials.len());
    // Map commands address these individual panes by name, including bay_arch_0_glass_5.
    for (opening, count) in [
        ("bay_arch_0", 9),
        ("square_arch_0", 9),
        ("main_1", 4),
        ("side_1", 4),
        ("side_left_0", 4),
    ] {
        let prefix = format!("{opening}_glass_");
        let panes: Vec<_> = world
            .entities
            .iter()
            .filter(|e| e.get("targetname").is_some_and(|n| n.starts_with(&prefix)))
            .collect();
        assert_eq!(panes.len(), count, "{opening}");
        for (i, pane) in panes.iter().enumerate() {
            assert_eq!(pane.get("targetname").unwrap(), format!("{prefix}{i}"));
            assert_eq!(pane.class(), "func_breakable");
            assert_eq!(pane.get("parentname"), (count == 4).then_some(opening));
        }
    }
}

/// The bounds of a model's surfaces in its idle pose, as drawn.
fn idle_bounds(vfs: &source_assets::vpk::Vfs, model: &str) -> Aabb {
    use source_assets::models;
    let mut world = World::default();
    models::append_rigs(&mut world, vfs, &[model.to_owned()]);
    let bones = world.rigs.values().next().unwrap().matrices("idle", 0.);
    let surfaces = models::read_model(vfs, model, 0).unwrap();
    let posed = surfaces.iter().flat_map(|s| &s.vertices).map(|v| {
        let skin = v.skin.as_ref().unwrap();
        let of = |k: usize| bones[skin.bones[k] as usize].transform_point3(v.position);
        (0..3).map(|k| of(k) * skin.weights[k]).sum::<Vec3>()
    });
    let empty = Aabb {
        min: Vec3::MAX,
        max: Vec3::MIN,
    };
    posed.fold(empty, |b, p| Aabb {
        min: b.min.min(p),
        max: b.max.max(p),
    })
}

#[test]
fn closed_bounds_need_a_model_door_and_a_solid_box() {
    let mut kit = serde_json::json!({
        "kind": "entity", "id": "panel", "classname": "prop_door_rotating",
        "closed_bounds": [[-1, -1, -54], [1, 47, 54]]
    });
    let rejected = |kit: &serde_json::Value| {
        let error = Catalog::parse(&[&kit.to_string()]).expect_err("invalid door");
        assert!(error.contains("closed_bounds"), "{error}");
    };
    rejected(&kit);
    kit["keyvalues"] = serde_json::json!({"model": "models/door.mdl"});
    Catalog::parse(&[&kit.to_string()]).unwrap();
    kit["classname"] = "prop_dynamic".into();
    rejected(&kit);
    kit["classname"] = "prop_door_rotating".into();
    kit["closed_bounds"][1][0] = (-1).into();
    rejected(&kit);
}

/// The leaves of every built-in hinged door fill their opening side by side, edge to edge:
/// no slit to look through around or between them.
#[test]
#[ignore = "needs the owned installation"]
fn owned_door_leaves_fill_their_openings() {
    use source_assets::{install, vpk::Vfs};
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    for (id, leaves) in [("door.plain", 1), ("door.frosted", 2)] {
        let opening = catalog.opening(id).unwrap();
        let mut spans: Vec<_> = (opening.entities.iter())
            .map(|e| {
                let kit = catalog.entity(e).unwrap();
                let b = idle_bounds(&vfs, &kit.keyvalues["model"]);
                assert_eq!(kit.closed_bounds.is_some(), id == "door.plain");
                if let Some(bounds) = kit.closed_bounds {
                    let shadow = Aabb::from_bounds(bounds);
                    assert!(shadow.min.abs_diff_eq(b.min, 0.05), "{id}: {:?}", b.min);
                    assert!(shadow.max.abs_diff_eq(b.max, 0.05), "{id}: {:?}", b.max);
                }
                let turn = if kit.yaw == 180. { -1. } else { 1. };
                let (y0, y1) = (b.min.y * turn, b.max.y * turn);
                let up = [b.min.z, b.max.z].map(|z| z + kit.offset[1]);
                assert!(up[0].abs() < 0.05 && (up[1] - opening.height).abs() < 0.05);
                [y0.min(y1), y0.max(y1)].map(|y| y + kit.offset[0])
            })
            .collect();
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(spans.len(), leaves);
        let mut reached = 0.;
        for [from, to] in spans {
            assert!(
                (from - reached).abs() < 0.05,
                "{id}: slit {reached}..{from}"
            );
            reached = to;
        }
        assert!((reached - opening.width).abs() < 0.05, "{id}: to {reached}");
    }
}

/// A placed doorway at the foot of the facade, through a two-brush wall, into a room at
/// street level.
#[test]
fn placed_door_is_cut_to_the_ground_and_opens_the_room_wall() {
    const DOOR_PANELS: &[&str] = &[
        r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
        r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
        r#"{ "id": "d", "kind": "opening", "width": 48, "height": 100, "entities": ["e"] }"#,
        r#"{ "id": "e", "kind": "entity", "classname": "prop_door_rotating", "keyvalues": { "model": "models/door.mdl" }, "offset": [2, 50, 0] }"#,
    ];
    let facade = facade_with(r#"[{ "opening": "d", "x": 40, "to": "room" }]"#);
    let map = map_with(&format!("[{facade}]"), ROOM);
    let extensions = MapExtensions::parse(DOOR_PANELS, &[&map]).unwrap();
    let mut world = facade_world();
    assert!(extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS) > 0);
    // Walking through at knee height crosses no brush.
    let knee = Vec3::new(-8., 64., 24.);
    for brush in &world.brushes {
        assert!(
            !Aabb::of_brush(brush).unwrap().contains(knee),
            "doorway blocked"
        );
    }
    // The room's facade-side wall (x = -16, facing -x) leaves the doorway open.
    let wall_area: f32 = world
        .surfaces
        .iter()
        .filter(|s| s.vertices.iter().all(|v| (v.position.x + 16.).abs() < 0.01))
        .map(|s| {
            s.indices
                .chunks(3)
                .map(|t| {
                    let p: Vec<Vec3> = t.iter().map(|&i| s.vertices[i as usize].position).collect();
                    (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.
                })
                .sum::<f32>()
        })
        .sum();
    assert!(
        (wall_area - (128. * 256. - 48. * 100.)).abs() < 0.5,
        "wall area {wall_area}"
    );
    // The door hangs in the doorway: hinge 2 units in from its first edge (y 40), 50 up,
    // centred in the cut depth, its leaf turned along +y.
    let door = world.entities.last().unwrap();
    assert_eq!(door.class(), "prop_door_rotating");
    assert_eq!(door.get("origin"), Some("-8 42 50"));
    assert_eq!(door.get("angles"), Some("0 0 0"));
    assert_eq!(door.get("model"), Some("models/door.mdl"));
    // The doorway and the room are opened to visibility, so neither is culled as solid, and an
    // eye in either reads leaf data (the sky) 16 units outside the doorway's middle.
    let outside = Vec3::new(16., 64., 50.);
    for eye in [Vec3::new(-8., 64., 50.), Vec3::new(-100., 64., 128.)] {
        assert_eq!(OpenedRegion::leaf_point(&world.opened, eye), outside);
    }
    let street = Vec3::new(100., 64., 50.);
    assert_eq!(OpenedRegion::leaf_point(&world.opened, street), street);
}

/// A facade's `panel` repaints what the openings leave of its face, texture at the panel's
/// repeat, and keeps the face's baked light; without openings it paints the whole face.
#[test]
fn a_panels_offset_moves_its_texture_up_the_wall() {
    let panel = |offset: &str| -> crate::format::Panel {
        let text =
            format!(r#"{{ "id": "p", "material": "a/p", "thickness": 8, "repeat": 128{offset} }}"#);
        serde_json::from_str(&text).unwrap()
    };
    use crate::geometry::{Facing, Rect};
    let wall = Facing { axis: 0, sign: 1. };
    let rect = Rect {
        min: Vec2::new(0., 192.),
        max: Vec2::new(64., 312.),
    };
    let plain = panel("").quad(wall, 8., rect);
    let moved = panel(r#", "offset": [0, 64]"#).quad(wall, 8., rect);
    assert_eq!(plain.indices, moved.indices);
    for (a, b) in plain.vertices.iter().zip(&moved.vertices) {
        assert_eq!(a.position, b.position);
        assert_eq!(b.uv, a.uv + Vec2::new(0., 0.5));
    }
}

#[test]
fn a_panel_repaints_the_facade_around_its_openings() {
    let area = |world: &World, material: &str| -> f32 {
        let faces = world
            .surfaces
            .iter()
            .filter(|s| s.material.contains(material));
        faces
            .filter(|s| s.lightmap == Some(0))
            .flat_map(|s| s.indices.chunks(3).map(move |t| (s, t)))
            .map(|(s, t)| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.vertices[i as usize].position);
                (b - a).cross(c - a).length() / 2.
            })
            .sum()
    };
    let descriptors = [
        PANELS,
        &[r#"{ "id": "o", "kind": "panel", "material": "brick/outer", "thickness": 8, "repeat": 64 }"#],
    ]
    .concat();
    let painted = r#""repaint": { "panel": "o" }, "openings""#;
    let blank = facade_with("[]").replace(r#""openings""#, painted);
    for (facade, hole) in [
        (FACADE.replace(r#""openings""#, painted), 64. * 128.),
        (blank, 0.),
    ] {
        let map = map_with(&format!("[{facade}]"), ROOM);
        let mut world = facade_world();
        let extensions = MapExtensions::parse(&descriptors, &[&map]).unwrap();
        extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
        assert_eq!(area(&world, "window_a"), 0.);
        assert!((area(&world, "brick/outer") - (128. * 256. - hole)).abs() < 0.1);
        let faces = world.surfaces.iter();
        for v in faces
            .filter(|s| s.material == "brick/outer")
            .flat_map(|s| &s.vertices)
        {
            let uv = Vec2::new(v.position.y, -v.position.z) / 64.;
            assert!(v.uv.distance(uv) < 1e-4);
            let light = Vec2::new(v.position.y / 128., 1. - v.position.z / 256.) * 0.5;
            assert!(v.light_uv.distance(light) < 1e-4);
        }
    }
    let map = map().replace(
        r#""openings""#,
        r#""repaint": { "panel": "nope" }, "openings""#,
    );
    assert!(MapExtensions::parse(&descriptors, &[&map]).is_err());
}

/// A map brush that reaches into a room loses that part, with the faces there; the rest of it
/// still stands, so the outside looks as before.
#[test]
fn a_map_brush_is_taken_out_of_the_rooms() {
    use hl2_map_edit::brush::{Sides, Texture, add};
    let mut world = facade_world();
    let block = Aabb {
        min: Vec3::new(-100., -50., 0.),
        max: Vec3::new(-16., 50., 100.),
    };
    add(
        &mut world,
        block,
        &Sides::all("stone/block", Texture::default()),
        1,
    );
    let extensions = MapExtensions::parse(PANELS, &[&map()]).unwrap();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let solid = |p: Vec3| {
        let mut boxes = world.brushes.iter().filter_map(Aabb::of_brush);
        boxes.any(|b| b.contains(p))
    };
    assert!(!solid(Vec3::new(-60., 25., 50.)), "in the room");
    assert!(solid(Vec3::new(-60., -25., 50.)), "outside it");
    let faces = world
        .surfaces
        .iter()
        .filter(|s| s.material == "stone/block");
    let corners = faces.flat_map(|s| s.indices.iter().map(|&i| s.vertices[i as usize].position));
    let corners: Vec<Vec3> = corners.collect();
    assert!(!corners.is_empty() && corners.iter().all(|p| p.y <= 0.1 || p.x >= -16.1));
}

/// What does not fit the map is said: an opening where the map has no wall, and a wall brush that
/// reaches out of the painted area, which is left as it is.
#[test]
fn a_facade_that_misses_the_map_is_reported() {
    let map = map()
        .replace("\"corner\": [0, 0, 0]", "\"corner\": [0, 0, 40]")
        .replace("\"height\": 256", "\"height\": 200")
        .replace(
            "\"openings\"",
            "\"repaint\": { \"panel\": \"w\" }, \"openings\"",
        );
    let extensions = MapExtensions::parse(PANELS, &[&map]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let report = extensions.take_report().join("\n");
    assert!(
        report.contains("b/facades/f: not repainted from"),
        "{report}"
    );
    assert!(
        world
            .surfaces
            .iter()
            .any(|s| s.material.contains("window_a"))
    );
    let mut empty = World::default();
    extensions.extend("hl2", "m", &mut empty, &crate::NO_MODELS);
    let report = extensions.take_report().join("\n");
    assert!(
        report.contains("b/facades/f/openings/0: no wall of the map is there"),
        "{report}"
    );
}

/// Every material the built-in descriptors name is in the installation.
#[test]
#[ignore = "needs the owned installation"]
fn owned_materials_of_the_descriptors_exist() {
    use source_assets::{install, vpk::Vfs};
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    let catalog = Catalog::parse(DESCRIPTORS).unwrap();
    let mut seen = 0;
    for d in catalog.descriptors.values() {
        let materials = match d {
            Descriptor::Panel(p) => vec![&p.material],
            Descriptor::Glass(g) => vec![&g.material],
            Descriptor::Leaf(l) => (l.picture.iter().map(|p| &p.material)).collect(),
            Descriptor::Fixture(f) => (f.parts.iter())
                .flat_map(|part| {
                    let picture = part.picture.iter().map(|p| &p.material);
                    [&part.material]
                        .into_iter()
                        .chain(part.sides.values())
                        .chain(picture)
                })
                .collect(),
            _ => Vec::new(),
        };
        for material in materials {
            seen += 1;
            let path = format!("materials/{material}.vmt");
            assert!(vfs.read(&path).is_ok(), "{}: no {path}", d.id());
        }
    }
    assert!(seen > 15);
}

#[test]
fn unknown_door_opening_is_rejected() {
    let bad = map().replace(r#""opening": "g""#, r#""opening": "nope""#);
    assert!(MapExtensions::parse(PANELS, &[&bad]).is_err());
}

/// A placed window brings its frame entity and a breakable pane: a thin brush model of its own,
/// centred in the opening and the cut depth, with the glass texture spanning it once.
#[test]
fn placed_window_adds_its_frame_and_a_breakable_pane() {
    const WINDOW: &[&str] = &[
        r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
        r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
        r#"{ "id": "f", "kind": "entity", "classname": "prop_dynamic", "keyvalues": { "model": "models/frame.mdl" }, "offset": [28, 32, 0], "yaw": 90 }"#,
        r#"{ "id": "g", "kind": "glass", "classname": "func_breakable", "material": "glass/pane", "thickness": 0.4, "keyvalues": { "material": "0" } }"#,
        r#"{ "id": "win", "kind": "opening", "width": 56, "height": 64, "entities": ["f"], "glass": "g" }"#,
    ];
    let facade = facade_with(r#"[{ "opening": "win", "x": 36, "y": 72, "to": "room" }]"#);
    let map = map_with(&format!("[{facade}]"), ROOM);
    let extensions = MapExtensions::parse(WINDOW, &[&map]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let frame = world
        .entities
        .iter()
        .find(|e| e.class() == "prop_dynamic")
        .unwrap();
    assert_eq!(frame.get("origin"), Some("-8 64 104"));
    assert_eq!(frame.get("angles"), Some("0 90 0"));
    let glass = world
        .entities
        .iter()
        .find(|e| e.class() == "func_breakable")
        .unwrap();
    assert_eq!(glass.get("origin"), Some("-8 64 104"));
    assert_eq!(glass.get("material"), Some("0"));
    let id: usize = glass.get("model").unwrap()[1..].parse().unwrap();
    let pane = world.brush_models.iter().find(|m| m.id == id).unwrap();
    assert_eq!(
        (pane.mins, pane.maxs),
        (Vec3::new(-0.2, -28., -32.), Vec3::new(0.2, 28., 32.))
    );
    assert_eq!(pane.brushes.len(), 1);
    assert_eq!(pane.surfaces.len(), 2);
    for face in &pane.surfaces {
        let (lo, hi) = face
            .vertices
            .iter()
            .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
                (lo.min(v.uv), hi.max(v.uv))
            });
        assert_eq!((lo, hi), (Vec2::ZERO, Vec2::ONE));
    }
}

/// Glass listed with a size fills its opening with a pane of that size, in its middle.
#[test]
fn glass_takes_the_size_the_file_gives() {
    let extensions = MapExtensions::parse(PANELS, &[&map()]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let panes: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.class() == "func_breakable")
        .collect();
    assert_eq!(panes.len(), 1);
    assert_eq!(panes[0].get("origin"), Some("-8 64 128"));
    let id: usize = panes[0].get("model").unwrap()[1..].parse().unwrap();
    let pane = world.brush_models.iter().find(|m| m.id == id).unwrap();
    assert_eq!(pane.maxs, Vec3::new(0.2, 32., 64.));
}

fn half_to_f32(bits: u16) -> f32 {
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = (bits & 0x3ff) as f32;
    if exponent == 0 {
        mantissa * 5.960_464_5e-8
    } else {
        (1. + mantissa / 1024.) * 2f32.powi(exponent as i32 - 15)
    }
}

/// A ceiling lamp and a wall lamp: their models face into the room, each adds a `light` and a
/// `light_dynamic`, and the room's faces are baked into a page of their own, brighter under the
/// ceiling lamp than in a corner.
#[test]
fn room_fixtures_are_placed_and_light_is_baked() {
    let mut descriptors = PANELS.to_vec();
    descriptors.extend([
        r#"{ "id": "m", "kind": "entity", "classname": "prop_dynamic", "keyvalues": { "model": "models/lamp.mdl", "_lightingheight": "-56", "_lightingspan": "52", "_noselfillum": "1" } }"#,
        r#"{ "id": "lamp", "kind": "fixture", "entities": ["m"], "light": { "color": [255, 255, 255], "brightness": 200, "fifty_percent": 100, "zero_percent": 300, "offset": [0, 0, 6] } }"#,
    ]);
    let map = map().replace(
        r#""max": [-16, 128] }"#,
        r#""max": [-16, 128],
          "ceiling": { "fixtures": [{ "fixture": "lamp" }] },
          "wall_min_y": { "fixtures": [{ "fixture": "lamp", "x": 150, "y": 64 }] } }"#,
    );
    let extensions = MapExtensions::parse(&descriptors, &[&map]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let props: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.class() == "prop_dynamic")
        .collect();
    assert_eq!(props[0].get("origin"), Some("-116 64 256"));
    assert_eq!(props[1].get("origin"), Some("-166 0 64"));
    assert_eq!(props[1].get("angles"), Some("0 90 0"));
    assert_eq!(world.model_ambient.len(), 2);
    for (&id, light) in &world.model_ambient {
        let cube = &light.cube;
        assert!(light.suppress_self_illum);
        let profile = light.profile.unwrap();
        assert_eq!(profile.base, world.entities[id].origin().z - 56.);
        assert_eq!(profile.step, 52. / 11.);
        assert!(profile.levels.contains(&1.));
        assert!(profile.levels.iter().any(|&l| l < 0.99));
        assert_eq!(world.entities[id].class(), "prop_dynamic");
        assert!(cube.iter().all(|c| c.is_finite()));
        assert!(cube.iter().any(|c| c.max_element() > 0.));
        assert!(cube.iter().any(|c| *c != cube[0]));
    }
    let lights = |class: &str| world.entities.iter().filter(|e| e.class() == class).count();
    assert_eq!((lights("light"), lights("light_dynamic")), (2, 2));
    let page = world.lightmaps.len() - 1;
    let lightmap = &world.lightmaps[page];
    let floor = world
        .surfaces
        .iter()
        .find(|s| s.lightmap == Some(page) && s.vertices.iter().all(|v| v.position.z == 0.))
        .unwrap();
    let texel = |uv: Vec2| {
        let (x, y) = (
            (uv.x * lightmap.width as f32) as usize,
            (uv.y * lightmap.height as f32) as usize,
        );
        half_to_f32(lightmap.rgba[(y * lightmap.width as usize + x) * 4])
    };
    let centre = floor.vertices.iter().map(|v| v.light_uv).sum::<Vec2>() / 4.;
    // The corner farthest from the wall lamp.
    let corner = floor
        .vertices
        .iter()
        .max_by(|a, b| (a.position.x + a.position.y).total_cmp(&(b.position.x + b.position.y)))
        .unwrap()
        .light_uv;
    assert!(
        texel(centre) > texel(corner) * 1.5,
        "{} vs {}",
        texel(centre),
        texel(corner)
    );
}

fn overlaps(a: Aabb, b: Aabb) -> bool {
    a.min.cmplt(b.max).all() && b.min.cmplt(a.max).all()
}

/// Two storeys with a flight and a ladder: the slab has the stairwell and hatch cut through it
/// and nowhere else, a standing player clears the slab over every tread, the ladder line and
/// dismounts are where its descriptor puts them, each storey's floor and ceiling take their own
/// panels, and the slab keeps the lower storey's lamp off the upper one.
#[test]
fn storeys_get_slabs_stairs_and_a_ladder_with_their_cutouts() {
    let mut descriptors = PANELS.to_vec();
    descriptors.extend([
        r#"{ "id": "wood", "kind": "panel", "material": "wood/w", "thickness": 0, "repeat": 128 }"#,
        r#"{ "id": "metal", "kind": "panel", "material": "metal/m", "thickness": 0, "repeat": 128 }"#,
        r#"{ "id": "flight", "kind": "stairs", "max_rise": 16, "tread": 16, "width": 48, "treads": "w", "risers": "w", "sides": "w" }"#,
        r#"{ "id": "rungs", "kind": "ladder", "segment": 128, "standoff": 26, "hatch": [52, 52], "bottom_dismounts": [[56, 0, 0]], "top_dismounts": [[26, 50, 0], [76, 0, 0]] }"#,
        r#"{ "id": "lamp", "kind": "fixture", "light": { "color": [255, 255, 255], "brightness": 200, "fifty_percent": 100, "zero_percent": 400 } }"#,
    ]);
    let storeys = r#"[
      { "z": [0, 120], "style": { "ceiling": "wood" },
        "rooms": [{ "room_id": "low", "min": [-216, 0], "max": [-16, 128],
                    "ceiling": { "fixtures": [{ "fixture": "lamp" }] },
                    "links": [
                      { "link": "flight", "x": 176, "y": 104, "yaw": 180 },
                      { "link": "rungs", "x": 0, "y": 30 } ] }] },
      { "z": [128, 256], "style": { "floor": "metal" },
        "rooms": [{ "room_id": "high", "min": [-216, 0], "max": [-16, 128] }] } ]"#;
    let map = map_with("[]", storeys);
    let extensions = MapExtensions::parse(&descriptors, &[&map]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let boxes: Vec<Aabb> = world.brushes.iter().filter_map(Aabb::of_brush).collect();
    let solid_at = |p: Vec3| {
        boxes
            .iter()
            .any(|b| b.min.cmplt(p).all() && p.cmplt(b.max).all())
    };
    assert!(solid_at(Vec3::new(-100., 40., 124.)), "slab");
    assert!(!solid_at(Vec3::new(-100., 104., 124.)), "stairwell");
    assert!(!solid_at(Vec3::new(-190., 30., 124.)), "hatch");
    // Eight 16-unit steps from x -40 toward -x; a player standing on each clears everything.
    for i in 1..=8 {
        let (x, z) = (-40. - (i as f32 - 0.5) * 16., i as f32 * 16.);
        assert!(solid_at(Vec3::new(x, 104., z - 1.)), "step {i}");
        let head = Aabb {
            min: Vec3::new(x - 16., 88., z + 18.),
            max: Vec3::new(x + 16., 120., z + 72.),
        };
        assert!(
            !boxes.iter().any(|b| overlaps(*b, head)),
            "headroom on step {i}"
        );
    }
    let ladder = world
        .entities
        .iter()
        .find(|e| e.class() == "func_useableladder")
        .unwrap();
    assert_eq!(ladder.get("point0"), Some("-190 30 0"));
    assert_eq!(ladder.get("point1"), Some("-190 30 130"));
    let climb = Aabb {
        min: Vec3::new(-206., 14., 0.),
        max: Vec3::new(-174., 46., 130. + 72.),
    };
    assert!(!boxes.iter().any(|b| overlaps(*b, climb)), "ladder column");
    let dismounts: Vec<_> = world
        .entities
        .iter()
        .filter(|e| e.class() == "info_ladder_dismount")
        .filter_map(|e| e.get("origin"))
        .collect();
    assert_eq!(dismounts, ["-160 30 0", "-190 80 128", "-140 30 128"]);
    let face = |material: &str, z: f32| {
        world
            .surfaces
            .iter()
            .any(|s| s.material == material && s.vertices.iter().all(|v| v.position.z == z))
    };
    assert!(
        face("metal/m", 128.) && face("wood/w", 120.),
        "storey panels"
    );
    // The -y walls: lit below the slab by the lamp, dark above it.
    let (below, above) = (
        wall_light(&world, 0., -116., 96.),
        wall_light(&world, 0., -116., 200.),
    );
    assert!(
        below > above * 2. && above < 0.15,
        "{below} below vs {above} above"
    );
}

/// The baked red light at `(x, z)` on the baked wall in the plane `y`.
fn wall_light(world: &World, y: f32, x: f32, z: f32) -> f32 {
    let wall = world
        .surfaces
        .iter()
        .filter(|s| s.lightmap.is_some() && s.vertices.iter().all(|v| v.position.y == y))
        .find(|s| {
            let (lo, hi) = s
                .vertices
                .iter()
                .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
                    let p = Vec2::new(v.position.x, v.position.z);
                    (lo.min(p), hi.max(p))
                });
            (lo.x..=hi.x).contains(&x) && (lo.y..=hi.y).contains(&z)
        })
        .unwrap();
    let key = |v: &&Vertex| v.position.x + v.position.z;
    let lo = wall
        .vertices
        .iter()
        .min_by(|a, b| key(a).total_cmp(&key(b)))
        .unwrap();
    let hi = wall
        .vertices
        .iter()
        .max_by(|a, b| key(a).total_cmp(&key(b)))
        .unwrap();
    let lightmap = &world.lightmaps[wall.lightmap.unwrap()];
    let t = Vec2::new(
        (x - lo.position.x) / (hi.position.x - lo.position.x),
        (z - lo.position.z) / (hi.position.z - lo.position.z),
    );
    let uv = lo.light_uv + (hi.light_uv - lo.light_uv) * t;
    let (u, v) = (
        (uv.x * lightmap.width as f32) as usize,
        (uv.y * lightmap.height as f32) as usize,
    );
    half_to_f32(lightmap.rgba[(v * lightmap.width as usize + u) * 4])
}

/// Two rooms of a storey across an 8-unit wall gap, joined by a door: both walls open over the
/// doorway, a lintel and a threshold stay, the gap gets a sill, and the door leaf stands in the
/// middle of the gap facing the first room. A door between rooms that do not meet is rejected.
#[test]
fn rooms_of_a_storey_are_joined_by_a_door() {
    let mut descriptors = PANELS.to_vec();
    descriptors.extend([
        r#"{ "id": "d", "kind": "opening", "width": 48, "height": 100, "entities": ["e"] }"#,
        r#"{ "id": "e", "kind": "entity", "classname": "prop_door_rotating", "keyvalues": { "model": "models/door.mdl" }, "offset": [2, 50, 0] }"#,
    ]);
    let storeys = r#"[{ "z": [0, 256],
        "rooms": [
          { "room_id": "room", "min": [-216, 0], "max": [-16, 128],
            "wall_min_y": { "openings": [{ "opening": "d", "x": 60, "to": "next" }] } },
          { "room_id": "next", "min": [-216, -100], "max": [-16, -8] } ] }]"#;
    let map = map_with(&format!("[{FACADE}]"), storeys);
    let extensions = MapExtensions::parse(&descriptors, &[&map]).unwrap();
    let mut world = facade_world();
    let original = Aabb {
        min: Vec3::new(-216., -8., 0.),
        max: Vec3::new(-16., 0., 256.),
    };
    world.brushes.push(original.brush(1));
    world
        .brush_side_materials
        .push(vec!["stone/block".into(); 6]);
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    let boxes: Vec<Aabb> = world.brushes.iter().filter_map(Aabb::of_brush).collect();
    let solid_at = |p: Vec3| {
        boxes
            .iter()
            .any(|b| b.min.cmplt(p).all() && p.cmplt(b.max).all())
    };
    assert!(!solid_at(Vec3::new(-100., -4., 50.)), "doorway");
    assert!(solid_at(Vec3::new(-100., -4., 150.)), "lintel");
    assert!(solid_at(Vec3::new(-150., -4., 50.)), "wall beside the door");
    assert!(solid_at(Vec3::new(-100., -4., -4.)), "threshold");
    let sill = world.surfaces.iter().any(|s| {
        s.vertices
            .iter()
            .all(|v| v.position.z == 0. && (-8. ..=0.).contains(&v.position.y))
    });
    assert!(sill, "sill across the gap");
    let door = world
        .entities
        .iter()
        .find(|e| e.class() == "prop_door_rotating")
        .unwrap();
    assert_eq!(door.get("origin"), Some("-122 -4 50"));
    assert_eq!(door.get("angles"), Some("0 270 0"));
    // The brushes name the layout node that made them, measured in the file's numbers: the
    // threshold's middle is 24 from the door's left edge (`x` 60), up from the floor.
    let part = |path: &str| {
        let part = world.provenance.iter().find(|p| p.path == path);
        part.unwrap_or_else(|| panic!("{path} in {:?}", world.provenance))
    };
    let door = part("b/0/room/wall_min_y/openings/0");
    let frame = door.frame.unwrap();
    assert_eq!(frame.local(Vec3::new(-100., -4., 0.)), [84., 0.]);
    let wall = part("b/0/room/wall_min_x").frame.unwrap();
    assert_eq!(wall.local(Vec3::new(-220., 50., 30.)), [50., 30.]);
    let lines = hl2_map_edit::command::info(&world, door.brushes.start, None);
    assert_eq!(lines[1], "  made by b/0/room/wall_min_y/openings/0");
    let apart = map.replace(r#""max": [-16, -8]"#, r#""max": [-16, -40]"#);
    assert!(MapExtensions::parse(&descriptors, &[&apart]).is_err());
}

/// A digest of everything an extension writes into a world, to prove a restructure of the
/// format builds the same thing.
pub(crate) fn digest(world: &World) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    let v3 = |h: &mut DefaultHasher, v: Vec3| v.to_array().map(f32::to_bits).hash(h);
    for b in &world.brushes {
        b.contents.hash(&mut h);
        for p in &b.planes {
            v3(&mut h, p.normal);
            p.distance.to_bits().hash(&mut h);
        }
    }
    world.brush_side_materials.hash(&mut h);
    for s in &world.surfaces {
        s.material.hash(&mut h);
        s.indices.hash(&mut h);
        s.lightmap.hash(&mut h);
        for v in &s.vertices {
            v3(&mut h, v.position);
            v3(&mut h, v.normal);
            v.uv.to_array().map(f32::to_bits).hash(&mut h);
            v.light_uv.to_array().map(f32::to_bits).hash(&mut h);
        }
    }
    for e in &world.entities {
        e.properties.iter().collect::<Vec<_>>().hash(&mut h);
    }
    for l in &world.lightmaps {
        l.rgba.hash(&mut h);
    }
    for o in &world.opened {
        v3(&mut h, o.min);
        v3(&mut h, o.max);
        v3(&mut h, o.anchor);
    }
    h.finish()
}

#[test]
#[ignore = "needs the owned installation"]
fn owned_station_digest() {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    let install = install::discover().unwrap();
    let vfs = Vfs::mount_game(&install, "hl2").unwrap();
    let map = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
    let mut world = Bsp::parse(&map)
        .unwrap()
        .world("d1_trainstation_02")
        .unwrap();
    let extensions = MapExtensions::builtin().unwrap();
    let start = std::time::Instant::now();
    let edits = extensions.extend("hl2", "d1_trainstation_02", &mut world, &crate::NO_MODELS);
    eprintln!("built in {:?}", start.elapsed());
    eprintln!(
        "station digest {:016x}, {edits} edits, {} labelled parts",
        digest(&world),
        world.provenance.len()
    );
}

/// A map wall thinner than the room behind it needs leaves no gap to sink into: the room's own
/// wall stands there, and only there.
#[test]
fn a_room_fills_what_a_thin_map_wall_leaves_open() {
    let extensions = MapExtensions::parse(PANELS, &[&map()]).unwrap();
    let solid = |world: &World, p: Vec3| {
        let at = |b: &modkit_core::Brush| b.planes.iter().all(|q| q.normal.dot(p) < q.distance);
        world.brushes.iter().filter(|b| at(b)).count()
    };
    for (inner, filled) in [(-16., 0), (-4., 1)] {
        let mut world = facade_world();
        let wall = Aabb {
            min: Vec3::new(inner, 0., 0.),
            max: Vec3::new(0., 128., 256.),
        };
        world.brushes[0] = wall.brush(1);
        extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
        let named = |p: &&modkit_core::Provenance| p.path == "b/0/room/wall_max_x";
        assert_eq!(world.provenance.iter().filter(named).count(), filled);
        // Beside the window (y 32..96, z 64..192), in it, and behind the map's wall.
        assert_eq!(solid(&world, Vec3::new(-15., 16., 128.)), 1, "{inner}");
        assert_eq!(solid(&world, Vec3::new(-2., 16., 128.)), 1, "{inner}");
        assert_eq!(solid(&world, Vec3::new(-15., 64., 128.)), 0, "{inner}");
    }
}

/// Hollow indoor stairs have the treads of solid ones with open space below them, seen from
/// every side; a ladder takes no style.
#[test]
fn hollow_stairs_between_storeys_are_slabs_with_space_below() {
    let mut descriptors = PANELS.to_vec();
    descriptors.extend([
        r#"{ "id": "flight", "kind": "stairs", "max_rise": 16, "tread": 16, "width": 48, "treads": "w", "risers": "w", "sides": "w" }"#,
        r#"{ "id": "rungs", "kind": "ladder", "segment": 128, "standoff": 26, "hatch": [52, 52], "bottom_dismounts": [], "top_dismounts": [] }"#,
    ]);
    let map = |link: &str| {
        let storeys = format!(
            r#"[ {{ "z": [0, 120], "rooms": [{{ "room_id": "low", "min": [-216, 0], "max": [-16, 128],
                    "links": [{{ {link}, "x": 176, "y": 64, "yaw": 180 }}] }}] }},
                 {{ "z": [128, 256], "rooms": [{{ "room_id": "high", "min": [-216, 0], "max": [-16, 128] }}] }} ]"#
        );
        map_with("[]", &storeys)
    };
    let hollow = map(r#""link": "flight", "style": "hollow", "thickness": 3"#);
    let extensions = MapExtensions::parse(&descriptors, &[&hollow]).unwrap();
    let mut world = facade_world();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    for i in 1..=8 {
        let (x, top) = (-40. - (i as f32 - 0.5) * 16., i as f32 * 16.);
        let at = Vec3::new(x, 64., top - 1.5);
        let holds = |p: Vec3| {
            let boxes = world.brushes.iter().filter_map(Aabb::of_brush);
            let mut inside = boxes.filter(|b| b.min.cmplt(p).all() && p.cmplt(b.max).all());
            inside.next()
        };
        let slab = holds(at).unwrap_or_else(|| panic!("no step {i}"));
        assert_eq!((slab.min.z, slab.max.z), (top - 3., top), "step {i}");
        if i < 8 {
            assert!(holds(at.with_z(top - 4.)).is_none(), "under step {i}");
        }
        let flat = |z: f32| {
            let within = |v: &modkit_core::Vertex| {
                v.position.z == z && (v.position.x - x).abs() <= 8. && v.position.y >= 40.
            };
            (world.surfaces.iter()).any(|s| s.vertices.iter().all(within))
        };
        assert!(flat(top) && flat(top - 3.), "faces of step {i}");
    }
    for (link, why) in [
        (
            r#""link": "rungs", "style": "hollow""#,
            "a ladder has no style",
        ),
        (r#""link": "flight", "thickness": 0"#, "over 0"),
        (r#""link": "flight", "beam": 2"#, "only hollow stairs"),
        (
            r#""link": "flight", "style": "hollow", "beam": 24"#,
            "under half",
        ),
    ] {
        let error = MapExtensions::parse(&descriptors, &[&map(link)]).err();
        let error = error.expect(link).to_string();
        assert!(error.contains(why), "{error}");
    }
}

/// The planks of hollow stairs stand within their width at the ends with no wall, and the steps
/// give way to them.
#[test]
fn hollow_stairs_have_a_plank_at_each_open_end() {
    let mut descriptors = PANELS.to_vec();
    descriptors.push(r#"{ "id": "flight", "kind": "stairs", "max_rise": 16, "tread": 16, "width": 48, "treads": "w", "risers": "w", "sides": "w" }"#);
    // In the middle of the room, and along its +y wall.
    for (y, steps, planks) in [(64., [42., 86.], 2), (104., [82., 128.], 1)] {
        let storeys = format!(
            r#"[ {{ "z": [0, 120], "rooms": [{{ "room_id": "low", "min": [-216, 0], "max": [-16, 128],
                    "links": [{{ "link": "flight", "x": 176, "y": {y}, "yaw": 180, "style": "hollow", "beam": 2 }}] }}] }},
                 {{ "z": [128, 256], "rooms": [{{ "room_id": "high", "min": [-216, 0], "max": [-16, 128] }}] }} ]"#
        );
        let map = map_with("[]", &storeys);
        let extensions = MapExtensions::parse(&descriptors, &[&map]).unwrap();
        let mut world = facade_world();
        extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
        let boxes = world.brushes.iter().filter_map(Aabb::of_brush);
        let slabs: Vec<_> = boxes
            .filter(|b| (b.max - b.min).z == 2. && (b.max - b.min).x == 16.)
            .collect();
        assert_eq!(slabs.len(), 8);
        assert!(slabs.iter().all(|b| [b.min.y, b.max.y] == steps));
        let slanted = world.brushes.iter().filter(|b| Aabb::of_brush(b).is_none());
        assert_eq!(slanted.count(), planks);
    }
}

/// Every face a building adds has light of its own, the sides of its openings included, and the
/// map's wall keeps the page it has.
#[test]
fn every_added_face_is_lit() {
    let storeys = r#"[{ "z": [0, 250], "rooms": [{ "room_id": "room", "min": [-216, 0], "max": [-16, 128] }] }]"#;
    let map = map_with(&format!("[{FACADE}]"), storeys);
    let mut world = facade_world();
    let (faces, pages) = (world.surfaces.len(), world.lightmaps.len());
    let before: Vec<_> = world.surfaces.iter().map(|s| s.lightmap).collect();
    MapExtensions::parse(PANELS, &[&map]).unwrap().extend(
        "hl2",
        "m",
        &mut world,
        &crate::NO_MODELS,
    );
    let (old, added) = world.surfaces.split_at(faces);
    assert!(old.iter().map(|s| s.lightmap).eq(before));
    assert!(added.len() > 9);
    assert!(added.iter().all(|s| s.lightmap == Some(pages)));
}

/// Reflections in a map file reach the world, zero and positive alike, each counted as an edit.
#[test]
fn reflections_reach_the_world() {
    let map = r#"{ "game": "hl2", "map": "m",
        "reflections": { "stone/floor": 0.0, "metal/panel": 2.5 } }"#;
    let extensions = MapExtensions::parse(PANELS, &[map]).unwrap();
    let mut world = facade_world();
    let edits = extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    assert_eq!(edits, 2);
    assert_eq!(world.reflections.len(), 2);
    assert_eq!(world.reflections["stone/floor"], 0.0);
    assert_eq!(world.reflections["metal/panel"], 2.5);
}

/// A reflection name must be a plain lowercase material name and its value zero or positive.
#[test]
fn malformed_reflections_are_rejected() {
    for bad in [
        r#""reflections": { "stone/floor": -1 }"#,
        r#""reflections": { "Stone/floor": 1 }"#,
        r#""reflections": { " stone/floor": 1 }"#,
        r#""reflections": { "stone/floor ": 1 }"#,
        r#""reflections": { "": 1 }"#,
    ] {
        let map = format!(r#"{{ "game": "hl2", "map": "m", {bad} }}"#);
        assert!(MapExtensions::parse(PANELS, &[&map]).is_err(), "{bad}");
    }
    let mut file = MapExtension::edits_for("hl2", "m");
    file.reflections.insert("stone/floor".into(), f32::INFINITY);
    assert!(file.check_edits().is_err());
}

/// Two files of the same game and map may not both set the same reflection key.
#[test]
fn overlapping_reflections_across_files_are_rejected() {
    let one =
        r#"{ "game": "hl2", "map": "m", "name": "one", "reflections": { "stone/floor": 1 } }"#;
    let two =
        r#"{ "game": "HL2", "map": "M", "name": "two", "reflections": { "stone/floor": 2 } }"#;
    let error = MapExtensions::parse(PANELS, &[one, two]).err().unwrap();
    assert!(error.contains("stone/floor"), "{error}");
    let other =
        r#"{ "game": "hl2", "map": "n", "name": "two", "reflections": { "stone/floor": 2 } }"#;
    assert!(MapExtensions::parse(PANELS, &[one, other]).is_ok());
}
