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
    fn a_wrong_look_is_refused() {
        for text in [r#"{"shine":1}"#, r#"{"opacity":2}"#, r#"{"base":"a/b"}"#] {
            assert!(serde_json::from_str::<ModelLook>(text).is_err(), "{text}");
        }
    }
}
