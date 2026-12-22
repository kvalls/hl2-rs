//! Switches of circuits: the button they get and what it sends, and what a file may not say.

use crate::{DESCRIPTORS, MapExtensions};
use glam::Vec3;
use modkit_core::{Entity, World, world_extension::WorldExtension};
use serde_json::{Value, json};

fn parse(fixtures: &Value) -> Result<MapExtensions, String> {
    MapExtensions::parse(DESCRIPTORS, &[&file(fixtures).to_string()])
}

fn file(fixtures: &Value) -> Value {
    json!({ "game": "hl2", "map": "m",
        "circuits": { "hall": {}, "cellar": { "on": false } },
        "descriptors": [
            { "id": "console", "kind": "prop", "classname": "prop_dynamic", "model": "a.mdl" },
            { "id": "crate", "kind": "prop", "classname": "prop_physics", "model": "a.mdl" },
            { "id": "lamp.switched", "kind": "prop", "classname": "prop_dynamic", "model": "a.mdl",
              "circuit": "hall", "light": { "color": [255, 255, 255], "brightness": 50,
              "fifty_percent": 80, "zero_percent": 200 },
              "switch": { "delay": 2 }, "controls": ["hall"] },
        ],
        "buildings": [{ "building_id": "b", "kit": "room.basic",
            "storeys": [{ "z": [0, 128], "rooms": [{
                "room_id": "a", "min": [0, 0], "max": [256, 256],
                "floor": { "fixtures": fixtures } }] }] }] })
}

fn built(fixtures: &Value) -> World {
    let mut world = World::default();
    let extensions = parse(fixtures).unwrap();
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

fn buttons(world: &World) -> Vec<&Entity> {
    let all = world.entities.iter();
    all.filter(|e| e.class() == "func_button").collect()
}

fn outputs<'a>(button: &'a Entity, name: &str) -> Vec<&'a str> {
    let own = button.properties.iter().filter(|(k, _)| k == name);
    own.map(|(_, v)| v.as_str()).collect()
}

#[test]
fn a_switch_triggers_both_relays_of_each_circuit_and_a_push_button_goes_back() {
    let world = built(&json!([
        { "fixture": "switch.wall", "controls": ["hall", "cellar"], "x": 50, "y": 60 },
        { "fixture": "button.wall", "controls": ["cellar", "hall"], "x": 150, "y": 60 },
    ]));
    let [switch, push] = buttons(&world)[..] else {
        panic!("two buttons");
    };
    assert_eq!(switch.get("targetname"), Some("b_switch.wall_0_button"));
    assert_eq!(
        (switch.get("sounds"), switch.get("wait")),
        (Some("14"), Some("0.5"))
    );
    assert_eq!(switch.get("spawnflags"), Some("1025"));
    let sent = ["hall_on", "hall_off", "cellar_on", "cellar_off"];
    let sent = sent.map(|relay| format!("{relay},Trigger,,0,-1"));
    // `~` is in no circuit's name, so no circuit cancels what waits for another.
    let cancel = |circuit: &str| format!("{circuit}~back_*,CancelPending,,0,-1");
    let all = [
        &[cancel("hall")],
        &sent[..2],
        &[cancel("cellar")],
        &sent[2..],
    ];
    assert_eq!(outputs(switch, "OnPressed"), all.concat());
    assert!(crate::circuits::check_name("hall~back").is_err());
    assert!(outputs(switch, "OnOut").is_empty());
    let [hall_on, hall_off, cellar_on, _] = &sent;
    let back = |circuit: &str| format!("{circuit}~back_b_button.wall_1_button,Trigger,,0,-1");
    let pressed = [
        [cancel("cellar"), cellar_on.clone(), back("cellar")],
        [cancel("hall"), hall_off.clone(), back("hall")],
    ];
    assert_eq!(outputs(push, "OnPressed"), pressed.concat());
    assert_eq!(push.get("wait"), Some("0.5"));
    let name = Some("hall~back_b_button.wall_1_button");
    let mut all = world.entities.iter();
    let back = all.find(|e| e.get("targetname") == name).unwrap();
    assert_eq!(outputs(back, "OnTrigger"), [hall_on.replace(",0,", ",20,")]);
    assert!(switch.properties.iter().all(|(k, _)| !k.starts_with('_')));
    // The box is a unit around the plate, which lies on the floor here, and nothing draws it.
    let id: usize = switch.get("model").unwrap()[1..].parse().unwrap();
    let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
    assert!(model.surfaces.is_empty() && model.brushes.len() == 1);
    let origin = switch.origin();
    let (min, max) = (model.mins + origin, model.maxs + origin);
    let near = |a: Vec3, b: [f32; 3]| (a - Vec3::from(b)).length() < 1e-3;
    assert!(near(min, [47.3, 56.4, -1.]), "{min}");
    assert!(near(max, [52.7, 63.6, 1.75]), "{max}");
}

#[test]
fn any_fixture_with_a_switch_is_one_and_its_place_changes_the_settings() {
    let world = built(&json!([
        { "fixture": "console", "controls": ["hall"], "switch": true },
        { "fixture": "lamp.switched", "switch": { "sound": false, "locked": true } },
        { "fixture": "switch.wall", "switch": false },
        { "fixture": "lamp.switched", "switch": false },
    ]));
    let [console, lamp] = buttons(&world)[..] else {
        panic!("two buttons");
    };
    assert_eq!(console.get("targetname"), Some("b_console_0_button"));
    assert_eq!(
        (lamp.get("wait"), lamp.get("sounds")),
        (Some("2"), Some("0"))
    );
    assert_eq!(lamp.get("spawnflags"), Some("3073"));
}

/// The button of a building that is put elsewhere and turned goes with it, and is no wider than
/// the turned boxes and models.
#[test]
fn a_button_turns_with_its_building() {
    let mut file = file(&json!([
        { "fixture": "switch.wall", "controls": ["hall"], "x": 50, "y": 60 },
        { "fixture": "console", "controls": ["hall"], "switch": true, "x": 50, "y": 60 },
    ]));
    file["buildings"][0]["pose"] = json!([1000, 0, 45]);
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&file.to_string()]).unwrap();
    let piece = modkit_core::ConvexPiece {
        vertices: vec![Vec3::new(-50., -10., 0.), Vec3::new(50., 10., 40.)],
        indices: Vec::new(),
    };
    let models = std::collections::BTreeMap::from([("a.mdl".to_owned(), vec![piece])]);
    let mut world = World::default();
    extensions.dark().extend("hl2", "m", &mut world, &models);
    let turn = glam::Quat::from_rotation_z(45_f32.to_radians());
    let at = Vec3::X * 1000. + turn * Vec3::new(50., 60., 0.);
    for (button, half) in buttons(&world).into_iter().zip([2.7, 11.]) {
        let id: usize = button.get("model").unwrap()[1..].parse().unwrap();
        let model = world.brush_models.iter().find(|m| m.id == id).unwrap();
        let inside = |p: Vec3| {
            let p = at + turn * p - button.origin();
            let planes = &model.brushes[0].planes;
            planes
                .iter()
                .all(|plane| plane.normal.dot(p) < plane.distance)
        };
        // Its thin side: along x for the plate, along y for the prop.
        let thin = if half < 5. { Vec3::X } else { Vec3::Y };
        assert!(inside(thin * (half - 0.1)), "{half}");
        assert!(!inside(thin * (half + 0.1)), "{half}");
        assert_eq!(model.brushes.len(), 1);
    }
}

#[test]
fn a_switch_whose_model_has_no_shape_is_reported() {
    let extensions =
        parse(&json!([{ "fixture": "console", "controls": ["hall"], "switch": true }]));
    let mut world = World::default();
    let bakes = crate::bake::Cache::default();
    let applied =
        extensions
            .unwrap()
            .current()
            .apply(("hl2", "m"), &mut world, (&bakes, &crate::NO_MODELS));
    assert_eq!(
        applied.problems,
        ["switch b_console_0_button has no shape to press"]
    );
}

#[test]
fn a_switch_that_cannot_be_is_refused_where_it_stands() {
    for (fixture, reason) in [
        (json!({ "fixture": "switch.wall" }), "needs \"controls\""),
        (
            json!({ "fixture": "switch.wall", "controls": ["hal"] }),
            "controls: unknown circuit hal",
        ),
        (
            json!({ "fixture": "switch.wall", "controls": ["hall", "hall"] }),
            "hall is there twice",
        ),
        (
            json!({ "fixture": "console", "controls": ["hall"] }),
            "fixture console is no switch",
        ),
        (
            json!({ "fixture": "crate", "controls": ["hall"], "switch": true }),
            "fixture crate is a loose prop",
        ),
        (
            json!({ "fixture": "lamp.switched", "health": 5 }),
            "a lamp that breaks is no switch",
        ),
        (
            json!({ "fixture": "switch.wall", "controls": ["hall"], "switch": { "delay": 0 } }),
            "delay 0 is not above 0",
        ),
        (
            json!({ "fixture": "switch.wall", "controls": ["hall"], "switch": { "volume": 1 } }),
            "unknown field `volume`",
        ),
        (
            json!({ "fixture": "switch.wall", "controls": ["hall"], "switch": { "sound": "x" } }),
            "sound \"x\" is no number",
        ),
    ] {
        let said = parse(&json!([fixture])).err().expect(reason);
        assert!(said.contains(reason), "{said}");
    }
}
