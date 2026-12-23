//! What a file places by itself, in the map or its 3D skybox: brush edits, whose two spaces are
//! kept apart, and free-standing models.

use crate::looks::ModelLook;
use crate::miniature::Space;
use hl2_map_edit::edit::Edit;
use modkit_core::{Entity, World};
use serde::{Deserialize, Deserializer, de::Error};

/// A file's brush edits: those of the map, which this is, and those of the skybox (`"in": "sky"`),
/// given as seen from the map. Each list keeps its order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brushes {
    map: Vec<Edit>,
    pub sky: Vec<Edit>,
}

impl std::ops::Deref for Brushes {
    type Target = Vec<Edit>;
    fn deref(&self) -> &Vec<Edit> {
        &self.map
    }
}

impl std::ops::DerefMut for Brushes {
    fn deref_mut(&mut self) -> &mut Vec<Edit> {
        &mut self.map
    }
}

impl<'de> Deserialize<'de> for Brushes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut brushes = Self::default();
        for mut value in Vec::<serde_json::Value>::deserialize(d)? {
            let space = value.as_object_mut().and_then(|v| v.remove("in"));
            let space = space.map(Space::deserialize).transpose();
            let space = space.map_err(D::Error::custom)?.unwrap_or_default();
            let edit = Edit::deserialize(value).map_err(D::Error::custom)?;
            match space {
                Space::Map => brushes.map.push(edit),
                Space::Sky => brushes.sky.push(edit),
            }
        }
        Ok(brushes)
    }
}

impl Brushes {
    /// Each edit as a line of a file.
    pub fn lines(&self) -> Result<Vec<String>, serde_json::Error> {
        let map = self.map.iter().map(serde_json::to_string);
        let sky = self.sky.iter().map(|edit| {
            let line = serde_json::to_string(edit)?;
            Ok(line.replacen('{', r#"{"in":"sky","#, 1))
        });
        map.chain(sky).collect()
    }
}

/// A model standing by itself. In the map it is solid where the model has a shape.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub model: String,
    pub origin: [f32; 3],
    /// Pitch, yaw and roll, in degrees.
    #[serde(default)]
    pub angles: [f32; 3],
    #[serde(default)]
    pub skin: usize,
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub(crate) look: ModelLook,
    #[serde(default, rename = "in")]
    pub(crate) space: Space,
}

fn one() -> f32 {
    1.
}

/// Adds the file's models that go to `space`; returns how many.
pub(crate) fn models(models: &[Model], space: Space, world: &mut World) -> usize {
    let mut added = 0;
    for model in models.iter().filter(|m| m.space == space) {
        let numbers = |v: [f32; 3]| format!("{} {} {}", v[0], v[1], v[2]);
        let properties: Vec<(String, String)> = [
            ("classname", "prop_dynamic".to_owned()),
            ("model", model.model.clone()),
            ("origin", numbers(model.origin)),
            ("angles", numbers(model.angles)),
            ("skin", model.skin.to_string()),
            ("modelscale", model.scale.to_string()),
            ("solid", "6".to_owned()),
        ]
        .map(|(k, v)| (k.to_owned(), v))
        .into();
        let mut entity = Entity { properties };
        crate::looks::give(&mut entity, model.look);
        world.entities.push(entity);
        added += 1;
    }
    added
}
