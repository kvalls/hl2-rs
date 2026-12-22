//! A material in a file: its path, or a look of it, `{ "base": "a/b", "tint": [160, 60, 50],
//! "opacity": 1, "gloss": 0.2, "glow": 0 }`. In memory both are the material's name, which holds
//! the look ([`modkit_core::look`]). For `#[serde(with = ...)]`.

use modkit_core::look::{self, Look};
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};

/// A look as a file has it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tint: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gloss: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glow: Option<f32>,
}

/// A name as it is typed or written in one string: a plain path stays as it is, one with a look
/// comes to the only name of that look.
pub fn named(name: &str) -> Result<String, String> {
    if look::base(name) == name {
        return Ok(name.to_owned());
    }
    let (base, look) = Look::parse(name)?;
    of(base, look)
}

fn of(base: &str, look: Look) -> Result<String, String> {
    if base.trim().is_empty() || look::base(base) != base {
        return Err(format!("base {base:?} is not a material"));
    }
    look.check()?;
    Ok(look.name(base))
}

struct Name(String);

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Name;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(
                    "a material: its path, or { \"base\": path } with tint, opacity, gloss or glow",
                )
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<Name, E> {
                named(name).map(Name).map_err(E::custom)
            }
            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Name, M::Error> {
                let written = Written::deserialize(MapAccessDeserializer::new(map))?;
                let look = Look {
                    tint: written.tint,
                    opacity: written.opacity,
                    gloss: written.gloss,
                    glow: written.glow,
                };
                of(&written.base, look).map(Name).map_err(de::Error::custom)
            }
        }
        from.deserialize_any(Either)
    }
}

struct Shown<'a>(&'a str);

impl Serialize for Shown<'_> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let Some(look) = look::of(self.0) else {
            return to.serialize_str(self.0);
        };
        let written = Written {
            base: look::base(self.0).to_owned(),
            tint: look.tint,
            opacity: look.opacity,
            gloss: look.gloss,
            glow: look.glow,
        };
        written.serialize(to)
    }
}

pub fn serialize<S: Serializer>(name: &str, to: S) -> Result<S::Ok, S::Error> {
    Shown(name).serialize(to)
}

pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    Name::deserialize(from).map(|name| name.0)
}

/// Of a key that may be left out.
pub mod optional {
    use super::{Deserialize, Deserializer, Name, Serialize, Serializer, Shown};

    pub fn serialize<S: Serializer>(name: &Option<String>, to: S) -> Result<S::Ok, S::Error> {
        name.as_deref().map(Shown).serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
        Option::<Name>::deserialize(from).map(|name| name.map(|n| n.0))
    }
}

/// Of the materials of a box's sides.
pub mod sides {
    use super::{Deserialize, Deserializer, Name, Serializer, Shown};
    use std::collections::BTreeMap;

    type Sides = BTreeMap<String, String>;

    pub fn serialize<S: Serializer>(sides: &Sides, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(sides.iter().map(|(side, name)| (side, Shown(name))))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Sides, D::Error> {
        let sides = BTreeMap::<String, Name>::deserialize(from)?;
        Ok(sides
            .into_iter()
            .map(|(side, name)| (side, name.0))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::edit::{Edit, check};
    use serde_json::json;

    fn add(material: serde_json::Value) -> serde_json::Value {
        json!({ "op": "add", "min": [0.0, 0.0, 0.0], "max": [8.0, 8.0, 8.0],
            "material": material, "sides": { "+z": { "base": "a/top", "glow": 0.5 }, "-z": "a/under" } })
    }

    #[test]
    fn a_file_keeps_a_path_a_path_and_a_look_a_look() {
        for material in [
            json!("Wood/Door"),
            json!({ "base": "a/b", "tint": [160, 60, 50], "opacity": 0.5, "gloss": 1.0, "glow": 0.0 }),
        ] {
            let edit: Edit = serde_json::from_value(add(material.clone())).unwrap();
            check(&edit).unwrap();
            assert_eq!(serde_json::to_value(&edit).unwrap(), add(material));
        }
        // The one-string form of a console comes to the same edit.
        let typed = add(json!("a/b?gloss=0.5&tint=1,2,3"));
        let edit: Edit = serde_json::from_value(typed).unwrap();
        let look = add(json!({ "base": "a/b", "tint": [1, 2, 3], "gloss": 0.5 }));
        assert_eq!(edit, serde_json::from_value(look).unwrap());
        assert_eq!(edit.materials()[0], "a/b?tint=1,2,3&gloss=0.5");
    }

    #[test]
    fn a_wrong_look_says_what_is_wrong() {
        for (material, says) in [
            (json!({ "base": "a/b", "shine": 1 }), "shine"),
            (json!({ "tint": [1, 2, 3] }), "base"),
            (json!({ "base": "" }), "not a material"),
            (json!({ "base": "a/b?glow=1" }), "not a material"),
            (json!({ "base": "a/b", "opacity": 2 }), "0 to 1"),
            (json!({ "base": "a/b", "tint": [1, 2] }), "length"),
            (json!("a/b?shine=1"), "shine"),
            (json!(3), "a material"),
        ] {
            let error = serde_json::from_value::<Edit>(add(material)).unwrap_err();
            assert!(error.to_string().contains(says), "{error}");
        }
    }

    #[test]
    fn the_map_s_own_walls_cannot_be_see_through() {
        let brush = [[0., 0., 0.], [8., 8., 8.]];
        let glass = json!({ "base": "a/b", "opacity": 0.5 });
        let cut = json!({ "op": "cut", "brush": brush, "hole": brush, "material": glass });
        let paint = json!({ "op": "paint", "brush": brush, "side": "all", "material": glass });
        for edit in [cut, paint] {
            let edit: Edit = serde_json::from_value(edit).unwrap();
            assert!(check(&edit).unwrap_err().contains("opacity"));
        }
        let edit: Edit = serde_json::from_value(add(glass)).unwrap();
        check(&edit).unwrap();
    }
}
