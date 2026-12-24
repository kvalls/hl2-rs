//! Looks on models: a `look` in a descriptor or where it is placed changes what every material of
//! its models shows ([`modkit_core::look`]).

use modkit_core::Entity;
use modkit_core::look::{self, Look};
use serde::Deserialize;

/// A look as a file has it: `{ "tint": [160, 60, 50], "opacity": 1, "gloss": 0.2, "glow": 0 }`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(try_from = "Written")]
pub struct ModelLook(pub Look);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    tint: Option<[u8; 3]>,
    opacity: Option<f32>,
    gloss: Option<f32>,
    glow: Option<f32>,
}

impl TryFrom<Written> for ModelLook {
    type Error = String;

    fn try_from(w: Written) -> Result<Self, String> {
        let look = Look {
            tint: w.tint,
            opacity: w.opacity,
            gloss: w.gloss,
            glow: w.glow,
        };
        look.check().map_err(|e| format!("look: {e}"))?;
        Ok(Self(look))
    }
}

impl ModelLook {
    pub fn is_none(&self) -> bool {
        self.0 == Look::default()
    }

    /// This look with what `over` changes in place of its own.
    pub fn under(self, over: Self) -> Self {
        Self(self.0.under(over.0))
    }
}

/// Whether an entity has a model of its own that a look can change.
pub(crate) fn has_model<'a>(mut keys: impl Iterator<Item = (&'a String, &'a String)>) -> bool {
    keys.any(|(k, v)| k.eq_ignore_ascii_case("model") && v.to_ascii_lowercase().ends_with(".mdl"))
}

/// The look an entity has.
fn own(entity: &Entity) -> Look {
    entity
        .get(look::KEY)
        .and_then(|changes| look::of(&format!("?{changes}")))
        .unwrap_or_default()
}

/// Puts `over` on the look of an entity's model; an entity without one is left alone.
pub(crate) fn give(entity: &mut Entity, over: ModelLook) {
    if !has_model(entity.properties.iter().map(|(k, v)| (k, v))) {
        return;
    }
    set(entity, own(entity).under(over.0));
}

/// A lamp that is out gives no light of its own, whatever its look.
pub(crate) fn put_out(entity: &mut Entity) {
    let look = own(entity);
    set(entity, Look { glow: None, ..look });
}

/// Of an entity added to a map: what its model looks like while its circuit is off.
const OFF_LOOK: &str = "_off_look";

/// Makes each entity from `from` on that has a circuit and an [`OFF_LOOK`] the lit part of its
/// name, with an unlit twin. Returns what is wrong.
pub(crate) fn twins(entities: &mut Vec<Entity>, from: usize) -> Vec<String> {
    let mut problems = Vec::new();
    let mut added = Vec::new();
    for entity in &mut entities[from..] {
        let Some(changes) = entity.get(OFF_LOOK).map(str::to_owned) else {
            continue;
        };
        entity.properties.retain(|(k, _)| k != OFF_LOOK);
        let name = entity.get("targetname").unwrap_or_default().to_owned();
        let circuit = entity.get(crate::circuits::KEY).is_some();
        let has_model = has_model(entity.properties.iter().map(|(k, v)| (k, v)));
        let written = format!("?{changes}");
        let look = Look::parse(&written).ok();
        let Some((_, over)) = look.filter(|_| circuit && has_model && !name.is_empty()) else {
            problems.push(format!(
                "{OFF_LOOK} {changes:?} of {name:?} needs a right look, a name, _circuit and a model"
            ));
            continue;
        };
        let mut twin = entity.clone();
        crate::fixtures::set(entity, "targetname", &crate::circuits::LIT.name(&name));
        crate::fixtures::set(&mut twin, "targetname", &crate::circuits::UNLIT.name(&name));
        put_out(&mut twin);
        give(&mut twin, ModelLook(over));
        added.push(twin);
    }
    entities.extend(added);
    problems
}

fn set(entity: &mut Entity, look: Look) {
    entity
        .properties
        .retain(|(k, _)| !k.eq_ignore_ascii_case(look::KEY));
    if let Some(changes) = look.name("").strip_prefix('?') {
        entity
            .properties
            .push((look::KEY.to_owned(), changes.to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(model: &str) -> Entity {
        Entity {
            properties: vec![("model".into(), model.into())],
        }
    }

    #[test]
    fn a_placed_look_goes_over_the_one_of_the_descriptor_key_by_key() {
        let read = |text: &str| serde_json::from_str::<ModelLook>(text).unwrap();
        let mut chair = entity("models/chair.mdl");
        give(&mut chair, read(r#"{"tint":[1,2,3],"gloss":1}"#));
        give(&mut chair, read(r#"{"gloss":0.5,"glow":1}"#));
        assert_eq!(chair.get(look::KEY), Some("tint=1,2,3&gloss=0.5&glow=1"));
        put_out(&mut chair);
        assert_eq!(chair.get(look::KEY), Some("tint=1,2,3&gloss=0.5"));
        let mut brush = entity("*3");
        give(&mut brush, read(r#"{"glow":1}"#));
        assert_eq!(brush.get(look::KEY), None);
    }

    #[test]
    fn an_added_prop_of_a_circuit_gets_an_unlit_twin_with_its_off_look() {
        let mut lamp = entity("models/lamp.mdl");
        for (key, value) in [
            ("targetname", "shade"),
            ("_circuit", "c"),
            ("_off_look", "glow=0"),
        ] {
            lamp.properties.push((key.into(), value.into()));
        }
        let mut entities = vec![lamp];
        assert!(twins(&mut entities, 0).is_empty());
        let names: Vec<_> = entities
            .iter()
            .map(|e| e.get("targetname").unwrap())
            .collect();
        assert_eq!(names, ["shade_lit", "shade_unlit"]);
        assert_eq!(entities[0].get(look::KEY), None);
        assert_eq!(entities[1].get(look::KEY), Some("glow=0"));
    }

    #[test]
    fn a_wrong_look_is_refused() {
        for text in [r#"{"shine":1}"#, r#"{"opacity":2}"#, r#"{"base":"a/b"}"#] {
            assert!(serde_json::from_str::<ModelLook>(text).is_err(), "{text}");
        }
    }
}
