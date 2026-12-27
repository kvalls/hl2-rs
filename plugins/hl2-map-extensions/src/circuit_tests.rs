//! Lamps in circuits: their parts, the relays that switch them, and what a file may not say.

use crate::circuits::{self, FIRST_STYLE, States};
use crate::{DESCRIPTORS, MapExtensions};
use modkit_core::{Entity, World, world_extension::WorldExtension};
use serde_json::{Value, json};

/// A room with these lamps on its ceiling and these circuits.
fn file(fixtures: Value, circuits: Value) -> Value {
    json!({ "game": "hl2", "map": "m", "circuits": circuits, "buildings": [{
        "building_id": "b", "kit": "room.basic",
        "storeys": [{ "z": [0, 128], "rooms": [{
            "room_id": "a", "min": [0, 0], "max": [256, 256],
            "floor": { "fixtures": [{ "fixture": "table.plain" }] },
            "ceiling": { "fixtures": fixtures } }] }] }] })
}

fn parse(files: &[Value]) -> Result<MapExtensions, String> {
    let texts: Vec<String> = files.iter().map(Value::to_string).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    MapExtensions::parse(DESCRIPTORS, &texts)
}

fn built(files: &[Value]) -> World {
    let mut world = World::default();
    let extensions = parse(files).unwrap();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

fn named<'a>(world: &'a World, name: &str) -> &'a Entity {
    let mut all = world.entities.iter();
    let own = all.find(|e| e.get("targetname") == Some(name));
    own.unwrap_or_else(|| panic!("no {name}"))
}

fn outputs(relay: &Entity) -> Vec<&str> {
    let own = relay.properties.iter().filter(|(k, _)| k == "OnTrigger");
    own.map(|(_, v)| v.as_str()).collect()
}

const LAMP: &str = "b_lamp.ceiling.dome_0";
/// The same in the circuit "hall".
const SWITCHED: &str = "hall.b_lamp.ceiling.dome_0";

#[test]
fn a_circuit_switches_every_part_of_its_lamps() {
    let lamps = json!([{ "fixture": "lamp.ceiling.dome", "circuit": "hall" }]);
    for on in [true, false] {
        let world = built(&[file(lamps.clone(), json!({ "hall": { "on": on } }))]);
        let part = |name: &str| named(&world, &format!("{SWITCHED}{name}"));
        let starts = |shown: bool| Some(if shown { "0" } else { "1" });
        assert_eq!(part("_light").get("style"), Some("64"));
        assert_eq!(part("_light").get("spawnflags"), starts(on));
        // Baked models have its light in their cubes; the `light_dynamic` is for the others.
        assert_eq!(part("_dynamic").get("_baked"), Some("1"));
        assert_eq!(part("_lit").get("StartDisabled"), starts(on));
        assert_eq!(part("_unlit").get("StartDisabled"), starts(!on));
        let model = part("_unlit").get("model").unwrap();
        assert!(model.ends_with("light_domelight02_off.mdl"), "{model}");
        assert_eq!(part("_lit").origin(), part("_unlit").origin());
        assert_eq!(named(&world, "hall_on").get("StartDisabled"), starts(!on));
        assert_eq!(named(&world, "hall_off").get("StartDisabled"), starts(on));
        let expected = |part: &str, input: &str| format!("{SWITCHED}{part},{input},,0,-1");
        assert_eq!(
            outputs(named(&world, "hall_off")),
            [
                expected("_lit", "TurnOff"),
                expected("_unlit", "TurnOn"),
                expected("_light", "TurnOff"),
                expected("_dynamic", "TurnOff"),
                "hall_off,Disable,,0,-1".to_owned(),
                "hall_on,Enable,,0,-1".to_owned(),
            ]
        );
        assert_eq!(outputs(named(&world, "hall_on")).len(), 6);
    }
}

#[test]
fn with_its_circuit_off_a_room_is_lit_as_one_without_the_lamp() {
    let plain = json!({ "fixture": "lamp.wall.cage", "x": 40, "y": 40 });
    let lamp = json!({ "fixture": "lamp.ceiling.dome", "circuit": "hall" });
    let dark = built(&[file(json!([plain]), json!({}))]);
    let world = built(&[file(json!([plain, lamp]), json!({ "hall": {} }))]);
    assert!(dark.lightmap_styles.is_empty() && !world.lightmap_styles.is_empty());
    assert_eq!(dark.lightmaps.len(), world.lightmaps.len());
    for (a, b) in dark.lightmaps.iter().zip(&world.lightmaps) {
        assert!(a.rgba == b.rgba && a.bump == b.bump);
    }
    let table = |world: &World| {
        let mut props = world.entities.iter();
        let id = props.position(|e| e.get("targetname").is_some_and(|n| n.contains("table")));
        world.model_ambient[&id.unwrap()].clone()
    };
    assert_eq!(table(&dark).cube, table(&world).cube);
    // The switched lamp's light on a prop is a layer of its own, in the circuit's style.
    let layers = table(&world).styles;
    assert_eq!(layers.iter().map(|l| l.0).collect::<Vec<_>>(), [64]);
    assert!(circuits::status(&dark).is_none());
    let status = circuits::status(&world).unwrap();
    assert!(
        status.contains("1 light layers of lamps and doors on "),
        "{status}"
    );
}

/// The keys of a lamp are its descriptor's unless the placed one has its own, and a lamp in no
/// circuit is what it always was.
#[test]
fn a_lamp_without_a_circuit_has_its_plain_parts() {
    let off = json!({ "fixture": "lamp.ceiling.dome", "off": "models/other.mdl" });
    let world = built(&[file(json!([off]), json!({ "hall": {} }))]);
    let model = named(&world, LAMP).get("model").unwrap();
    assert!(model.ends_with("light_domelight02_on.mdl"));
    assert_eq!(
        named(&world, &format!("{LAMP}_dynamic")).get("_baked"),
        Some("1")
    );
    assert!(world.lightmap_styles.is_empty());
    let mut own = off.clone();
    own["circuit"] = "hall".into();
    let world = built(&[file(json!([own]), json!({ "hall": {} }))]);
    let unlit = named(&world, &format!("{SWITCHED}_unlit"));
    assert_eq!(unlit.get("model"), Some("models/other.mdl"));
    // Without an unlit model it keeps the one it has.
    let floor = json!([{ "fixture": "lamp.floor", "circuit": "hall" }]);
    let world = built(&[file(floor, json!({ "hall": {} }))]);
    assert_eq!(outputs(named(&world, "hall_on")).len(), 4);
    assert!(
        named(&world, "b_lamp.floor_0")
            .get("StartDisabled")
            .is_none()
    );
}

#[test]
fn each_circuit_of_a_map_has_its_own_style() {
    let lamp = |circuit: &str| json!([{ "fixture": "lamp.ceiling.dome", "circuit": circuit }]);
    let one = file(lamp("b"), json!({ "a": {}, "b": {} }));
    let mut two = file(lamp("c"), json!({ "c": {} }));
    two["name"] = "more".into();
    two["buildings"][0]["building_id"] = "far".into();
    two["buildings"][0]["storeys"][0]["rooms"][0]["min"] = json!([1000, 0]);
    two["buildings"][0]["storeys"][0]["rooms"][0]["max"] = json!([1256, 256]);
    let world = built(&[one, two]);
    let styles = world.entities.iter().filter_map(circuits::style);
    assert_eq!(
        styles.collect::<Vec<_>>(),
        [FIRST_STYLE + 1, FIRST_STYLE + 2]
    );
}

#[test]
fn a_circuit_that_cannot_be_is_refused_where_it_stands() {
    let refused = |files: &[Value]| parse(files).expect_err("an error");
    let at = "b/0/a/ceiling/fixtures/0: ";
    let hall = || json!({ "hall": { "on": true } });
    for (fixture, error) in [
        (
            json!({ "fixture": "lamp.ceiling.dome", "circuit": "hal" }),
            "unknown circuit hal",
        ),
        (
            json!({ "fixture": "table.plain", "circuit": "hall" }),
            "has no light",
        ),
        (
            json!({ "fixture": "thermometer", "off": "a.mdl" }),
            "no prop_dynamic",
        ),
        (
            json!({ "fixture": "table.plain", "health": 5 }),
            "health 5: fixture table.plain has no light",
        ),
        (
            json!({ "fixture": "tv.plasma", "health": 5 }),
            "no prop_dynamic",
        ),
    ] {
        let said = refused(&[file(json!([fixture]), hall())]);
        assert!(said.contains(at) && said.contains(error), "{said}");
    }
    let said = refused(&[file(json!([]), json!({ "Hall 1": {} }))]);
    assert!(said.contains("circuit \"Hall 1\""), "{said}");
    let said = refused(&[file(json!([]), json!({ "hall": { "of": true } }))]);
    assert!(said.contains("unknown field `of`"), "{said}");
    let mut other = file(json!([]), hall());
    other["name"] = "more".into();
    let said = refused(&[file(json!([]), hall()), other]);
    assert!(
        said.contains("circuit hall is in both m_ext and m_more"),
        "{said}"
    );
}

#[test]
fn a_change_of_the_map_leaves_a_circuit_as_it_was_switched() {
    let lamps = json!([{ "fixture": "lamp.ceiling.dome", "circuit": "hall" }]);
    let circuits = json!({ "hall": {}, "stairs": { "on": false } });
    let world = built(&[file(lamps, circuits)]);
    let at = |name: &str| {
        let mut all = world.entities.iter();
        all.position(|e| e.get("targetname") == Some(name)).unwrap()
    };
    let starts = |id: usize| Some(world.entities[id].get("StartDisabled") != Some("1"));
    let states = circuits::states(&world, starts);
    let known = |on: [bool; 2]| States::from([("hall".into(), on[0]), ("stairs".into(), on[1])]);
    assert_eq!(states, known([true, false]));
    let settle = |before: &States, left: &dyn Fn(usize) -> Option<bool>| {
        let inputs = circuits::settle(&world, before, left).into_iter();
        let name = |id: usize| world.entities[id].get("targetname").unwrap();
        let inputs = inputs.map(|(id, input, _)| format!("{} {input}", name(id)));
        inputs.collect::<std::collections::BTreeSet<_>>()
    };
    let expected = |lit: bool| {
        let turn = |on: bool| if on { "TurnOn" } else { "TurnOff" };
        let able = |on: bool| if on { "Enable" } else { "Disable" };
        std::collections::BTreeSet::from([
            format!("{SWITCHED}_light {}", turn(lit)),
            format!("{SWITCHED}_dynamic {}", turn(lit)),
            format!("{SWITCHED}_lit {}", turn(lit)),
            format!("{SWITCHED}_unlit {}", turn(!lit)),
            format!("hall_on {}", able(!lit)),
            format!("hall_off {}", able(lit)),
            format!("stairs_on {}", able(lit)),
            format!("stairs_off {}", able(!lit)),
        ])
    };
    assert_eq!(settle(&States::new(), &starts), expected(true));
    assert_eq!(settle(&known([false, true]), &starts), expected(false));
    // A circuit that a change took out says nothing.
    let gone = at("hall_on");
    let left = |id: usize| starts(id).filter(|_| id != gone);
    assert_eq!(circuits::states(&world, left).len(), 1);
    assert_eq!(settle(&States::new(), &left).len(), 2);
}

/// Two files may name a building alike; a circuit then switches its own lamps alone.
#[test]
fn a_circuit_switches_no_lamp_of_another_file() {
    let lamp = |circuit: &str| json!([{ "fixture": "lamp.ceiling.dome", "circuit": circuit }]);
    let mut other = file(lamp("stairs"), json!({ "stairs": {} }));
    other["name"] = "more".into();
    let world = built(&[file(lamp("hall"), json!({ "hall": {} })), other]);
    let all = world
        .entities
        .iter()
        .filter(|e| e.get(circuits::KEY).is_some());
    let names: Vec<_> = all.filter_map(|e| e.get("targetname")).collect();
    let single: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!((names.len(), single.len()), (12, 12), "{names:?}");
}

/// The damage of a lamp's glass turns off and removes what is lit, whatever its circuit, and
/// leaves the broken look alone, which no relay switches.
#[test]
fn a_lamp_that_breaks_goes_dark_for_good() {
    let lamp = |circuit: bool, off: bool| {
        let mut lamp =
            json!({ "fixture": if off { "lamp.ceiling.dome" } else { "lamp.floor" }, "health": 5 });
        if circuit {
            lamp["circuit"] = "hall".into();
        }
        let world = built(&[file(json!([lamp]), json!({ "hall": {} }))]);
        let glass = world
            .entities
            .iter()
            .find(|e| e.class() == "func_breakable");
        let glass = glass.expect("the glass").clone();
        (world, glass)
    };
    let broken = |glass: &Entity| -> Vec<String> {
        let own = glass.properties.iter().filter(|(k, _)| k == "OnBreak");
        own.map(|(_, v)| v.trim_end_matches(",,0,-1").to_owned())
            .collect()
    };
    let (world, glass) = lamp(true, true);
    assert_eq!(
        glass.get("targetname"),
        Some("hall.b_lamp.ceiling.dome_0_glass")
    );
    assert_eq!(
        (glass.get("health"), glass.get("material")),
        (Some("5"), Some("0"))
    );
    assert_eq!(
        broken(&glass),
        [
            "_lit,TurnOff",
            "_lit,Kill",
            "_unlit,Kill",
            "_broken,TurnOn",
            "_light,TurnOff",
            "_light,Kill",
            "_dynamic,TurnOff",
            "_dynamic,Kill",
        ]
        .map(|output| format!("{SWITCHED}{output}"))
    );
    let look = named(&world, &format!("{SWITCHED}_broken"));
    assert_eq!(look.get("StartDisabled"), Some("1"));
    assert!(look.get("model").unwrap().ends_with("_off.mdl"));
    assert_eq!(outputs(named(&world, "hall_off")).len(), 6);
    let model = glass.get("model").unwrap()[1..].parse::<usize>().unwrap();
    let model = world.brush_models.iter().find(|m| m.id == model).unwrap();
    assert!(model.surfaces.is_empty() && model.brushes.len() == 1);
    // One that is in no circuit, and one without an unlit model.
    let (_, glass) = lamp(false, true);
    assert_eq!(
        broken(&glass)[..3],
        ["_lit,TurnOff", "_lit,Kill", "_broken,TurnOn"].map(|o| format!("{LAMP}{o}"))
    );
    let (world, glass) = lamp(false, false);
    assert_eq!(broken(&glass)[0], "b_lamp.floor_0_model,Kill");
    assert_eq!(broken(&glass).len(), 5);
    let light = named(&world, "b_lamp.floor_0_light");
    assert_eq!(
        (light.get("style"), light.get("spawnflags")),
        (Some("65"), Some("0"))
    );
}

#[test]
fn a_lamp_that_breaks_has_a_layer_of_its_own() {
    let lamp = |x: f32, health: u32| json!({ "fixture": "lamp.ceiling.dome", "circuit": "hall", "x": x, "y": 40, "health": health });
    let lamps = json!([lamp(40., 5), lamp(80., 5), lamp(120., 0), lamp(160., 0)]);
    let world = built(&[file(lamps, json!({ "hall": {}, "stairs": {} }))]);
    let styles: Vec<u16> = world.entities.iter().filter_map(circuits::style).collect();
    assert_eq!(styles, [66, 67, 64, 64], "after both circuits");
    let glass = world
        .entities
        .iter()
        .filter(|e| e.class() == "func_breakable");
    assert_eq!(glass.count(), 2, "none with a health of 0");
}

/// All of a lamp is new when any of it is, so that it does not come back in part.
#[test]
fn a_lamp_that_breaks_changes_as_a_whole() {
    let whole = |health: u32| -> std::collections::BTreeSet<String> {
        let lamp = json!([{ "fixture": "lamp.ceiling.dome", "health": health }]);
        let world = built(&[file(lamp, json!({}))]);
        let own = world.entities.iter().filter_map(|e| e.get("_whole"));
        let own: Vec<_> = own.map(str::to_owned).collect();
        assert_eq!(own.len(), 5);
        own.into_iter().collect()
    };
    let (a, b) = (whole(5), whole(6));
    assert!(a.len() == 1 && b.len() == 1 && a != b && a == whole(5));
}

#[test]
fn a_change_of_the_map_leaves_a_broken_lamp_broken_and_makes_a_new_one_whole() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome", "circuit": "hall", "health": 5 }]);
    let mut world = built(&[file(lamp, json!({ "hall": {} }))]);
    // A live map keeps the place of what is gone: here the glass of the lamp before.
    let mut glass = world.entities.iter();
    let glass = glass
        .find(|e| e.class() == "func_breakable")
        .unwrap()
        .clone();
    let old = world.entities.len();
    world.entities.push(glass);
    let settle = |glass: bool, on: bool| {
        let left = |id: usize| {
            let own = world.entities[id].class() == "func_breakable";
            let gone = id == old || !glass && own;
            (!gone).then_some(true)
        };
        let before = States::from([("hall".into(), on)]);
        let inputs = circuits::settle(&world, &before, left).into_iter();
        let name = |id: usize| world.entities[id].get("targetname").unwrap();
        let inputs = inputs.map(|(id, input, _)| format!("{} {input}", name(id)));
        inputs
            .filter_map(|i| i.strip_prefix(SWITCHED).map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        settle(true, false),
        [
            "_lit TurnOff",
            "_unlit TurnOn",
            "_broken TurnOff",
            "_light TurnOff",
            "_dynamic TurnOff"
        ]
    );
    assert_eq!(
        settle(false, true),
        [
            "_lit TurnOff",
            "_lit Kill",
            "_unlit Kill",
            "_broken TurnOn",
            "_light TurnOff",
            "_light Kill",
            "_dynamic TurnOff",
            "_dynamic Kill",
        ]
    );
}

#[test]
fn lamps_that_would_break_together_are_reported() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome", "health": 5 }]);
    let mut other = file(lamp.clone(), json!({}));
    other["name"] = "more".into();
    let world = built(&[file(lamp, json!({})), other]);
    let glass = world
        .entities
        .iter()
        .filter(|e| e.class() == "func_breakable");
    assert_eq!(glass.count(), 1);
}

#[test]
fn a_circuit_named_as_a_relay_of_the_map_is_reported() {
    let mut world = World::default();
    world.entities.push(Entity {
        properties: vec![("targetname".into(), "Hall_On".into())],
    });
    let text = file(json!([]), json!({ "hall": {} }));
    let text: crate::MapExtension = serde_json::from_value(text).unwrap();
    let said = circuits::wire(&text.circuits, &mut world, 1);
    assert_eq!(said, ["circuit hall: the map has a hall_on already"]);
}

#[test]
fn a_lamp_that_only_has_the_name_of_one_that_breaks_is_reported_in_either_order() {
    let breaks = file(
        json!([{ "fixture": "lamp.ceiling.dome", "health": 5 }]),
        json!({}),
    );
    let mut plain = file(json!([{ "fixture": "lamp.ceiling.dome" }]), json!({}));
    plain["name"] = "more".into();
    for files in [[&breaks, &plain], [&plain, &breaks]] {
        let set = parse(&files.map(Clone::clone)).unwrap();
        set.extend("hl2", "m", &mut World::default(), &crate::NO_MODELS);
        let said = set.take_report().join("\n");
        assert_eq!(said.matches("darkens another").count(), 1, "{said}");
    }
}

/// A light's style is a running number: another lamp or circuit must not mend a broken one.
#[test]
fn the_number_of_its_layer_does_not_make_a_lamp_another() {
    let whole = |circuits: Value| {
        let lamp = json!([{ "fixture": "lamp.ceiling.dome", "health": 5 }]);
        let world = built(&[file(lamp, circuits)]);
        let glass = world.entities.iter().find(|e| e.get("_whole").is_some());
        let style = world.entities.iter().find_map(circuits::style);
        (glass.unwrap().get("_whole").unwrap().to_owned(), style)
    };
    let (one, two) = (whole(json!({})), whole(json!({ "hall": {} })));
    assert_eq!(one.0, two.0);
    assert_ne!(one.1, two.1);
}

#[test]
fn a_lamp_with_no_health_needs_no_model() {
    let catalog = crate::Catalog::parse(crate::DESCRIPTORS).unwrap();
    let tv = catalog.fixture("tv.plasma").unwrap();
    assert!(
        tv.check_lamp((Some(&"1".to_owned()), None, Some(0)), false, &catalog)
            .is_ok()
    );
    assert!(
        tv.check_lamp((None, None, Some(5)), false, &catalog)
            .is_err()
    );
}

#[test]
fn the_glass_of_a_scaled_lamp_has_its_size() {
    let piece = modkit_core::ConvexPiece {
        vertices: vec![glam::Vec3::splat(-8.), glam::Vec3::splat(8.)],
        indices: Vec::new(),
    };
    let cube = std::collections::BTreeMap::from([("a.mdl".to_owned(), vec![piece])]);
    let size = |scale: Option<&str>| {
        let keys = [
            ("classname", "prop_dynamic"),
            ("model", "a.mdl"),
            ("targetname", "a_lit"),
        ];
        let keys = keys.into_iter().chain(scale.map(|s| ("modelscale", s)));
        let properties = keys.map(|(k, v)| (k.to_owned(), v.to_owned())).collect();
        let entity = Entity { properties };
        let bounds = crate::breaks::bounds(&entity, &cube).unwrap();
        bounds.max.x - bounds.min.x
    };
    assert_eq!((size(None), size(Some("0.25"))), (16., 4.));
}
