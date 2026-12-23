//! Lamp effects: what each makes, how circuits and breaking act on them, and what a file may
//! not say.

use crate::{DESCRIPTORS, MapExtensions};
use modkit_core::{Entity, World, world_extension::WorldExtension};
use serde_json::{Value, json};

fn file(fixture: Value) -> Value {
    json!({ "game": "hl2", "map": "m", "circuits": { "hall": { "on": false } }, "buildings": [{
        "building_id": "b", "kit": "room.basic",
        "storeys": [{ "z": [0, 128], "rooms": [{
            "room_id": "a", "min": [0, 0], "max": [256, 256],
            "ceiling": { "fixtures": [fixture] } }] }] }] })
}

fn parse(file: &Value) -> Result<MapExtensions, String> {
    MapExtensions::parse(DESCRIPTORS, &[&file.to_string()])
}

fn built(fixture: Value) -> World {
    let mut world = World::default();
    let extensions = parse(&file(fixture)).unwrap();
    extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
    world
}

fn of<'a>(world: &'a World, class: &str) -> &'a Entity {
    let own = world.entities.iter().find(|e| e.class() == class);
    own.unwrap_or_else(|| panic!("no {class}"))
}

const LAMP: &str = "lamp.ceiling.dome";

#[test]
fn a_lamp_without_effects_has_none() {
    let world = built(json!({ "fixture": LAMP, "effects": { "beam": false } }));
    let classes: Vec<&str> = world.entities.iter().map(Entity::class).collect();
    for class in [
        "point_spotlight",
        "env_sprite",
        "env_lightglow",
        "env_spark",
        "light_spot",
    ] {
        assert!(!classes.contains(&class), "{classes:?}");
    }
}

#[test]
fn effects_start_and_switch_with_their_circuit_and_go_as_the_lamp_breaks() {
    let effects = json!({ "beam": true, "glow": { "size": 2 }, "halo": { "color": [200, 100, 50] },
        "sparks": true });
    let world = built(json!({ "fixture": LAMP, "circuit": "hall", "health": 5,
        "effects": effects }));
    // Down from the ceiling.
    assert_eq!(of(&world, "point_spotlight").get("angles"), Some("90 0 0"));
    assert_eq!(of(&world, "point_spotlight").get("spawnflags"), Some("0"));
    assert_eq!(of(&world, "env_sprite").get("scale"), Some("2"));
    assert_eq!(
        of(&world, "env_lightglow").get("rendercolor"),
        Some("0 0 0")
    );
    assert_eq!(of(&world, "env_lightglow").get("_color"), Some("100 50 25"));
    let relay = world
        .entities
        .iter()
        .find(|e| e.get("targetname") == Some("hall_on"));
    let on: Vec<&str> = (relay.unwrap().properties.iter())
        .filter(|(k, _)| k == "OnTrigger")
        .map(|(_, v)| v.as_str())
        .collect();
    let has = |end: &str| on.iter().any(|o| o.ends_with(end));
    assert!(
        has("_beam,LightOn,,0,-1") && has("_glow,ShowSprite,,0,-1"),
        "{on:?}"
    );
    assert!(has("_halo,Color,100 50 25,0,-1"), "{on:?}");
    assert!(!on.iter().any(|o| o.contains("_sparks")));
    let glass = of(&world, "func_breakable");
    let broken: Vec<&str> = (glass.properties.iter())
        .filter(|(k, _)| k == "OnBreak")
        .map(|(_, v)| v.as_str())
        .collect();
    for part in [
        "_beam,Kill",
        "_glow,Kill",
        "_halo,Kill",
        "_sparks,SparkOnce",
    ] {
        assert!(
            broken.iter().any(|o| o.contains(part)),
            "{part}: {broken:?}"
        );
    }
}

#[test]
fn a_cone_and_a_pattern_shape_the_lamps_light() {
    let effects = json!({ "cone": { "outer": 30 }, "pattern": true });
    let world = built(json!({ "fixture": LAMP, "effects": effects }));
    let light = of(&world, "light_spot");
    assert_eq!(
        (light.get("angles"), light.get("_cone")),
        (Some("90 0 0"), Some("30"))
    );
    // A layer of its own, which its light for models follows.
    let style = light.get("style").unwrap();
    assert_eq!(style, "65");
    assert_eq!(of(&world, "light_dynamic").get("style"), Some(style));
    assert!(light.get("pattern").is_some() && !world.lightmap_styles.is_empty());
}

#[test]
fn what_a_file_may_not_say_names_the_place() {
    for (effects, said) in [
        (json!({ "beam": { "colour": [1, 2, 3] } }), "colour"),
        (json!({ "flash": true }), "flash"),
        (json!({ "pattern": "A1" }), "pattern"),
        (json!({ "sparks": true }), "health"),
    ] {
        let fixture = json!({ "fixture": LAMP, "effects": effects });
        let Err(error) = parse(&file(fixture)) else {
            panic!("{said} is taken");
        };
        assert!(error.contains(said), "{error}");
    }
}
