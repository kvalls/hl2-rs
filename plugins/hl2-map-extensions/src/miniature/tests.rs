use super::*;
use crate::{MapExtensions, NO_MODELS};
use modkit_core::BackgroundCamera;
use modkit_core::world_extension::WorldExtension;

const ORIGIN: Vec3 = Vec3::new(1000., 0., 0.);

fn face(corners: [Vec3; 4], background: bool) -> Surface {
    let vertex = |position: Vec3| Vertex {
        position,
        uv: position.truncate(),
        color: [255; 4],
        light_uv: position.truncate(),
        skin: None,
        normal: Vec3::Z,
    };
    Surface {
        background,
        material: "a/ground".into(),
        vertices: corners.map(vertex).to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        lightmap: Some(0),
        flex_source: None,
    }
}

/// A map brush and face, and a skybox a sixteenth of the size with its ground.
fn world() -> World {
    let mut world = World {
        background_camera: Some(BackgroundCamera {
            origin: ORIGIN,
            scale: 16.,
        }),
        ..World::default()
    };
    let ground = |min: Vec3, max: Vec3| {
        let corners = [
            Vec3::new(min.x, min.y, max.z),
            Vec3::new(max.x, min.y, max.z),
            Vec3::new(max.x, max.y, max.z),
            Vec3::new(min.x, max.y, max.z),
        ];
        (Aabb { min, max }, corners)
    };
    let sizes = [
        (Vec3::new(0., 0., -16.), Vec3::new(512., 512., 0.), false),
        (
            Vec3::new(900., -100., -4.),
            Vec3::new(1100., 100., 0.),
            true,
        ),
    ];
    for (min, max, background) in sizes {
        let (brush, corners) = ground(min, max);
        world.brushes.push(brush.brush(1));
        world.brush_side_materials.push(vec!["a/ground".into(); 6]);
        world.surfaces.push(face(corners, background));
    }
    world
}

fn file(rest: &str) -> String {
    format!(r#"{{ "game": "hl2", "map": "m", {rest} }}"#)
}

fn extended(rest: &str, mut world: World) -> (World, Vec<String>) {
    let extensions = MapExtensions::parse(&[], &[&file(rest)]).unwrap().dark();
    extensions.extend("hl2", "m", &mut world, &NO_MODELS);
    let report = extensions.take_report();
    (world, report)
}

fn untouched(world: &World) {
    let before = self::world();
    for i in 0..2 {
        assert!(same_brush(&world.brushes[i], &before.brushes[i]), "{i}");
        assert!(same_face(&world.surfaces[i], &before.surfaces[i]), "{i}");
    }
}

const TOWER: &str = r#""brushes": [{ "in": "sky", "op": "add", "min": [0, 0, 0],
    "max": [160, 160, 320], "material": "a/tower" }]"#;

#[test]
fn a_point_of_the_map_is_where_the_sky_camera_shows_it() {
    let camera = Miniature::of(&world()).unwrap();
    let p = Vec3::new(160., -32., 320.);
    assert_eq!(camera.placed(p), Vec3::new(1010., -2., 20.));
    assert_eq!(camera.seen(camera.placed(p)), p);
}

#[test]
fn a_brush_of_the_sky_is_small_background_and_leaves_the_rest_alone() {
    let (world, report) = extended(TOWER, self::world());
    assert!(report.iter().all(|l| !l.contains("edit 1")), "{report:?}");
    untouched(&world);
    let tower = brush::bounds(&world, 2).expect("added");
    assert_eq!(tower.min, ORIGIN);
    assert_eq!(tower.max, Vec3::new(1010., 10., 20.));
    let added = &world.surfaces[2..];
    assert!(!added.is_empty() && added.iter().all(|s| s.background));
    assert!(world.opened.iter().all(|r| r.min.x >= 900.));
}

#[test]
fn a_brush_of_the_sky_is_named_as_it_is_seen_and_can_go() {
    let edit = r#""brushes": [{ "in": "sky", "op": "remove",
        "brush": [[-1600, -1600, -64], [1600, 1600, 0]] }]"#;
    let (world, report) = extended(edit, self::world());
    assert!(report.iter().all(|l| !l.contains("edit 1")), "{report:?}");
    assert!(!same_brush(&world.brushes[1], &self::world().brushes[1]));
    assert!(same_brush(&world.brushes[0], &self::world().brushes[0]));
    assert!(world.surfaces[1].indices.is_empty(), "its ground goes");
}

#[test]
fn a_model_of_the_sky_only_stands_there() {
    let models = r#""models": [
        { "model": "models/a.mdl", "origin": [160, 0, 0], "scale": 2, "in": "sky" },
        { "model": "models/a.mdl", "origin": [8, 8, 0] }]"#;
    let (world, _) = extended(models, self::world());
    let [near, far] = &world.entities[..] else {
        panic!("{:?}", world.entities);
    };
    assert_eq!((near.get("solid"), near.origin().x), (Some("6"), 8.));
    assert_eq!(far.get("solid"), Some("0"));
    assert_eq!(far.get("modelscale"), Some("0.125"));
    assert_eq!(far.origin(), Vec3::new(1010., 0., 0.));
    assert_eq!(world.background_entities, [1]);
}

#[test]
fn a_map_without_a_skybox_refuses_what_is_for_one() {
    let mut plain = self::world();
    plain.background_camera = None;
    let count = plain.brushes.len();
    let (world, report) = extended(TOWER, plain);
    assert_eq!(world.brushes.len(), count);
    assert!(report.iter().any(|l| l.contains(NO_SKY)), "{report:?}");
}

#[test]
fn a_building_of_the_sky_has_no_doors_that_move() {
    let descriptors = [
        r#"{ "id": "w", "kind": "panel", "material": "a/wall", "thickness": 8, "repeat": 128 }"#,
        r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "w" }"#,
        r#"{ "id": "g", "kind": "glass", "classname": "func_breakable", "material": "a/pane", "thickness": 0.4 }"#,
    ];
    let building = r#""buildings": [{ "building_id": "b", "kit": "r", "in": "sky", "facades": [
        { "facade_id": "f", "corner": [0, 0, 0], "facing": 0, "width": 128, "height": 256,
          "openings": [{ "opening": "g", "x": 32, "y": 64, "width": 64, "height": 128, "to": "room" }] }],
        "storeys": [{ "z": [0, 256], "rooms": [{ "room_id": "room", "min": [-216, 0], "max": [-16, 128] }] }] }]"#;
    let extensions = MapExtensions::parse(&descriptors, &[&file(building)]);
    let extensions = extensions.unwrap().dark();
    let mut world = self::world();
    extensions.extend("hl2", "m", &mut world, &NO_MODELS);
    untouched(&world);
    assert!(world.brush_models.is_empty() && world.entities.is_empty());
    let added = &world.surfaces[2..];
    assert!(added.iter().all(|s| s.background));
    let pane = added.iter().find(|s| s.material == "a/pane").expect("pane");
    let far = |v: &Vertex| (v.position - ORIGIN).length() < 30.;
    assert!(pane.vertices.iter().all(far));
}

#[test]
fn the_space_of_an_edit_is_kept_in_its_line() {
    let line = r#"{"in":"sky","op":"remove","brush":[[0.0,0.0,0.0],[1.0,1.0,1.0]]}"#;
    let brushes: crate::placing::Brushes = serde_json::from_str(&format!("[{line}]")).unwrap();
    assert!(brushes.is_empty() && brushes.sky.len() == 1);
    assert_eq!(brushes.lines().unwrap(), [line]);
    let wrong = line.replace("sky", "up");
    assert!(serde_json::from_str::<crate::placing::Brushes>(&format!("[{wrong}]")).is_err());
}
