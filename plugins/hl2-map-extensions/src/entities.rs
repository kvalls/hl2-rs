//! The `entities` list of a map file: the map's own entities, found by Hammer ID, removed or
//! given another model, place or keys, and new ones. Those changed keep their names and
//! outputs, so what calls them still finds them.

use crate::format::MapExtension;
use modkit_core::{Entity, World};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Keys an edit may not set: the entity is found by one, and other things find it by the others.
const KEPT: [&str; 3] = ["classname", "hammerid", "targetname"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntityEdit {
    /// The map's entity to remove or change.
    pub hammerid: Option<u32>,
    /// The classname of one to add.
    pub class: Option<String>,
    #[serde(default)]
    pub op: Op,
    pub model: Option<String>,
    pub origin: Option<[f32; 3]>,
    pub angles: Option<[f32; 3]>,
    /// Any other keys of the entity, by name.
    #[serde(default)]
    pub keys: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    #[default]
    Change,
    Remove,
    Add,
}

impl EntityEdit {
    /// The keys it sets, in the form a map has them.
    fn sets(&self) -> impl Iterator<Item = (&str, String)> {
        let vector = |v: [f32; 3]| format!("{} {} {}", v[0], v[1], v[2]);
        let model = self.model.iter().map(|m| ("model", m.clone()));
        let origin = self.origin.iter().map(move |v| ("origin", vector(*v)));
        let angles = self.angles.iter().map(move |v| ("angles", vector(*v)));
        let keys = self.keys.iter().map(|(k, v)| (k.as_str(), v.clone()));
        model.chain(origin).chain(angles).chain(keys)
    }

    /// What is wrong with it, whatever the map.
    fn check(&self) -> Result<(), String> {
        let adds = self.op == Op::Add;
        // A new entity has no name that others know yet.
        let kept = |key: &&String| {
            let kept = &KEPT[..if adds { 2 } else { 3 }];
            kept.iter().any(|kept| kept.eq_ignore_ascii_case(key))
        };
        if let Some(key) = self.keys.keys().find(kept) {
            return Err(format!("`keys` may not set {key}"));
        }
        if adds {
            return match (&self.hammerid, &self.class, &self.origin) {
                (None, Some(_), Some(_)) => Ok(()),
                _ => Err("`add` takes a `class` and an `origin`, and no Hammer ID".into()),
            };
        }
        if self.hammerid.is_none() || self.class.is_some() {
            return Err("names the map's entity by `hammerid`, and takes no `class`".into());
        }
        match (self.op, self.sets().next()) {
            (Op::Remove, Some(_)) => Err("`remove` takes nothing but the Hammer ID".into()),
            (Op::Change, None) => Err("changes nothing".into()),
            _ => Ok(()),
        }
    }
}

/// Makes the file's entity edits; returns how many, and a console line for each that cannot be.
pub(crate) fn apply(file: &MapExtension, world: &mut World) -> (usize, Vec<String>) {
    let mut made = 0;
    let mut problems = Vec::new();
    for (n, edit) in file.entities.iter().enumerate() {
        match edit.check().and_then(|()| make(edit, world)) {
            Ok(()) => made += 1,
            Err(why) => {
                let id = edit.hammerid.map(|id| format!(" (Hammer ID {id})"));
                problems.push(format!(
                    "map_ext: {} entities {}{}: {why}",
                    file.stem(),
                    n + 1,
                    id.unwrap_or_default()
                ));
            }
        }
    }
    (made, problems)
}

fn make(edit: &EntityEdit, world: &mut World) -> Result<(), String> {
    if let Some(class) = &edit.class {
        let mut entity = Entity {
            properties: vec![("classname".into(), class.clone())],
        };
        set(edit, &mut entity);
        world.entities.push(entity);
        return Ok(());
    }
    let found = world.entities.iter_mut().find(|e| {
        e.get("hammerid").and_then(|id| id.parse().ok()) == edit.hammerid
            && e.class() != "info_null"
    });
    let entity = found.ok_or("the map has no such entity, or it is removed already")?;
    if edit.op == Op::Remove {
        // Its place in the list stays, which later references count by. The ID stays with it to
        // tell what it was.
        entity
            .properties
            .retain(|(k, _)| k.eq_ignore_ascii_case("hammerid"));
        let class = ("classname".into(), "info_null".into());
        entity.properties.insert(0, class);
        return Ok(());
    }
    set(edit, entity);
    Ok(())
}

fn set(edit: &EntityEdit, entity: &mut Entity) {
    for (key, value) in edit.sets() {
        let properties = &mut entity.properties;
        let same = |(k, _): &(String, String)| k.eq_ignore_ascii_case(key);
        match properties.iter().position(same) {
            Some(at) => properties[at].1 = value,
            None => properties.push((key.to_owned(), value)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::MapExtensions;
    use modkit_core::world_extension::WorldExtension;
    use modkit_core::{Entity, World};

    fn world() -> World {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: pairs.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        };
        let breen = [
            ("classname", "npc_breen"),
            ("hammerid", "7"),
            ("targetname", "Breen"),
            ("origin", "0 0 0"),
            ("OnDeath", "a,b,,0,-1"),
        ];
        let prop = [("classname", "prop_dynamic"), ("hammerid", "8")];
        World {
            entities: vec![entity(&breen), entity(&prop)],
            ..Default::default()
        }
    }

    fn applied(file: &str) -> (usize, Vec<String>, World) {
        let extensions = MapExtensions::parse(&[], &[file]).unwrap();
        let mut world = world();
        let edits = extensions.extend("hl2", "m", &mut world, &crate::NO_MODELS);
        (edits, extensions.take_report(), world)
    }

    #[test]
    fn entities_change_or_go_by_hammer_id_and_keep_their_names_and_outputs() {
        let (edits, report, world) = applied(
            r#"{ "game": "hl2", "map": "m", "entities": [
                { "hammerid": 7, "model": "models/a.mdl", "origin": [1, 2.5, -3],
                  "keys": { "solid": "0" } },
                { "hammerid": 8, "op": "remove" },
                { "op": "add", "class": "npc_barney", "origin": [4, 5, 6],
                  "keys": { "targetname": "b" } } ] }"#,
        );
        assert_eq!(edits, 3, "{report:?}");
        let added = &world.entities[2];
        assert_eq!(added.class(), "npc_barney");
        assert_eq!(added.get("targetname"), Some("b"));
        assert_eq!(added.get("origin"), Some("4 5 6"));
        let breen = &world.entities[0];
        assert_eq!(breen.class(), "npc_breen");
        for (key, value) in [
            ("targetname", "Breen"),
            ("OnDeath", "a,b,,0,-1"),
            ("origin", "1 2.5 -3"),
            ("model", "models/a.mdl"),
            ("solid", "0"),
        ] {
            assert_eq!(breen.get(key), Some(value), "{key}");
        }
        assert_eq!(world.entities[1].class(), "info_null");
        assert_eq!(world.entities.len(), 3);
    }

    #[test]
    fn unknown_ids_and_edits_that_make_no_sense_are_reported_and_change_nothing() {
        let (edits, report, after) = applied(
            r#"{ "game": "hl2", "map": "m", "entities": [
                { "hammerid": 9, "op": "remove" },
                { "hammerid": 7 },
                { "hammerid": 7, "op": "remove", "model": "models/a.mdl" },
                { "hammerid": 7, "keys": { "TargetName": "x" } },
                { "op": "add", "class": "npc_barney" } ] }"#,
        );
        assert_eq!(edits, 0);
        let said = report.join("\n");
        for (n, why) in [
            (1, "no such entity"),
            (2, "changes nothing"),
            (3, "nothing but the Hammer ID"),
            (4, "may not set TargetName"),
            (5, "takes a `class` and an `origin`"),
        ] {
            let line = format!("entities {n}");
            assert!(said.contains(&line) && said.contains(why), "{said}");
        }
        let keys = |w: &World| {
            let all = w.entities.iter().map(|e| e.properties.clone());
            all.collect::<Vec<_>>()
        };
        assert_eq!(keys(&after), keys(&world()));
        let unknown = r#"{ "game": "hl2", "map": "m",
            "entities": [{ "hammerid": 7, "modle": "a" }] }"#;
        let refused = MapExtensions::parse(&[], &[unknown]).map(drop);
        assert!(refused.unwrap_err().contains("modle"));
    }
}
