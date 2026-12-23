//! Expand authoring defaults once, before the usual typed descriptor checks.
use crate::format::{Descriptor, MapExtension};
use crate::templates::{self, Templates};
use crate::{Catalog, json};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Bundle {
    templates: Templates,
    descriptors: Vec<Value>,
}

pub(super) fn bundle(source: &str) -> Result<Bundle, String> {
    let value: Value = json::parse(source).map_err(|e| e.to_string())?;
    if value.get("kind").is_some() || value.get("use").is_some() {
        return Ok(Bundle {
            descriptors: vec![value],
            ..Bundle::default()
        });
    }
    if value.get("templates").is_none() && value.get("descriptors").is_none() {
        return Err("expected a descriptor or a catalog".into());
    }
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// A push replaces only the named record, preserving its siblings and templates.
pub(super) fn replace(sources: &mut Vec<String>, id: &str, entry: &Value) -> Result<(), String> {
    for source in sources.iter_mut() {
        let mut value: Value = json::parse(source).map_err(|e| e.to_string())?;
        if value["id"] == id {
            *source = entry.to_string();
            return Ok(());
        }
        if let Some(entries) = value.get_mut("descriptors").and_then(Value::as_array_mut)
            && let Some(old) = entries.iter_mut().find(|item| item["id"] == id)
        {
            *old = entry.clone();
            *source = value.to_string();
            return Ok(());
        }
    }
    sources.push(entry.to_string());
    Ok(())
}

impl Catalog {
    pub fn parse(sources: &[&str]) -> Result<Self, String> {
        let mut catalog = Self::default();
        let mut entries = Vec::new();
        for source in sources {
            let group = bundle(source).map_err(|e| format!("descriptor: {e}"))?;
            for (name, body) in group.templates {
                if catalog.templates.insert(name.clone(), body).is_some() {
                    return Err(format!("duplicate template {name}"));
                }
            }
            entries.extend(group.descriptors);
        }
        for name in catalog.templates.keys() {
            templates::expand(&catalog.templates, serde_json::json!({"use": name}))?;
        }
        catalog.add_entries(entries)?;
        Ok(catalog)
    }

    fn add_entries(&mut self, entries: Vec<Value>) -> Result<(), String> {
        for entry in entries {
            let id = entry
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .ok_or("descriptor needs an id")?
                .to_owned();
            let expanded = templates::expand(&self.templates, entry)
                .map_err(|e| format!("descriptor {id}: {e}"))?;
            for part in parts(expanded, &id)? {
                let d: Descriptor =
                    serde_json::from_value(part).map_err(|e| format!("descriptor {id}: {e}"))?;
                let key = d.id().to_owned();
                if self.descriptors.insert(key.clone(), d).is_some() {
                    return Err(format!("duplicate descriptor {key}"));
                }
            }
        }
        for d in self.descriptors.values() {
            self.check_parts(d).map_err(|e| format!("{} {e}", d.id()))?;
        }
        Ok(())
    }
}

impl MapExtension {
    pub(super) fn prepare(&mut self, shared: &Catalog) -> Result<(), String> {
        if !self.descriptors.is_empty() {
            let mut local = shared.clone();
            local.add_entries(std::mem::take(&mut self.descriptors))?;
            self.local = Some(Box::new(local));
        }
        for n in 0..self.buildings.len() {
            let catalog = self.local.as_deref().unwrap_or(shared);
            let building = crate::lower::building(&self.buildings, n, catalog)?;
            self.check_circuits(&building)?;
        }
        for name in self.circuits.keys() {
            crate::circuits::check_name(name)?;
        }
        self.prepare_styles(shared)?;
        self.check_edits()
    }
    /// Refuses a lamp in, or a switch of, a circuit the file does not have.
    fn check_circuits(&self, building: &crate::plan::Building) -> Result<(), String> {
        let rooms = building.storeys.iter().flat_map(|s| &s.rooms);
        for fixture in rooms.flat_map(|r| &r.fixtures) {
            let circuit = fixture.circuit.as_ref();
            if let Some(name) = circuit.filter(|c| !self.circuits.contains_key(*c)) {
                return Err(format!("{}: unknown circuit {name}", fixture.path));
            }
            crate::switches::check(fixture, &self.circuits)?;
        }
        Ok(())
    }
}

/// A single-model fixture keeps its optional light, with what switches it, and names its entity automatically.
fn parts(mut entry: Value, id: &str) -> Result<Vec<Value>, String> {
    let prop = entry["kind"] == "prop";
    let mut parts = Vec::new();
    if prop {
        let entity = format!("{id}.model");
        let mut fixture = serde_json::json!({"kind":"fixture", "id":id, "entities":[entity]});
        for key in [
            "light", "circuit", "off", "health", "effects", "switch", "controls", "seats",
        ] {
            if let Some(value) = entry.as_object_mut().unwrap().remove(key) {
                fixture[key] = value;
            }
        }
        parts.push(fixture);
        entry["id"] = entity.into();
        entry["kind"] = "entity".into();
    }
    if entry["kind"] == "entity" {
        if let Some(model) = entry.as_object_mut().unwrap().remove("model") {
            if entry.get("keyvalues").is_none() {
                entry["keyvalues"] = serde_json::json!({});
            }
            let keys = entry["keyvalues"]
                .as_object_mut()
                .ok_or_else(|| format!("{id}: expected keyvalues object"))?;
            keys.insert("model".into(), model);
        }
        if prop
            && entry["keyvalues"]["model"]
                .as_str()
                .is_none_or(str::is_empty)
        {
            return Err(format!("{id}: prop needs a model"));
        }
    }
    parts.push(entry);
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use crate::Catalog;

    #[test]
    fn lamp_keeps_model_defaults_and_overrides_only_brightness() {
        let defaults = r#"{"templates":{"lamp":{"kind":"prop","classname":"prop_dynamic",
          "keyvalues":{"solid":"6"},"light":{"color":[120,150,180],"brightness":60,
          "fifty_percent":80,"zero_percent":260}}}}"#;
        let variant = r#"{"id":"desk","use":"lamp","model":"desk.mdl","light":{"brightness":30}}"#;
        let catalog = Catalog::parse(&[variant, defaults]).unwrap();
        let fixture = catalog.fixture("desk").unwrap();
        let light = fixture.light.as_ref().unwrap();
        assert_eq!(light.brightness, 30.);
        assert_eq!(light.color, [120., 150., 180.]);
        let entity = catalog.entity(&fixture.entities[0]).unwrap();
        assert_eq!(entity.keyvalues["model"], "desk.mdl");
        assert_eq!(entity.keyvalues["solid"], "6");
        assert!(Catalog::parse(&[defaults, defaults]).is_err());
        assert!(
            Catalog::parse(&[
                defaults,
                variant,
                r#"{"kind":"entity","id":"desk.model","classname":"test"}"#
            ])
            .is_err()
        );
        assert!(Catalog::parse(&[defaults, r#"{"id":"bad","use":"lamp"}"#]).is_err());
    }
}
