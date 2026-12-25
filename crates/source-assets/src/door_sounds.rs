//! What each door of a map sounds like: the mapper's choice, else the door model's `door_options`
//! (CBasePropDoor::CalcDoorSounds), else the class's default (CBaseDoor::Precache).

use crate::keyvalues::Entry;
use crate::models::studio_keyvalues;
use crate::vpk::Vfs;
use modkit_core::{DoorSounds, Entity, World};
use std::collections::BTreeMap;

/// Fills `World::door_sounds`; the models' key values are read once per model.
pub fn resolve(world: &mut World, vfs: &Vfs) {
    let mut models: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    let mut found = BTreeMap::new();
    for (id, entity) in world.entities.iter().enumerate() {
        let sounds = match entity.class() {
            "prop_door_rotating" => {
                let model = entity.get("model").unwrap_or("").to_lowercase();
                let options = models.entry(model).or_insert_with_key(|model| {
                    let text = vfs.read(model).ok().flatten();
                    let text = text.and_then(|mdl| studio_keyvalues(&mdl).ok().flatten());
                    text.map_or_else(Vec::new, |text| door_options(&text))
                });
                prop_door(entity, options)
            }
            "func_door" => sliding(entity, "DoorSound"),
            "func_door_rotating" => sliding(entity, "RotDoorSound"),
            "func_movelinear" | "func_water_analog" => linear(entity),
            _ => continue,
        };
        found.insert(id, sounds);
    }
    world.door_sounds = found;
}

/// UTIL_ValidateSoundName: an empty name or "0" is none.
fn named(name: Option<&str>) -> Option<String> {
    name.filter(|name| !name.is_empty() && *name != "0")
        .map(str::to_owned)
}

/// The blocks of a model's `door_options` (skin<n>, hardware<n>, defaults).
fn door_options(text: &str) -> Vec<Entry> {
    let entries = crate::keyvalues::parse(text).unwrap_or_default();
    let mut blocks = (entries.iter()).flat_map(|e| std::iter::once(e).chain(e.children()));
    blocks
        .find(|e| e.key.eq_ignore_ascii_case("door_options"))
        .map_or_else(Vec::new, |e| e.children().to_vec())
}

/// CBasePropDoor: open, close and move by skin, the handle by hardware, each else by "defaults".
fn prop_door(entity: &Entity, options: &[Entry]) -> DoorSounds {
    let number = |key| entity.get(key).and_then(|v| v.trim().parse().ok());
    let skin = format!("skin{}", number("skin").unwrap_or(0));
    let hardware = format!("hardware{}", number("hardware").unwrap_or(0));
    let from = |block: &str, key: &str| {
        let block = options.iter().find(|e| e.key.eq_ignore_ascii_case(block))?;
        let entry = (block.children().iter()).find(|e| e.key.eq_ignore_ascii_case(key))?;
        named(entry.text())
    };
    let sound = |own: &str, block: &str, key: &str| {
        named(entity.get(own))
            .or_else(|| from(block, key))
            .or_else(|| from("defaults", key))
            .unwrap_or_default()
    };
    let moving = sound("soundmoveoverride", &skin, "move");
    DoorSounds {
        opening: moving.clone(),
        closing: moving,
        opened: sound("soundopenoverride", &skin, "open"),
        closed: sound("soundcloseoverride", &skin, "close"),
        locked: sound("soundlockedoverride", &hardware, "locked"),
        unlocked: sound("soundunlockedoverride", &hardware, "unlocked"),
    }
}

/// CBaseDoor: closing sounds like opening unless it has sounds of its own.
fn sliding(entity: &Entity, defaults: &str) -> DoorSounds {
    let sound = |key: &str, default: &str| {
        named(entity.get(key)).unwrap_or_else(|| format!("{defaults}.{default}"))
    };
    let (opening, opened) = (
        sound("noise1", "DefaultMove"),
        sound("noise2", "DefaultArrive"),
    );
    DoorSounds {
        closing: named(entity.get("startclosesound")).unwrap_or_else(|| opening.clone()),
        closed: named(entity.get("closesound")).unwrap_or_else(|| opened.clone()),
        opening,
        opened,
        locked: sound("locked_sound", "DefaultLocked"),
        unlocked: named(entity.get("unlocked_sound")).unwrap_or_default(),
    }
}

/// CFuncMoveLinear: one sound for moving and one for arriving.
fn linear(entity: &Entity) -> DoorSounds {
    let moving = named(entity.get("StartSound")).unwrap_or_default();
    let arrived = named(entity.get("StopSound")).unwrap_or_default();
    DoorSounds {
        opening: moving.clone(),
        closing: moving,
        opened: arrived.clone(),
        closed: arrived,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(pairs: &[(&str, &str)]) -> Entity {
        let pair = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
        Entity {
            properties: pairs.iter().map(pair).collect(),
        }
    }

    #[test]
    fn a_prop_door_sounds_as_its_model_says_for_its_skin_and_handle() {
        let options = door_options(
            r#"mdlkeyvalue { door_options {
                defaults { move "DoorSound.Move" open "Doors.Open" close "Doors.Close"
                           locked "DoorHandles.Locked1" unlocked "DoorHandles.Unlocked1" }
                skin1 { close "Doors.Metal" }
                hardware2 { unlocked "DoorHandles.Unlocked2" } } }"#,
        );
        let sounds = prop_door(
            &door(&[
                ("skin", "1"),
                ("hardware", "2"),
                ("soundopenoverride", "Own.Open"),
            ]),
            &options,
        );
        assert_eq!(sounds.opening, "DoorSound.Move");
        assert_eq!(sounds.closing, "DoorSound.Move");
        assert_eq!(sounds.opened, "Own.Open", "the mapper's choice wins");
        assert_eq!(sounds.closed, "Doors.Metal", "by skin");
        assert_eq!(sounds.locked, "DoorHandles.Locked1", "by default");
        assert_eq!(sounds.unlocked, "DoorHandles.Unlocked2", "by hardware");
        assert_eq!(prop_door(&door(&[]), &[]), DoorSounds::default());
    }

    #[test]
    fn a_sliding_door_has_defaults_and_closes_as_it_opens() {
        let plain = sliding(&door(&[("noise2", "0")]), "DoorSound");
        assert_eq!(plain.opening, "DoorSound.DefaultMove");
        assert_eq!(plain.closed, "DoorSound.DefaultArrive");
        assert_eq!(plain.locked, "DoorSound.DefaultLocked");
        assert_eq!(plain.unlocked, "", "DoorSound.Null");
        let own = sliding(
            &door(&[
                ("noise1", "Doors.Move10"),
                ("closesound", "Doors.FullClose8"),
            ]),
            "DoorSound",
        );
        assert_eq!(own.closing, "Doors.Move10");
        assert_eq!(own.closed, "Doors.FullClose8");
    }
}
