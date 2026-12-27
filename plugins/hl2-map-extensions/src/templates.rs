use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub(crate) type Templates = BTreeMap<String, Value>;

/// Leave room for the parser and worker stack even in unoptimized builds.
const MAX_DEPTH: usize = 48;
const MAX_EXPANDED_NODES: usize = 100_000;

pub(crate) fn expand(templates: &Templates, entry: Value) -> Result<Value, String> {
    if !entry.is_object() {
        return Err("template entry must be an object".to_owned());
    }
    let mut expander = Expander {
        active: Vec::new(),
        nodes: 0,
    };
    expander.expand_value(templates, &entry, 0)
}

struct Expander {
    active: Vec<String>,
    nodes: usize,
}

impl Expander {
    fn error(&self, message: impl AsRef<str>) -> String {
        match self.active.last() {
            Some(name) => format!("template '{name}': {}", message.as_ref()),
            None => format!("entry: {}", message.as_ref()),
        }
    }

    fn reserve(&mut self, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err(self.error(format!("expansion exceeds maximum depth {MAX_DEPTH}")));
        }
        self.nodes += 1;
        if self.nodes > MAX_EXPANDED_NODES {
            return Err(self.error(format!(
                "expansion exceeds maximum of {MAX_EXPANDED_NODES} nodes"
            )));
        }
        Ok(())
    }

    fn expand_value(
        &mut self,
        templates: &Templates,
        value: &Value,
        depth: usize,
    ) -> Result<Value, String> {
        self.reserve(depth)?;
        match value {
            Value::Object(map) => self.expand_object(templates, map, depth),
            Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.expand_value(templates, item, depth + 1)?);
                }
                Ok(Value::Array(out))
            }
            _ => Ok(value.clone()),
        }
    }

    fn expand_object(
        &mut self,
        templates: &Templates,
        map: &Map<String, Value>,
        depth: usize,
    ) -> Result<Value, String> {
        let mut base = match map.get("use") {
            None => Map::new(),
            Some(Value::String(name)) => self.template(templates, name, depth + 1)?,
            Some(_) => return Err(self.error("\"use\" must be a string naming a template")),
        };
        self.merge(templates, &mut base, map, depth)?;
        Ok(Value::Object(base))
    }

    fn template(
        &mut self,
        templates: &Templates,
        name: &str,
        depth: usize,
    ) -> Result<Map<String, Value>, String> {
        if let Some(start) = self.active.iter().position(|active| active == name) {
            let mut cycle: Vec<&str> = self.active[start..].iter().map(String::as_str).collect();
            cycle.push(name);
            return Err(format!("template cycle: {}", cycle.join(" -> ")));
        }
        let Some(raw) = templates.get(name) else {
            return Err(self.error(format!("unknown template '{name}'")));
        };
        let Some(raw_object) = raw.as_object() else {
            return Err(format!("template '{name}' must be an object"));
        };
        if raw_object.contains_key("id") {
            return Err(format!(
                "template '{name}' must not define a top-level \"id\""
            ));
        }
        self.active.push(name.to_owned());
        let result = self.expand_value(templates, raw, depth);
        self.active.pop();
        match result? {
            Value::Object(map) => Ok(map),
            _ => Err(format!("template '{name}' must be an object")),
        }
    }

    // Only plain objects merge. A new template, array or scalar replaces the old value.
    fn merge(
        &mut self,
        templates: &Templates,
        base: &mut Map<String, Value>,
        overrides: &Map<String, Value>,
        depth: usize,
    ) -> Result<(), String> {
        for (key, value) in overrides {
            if key == "use" {
                continue;
            }
            if let Some(Value::Object(existing)) = base.get_mut(key)
                && let Value::Object(fields) = value
                && !fields.contains_key("use")
            {
                self.reserve(depth + 1)?;
                self.merge(templates, existing, fields, depth + 1)?;
            } else {
                base.insert(key.clone(), self.expand_value(templates, value, depth + 1)?);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
