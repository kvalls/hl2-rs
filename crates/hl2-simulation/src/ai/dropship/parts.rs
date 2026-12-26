//! What a dropship brings along (Source SDK server/hl2/npc_combinedropship.cpp, Spawn and
//! SpawnTroop make it as they need it). Here it comes with the map, hidden, so its models, bodies
//! and sequences are ready: the container or the jeep, and one scripted_sequence for each soldier
//! who may come out.

use super::{container, Load, CLASS, MAX_SOLDIERS};
use crate::ai::spawn::{POOL_KEY, POOL_ORIGIN};
use modkit_core::{Entity, World};

/// A ship's keys for what `append_loads` made for it. A copy of the ship has them too.
const LOAD: &str = "hl2rs_dropship_load";
const SCRIPT: &str = "hl2rs_dropship_script";
/// What the hidden entities are called in the pool.
const LABEL: &str = "dropship";
/// SF_SCRIPT_REPEATABLE, NOINTERRUPT, HIGH_PRIORITY and OVERRIDESTATE.
const SCRIPT_FLAGS: u32 = 4 | 32 | 64 | 512;

/// The key of a ship's template of this soldier, from 0.
pub fn template_key(soldier: usize) -> String {
    match soldier {
        0 => "NPCTemplate".into(),
        next => format!("NPCTemplate{}", next + 1),
    }
}

fn hidden(pairs: &[(&str, &str)]) -> Entity {
    let own = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    let place = format!("{} {} {}", POOL_ORIGIN.x, POOL_ORIGIN.y, POOL_ORIGIN.z);
    let common = [("origin".into(), place), (POOL_KEY.into(), LABEL.into())];
    Entity {
        properties: own.chain(common).collect(),
    }
}

/// What this ship carries that is not on the map itself.
fn load(ship: &Entity) -> Option<Entity> {
    match Load::of(ship) {
        Load::Soldiers => Some(hidden(&[
            ("classname", container::CLASS),
            ("targetname", container::NAME),
            ("model", container::MODEL),
        ])),
        Load::Jeep => Some(hidden(&[
            ("classname", "prop_dynamic_override"),
            ("targetname", "dropship_jeep"),
            ("model", "models/buggy.mdl"),
            ("solid", "6"),
        ])),
        _ => None,
    }
}

/// The run out of the container of one of its soldiers (SpawnTroop's scripted_sequence).
fn script(ship: &Entity, soldier: usize) -> Option<Entity> {
    let filled = |key: &str| ship.get(key).filter(|value| !value.trim().is_empty());
    let npc = filled(&template_key(soldier))?;
    let own = filled("targetname").unwrap_or("");
    let end = format!("{own},NPCFinishDustoff,{npc},0,-1");
    Some(hidden(&[
        ("classname", "scripted_sequence"),
        ("targetname", "hl2rs_dropship_deploy"),
        ("spawnflags", &SCRIPT_FLAGS.to_string()),
        ("m_iszEntity", npc),
        ("m_iszPlay", "Dropship_Deploy"),
        ("m_fMoveTo", "4"),
        ("OnEndSequence", &end),
    ]))
}

/// Adds to the map what its dropships bring along. It has to come before the models are read.
pub fn append_loads(world: &mut World) {
    for id in 0..world.entities.len() {
        let ship = &world.entities[id];
        if ship.class() != CLASS || ship.get(POOL_KEY).is_some() {
            continue;
        }
        let mut made = Vec::new();
        made.extend(load(ship).map(|load| (LOAD.to_owned(), load)));
        if Load::of(ship) == Load::Soldiers {
            let scripts = (0..MAX_SOLDIERS).filter_map(|i| Some((i, script(ship, i)?)));
            made.extend(scripts.map(|(i, script)| (format!("{SCRIPT}{i}"), script)));
        }
        for (key, entity) in made {
            let next = world.entities.len().to_string();
            world.entities[id].properties.push((key, next));
            world.entities.push(entity);
        }
    }
}

fn made(ship: &Entity, key: &str) -> Option<usize> {
    ship.get(key)?.parse().ok()
}

/// What `append_loads` made for a ship to carry.
pub fn load_of(ship: &Entity) -> Option<usize> {
    made(ship, LOAD)
}

/// The scripted_sequence of one of its soldiers.
pub fn script_of(ship: &Entity, soldier: usize) -> Option<usize> {
    made(ship, &format!("{SCRIPT}{soldier}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ship_with_soldiers_brings_its_container_and_their_scripts() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let mut world = World {
            entities: vec![
                entity(&[
                    ("classname", CLASS),
                    ("targetname", "ship"),
                    ("CrateType", "1"),
                    ("NPCTemplate", "one"),
                    ("NPCTemplate3", "three"),
                ]),
                entity(&[("classname", CLASS), ("CrateType", "-2")]),
                entity(&[("classname", CLASS), ("CrateType", "-3")]),
            ],
            ..Default::default()
        };
        append_loads(&mut world);
        assert_eq!(world.entities.len(), 7);
        let ship = &world.entities[0];
        let load = &world.entities[load_of(ship).unwrap()];
        assert_eq!(load.class(), container::CLASS);
        assert_eq!(script_of(ship, 1), None);
        let script = &world.entities[script_of(ship, 2).unwrap()];
        assert_eq!(script.get("m_iszEntity"), Some("three"));
        let end = script.get("OnEndSequence");
        assert_eq!(end, Some("ship,NPCFinishDustoff,three,0,-1"));
        // An APC is on the map itself, a jeep is not.
        assert_eq!(load_of(&world.entities[1]), None);
        let jeep = load_of(&world.entities[2]).unwrap();
        assert_eq!(world.entities[jeep].get("model"), Some("models/buggy.mdl"));
    }
}
