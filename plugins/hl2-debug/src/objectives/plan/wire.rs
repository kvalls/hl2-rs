//! The JSON shape shared by the plan root, groups and leaf tasks.
use super::{Group, Node};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        parse_node(Value::deserialize(deserializer)?, "$").map_err(serde::de::Error::custom)
    }
}

fn children(
    object: &mut Map<String, Value>,
    key: &str,
    context: &str,
) -> Result<Vec<Value>, String> {
    match object.remove(key) {
        Some(Value::Array(children)) => Ok(children),
        None => Ok(Vec::new()),
        _ => Err(format!("{context}: {key} must be an array")),
    }
}

fn parse_node(value: Value, path: &str) -> Result<Node, String> {
    let Value::Object(mut object) = value else {
        return Err(format!("{path}: expected an objective node object"));
    };
    let context = match object.get("id").and_then(Value::as_str) {
        Some(id) => format!("{path} (id {id:?})"),
        None => path.to_owned(),
    };
    let manual = !object.contains_key("sequence")
        && !object.contains_key("parallel")
        && object.contains_key("id")
        && object.contains_key("title");
    let sequence = children(&mut object, "sequence", &context)?;
    let parallel = children(&mut object, "parallel", &context)?;
    let condition = manual || object.contains_key("condition");
    let shapes = [
        ("condition", condition),
        ("sequence", !sequence.is_empty()),
        ("parallel", !parallel.is_empty()),
    ];
    let present: Vec<_> = shapes
        .into_iter()
        .filter_map(|(key, used)| used.then_some(key))
        .collect();
    let [shape] = present.as_slice() else {
        let found = if present.is_empty() {
            "none".to_owned()
        } else {
            present.join(" and ")
        };
        return Err(format!(
            "{context}: expected exactly one of condition, sequence, or parallel; found {found}"
        ));
    };
    let invalid = |error: serde_json::Error| format!("{context}: {error}");
    let value = Value::Object(object);
    if condition {
        return serde_json::from_value(value)
            .map(Node::Task)
            .map_err(invalid);
    }
    let mut group: Group = serde_json::from_value(value).map_err(invalid)?;
    group.sequential = *shape == "sequence";
    group.tasks = if group.sequential { sequence } else { parallel }
        .into_iter()
        .enumerate()
        .map(|(index, value)| parse_node(value, &format!("{path}.{shape}[{index}]")))
        .collect::<Result<_, _>>()?;
    Ok(Node::Group(group))
}

#[derive(Serialize)]
struct GroupForm<'a> {
    #[serde(flatten)]
    group: &'a Group,
    #[serde(skip_serializing_if = "Option::is_none")]
    sequence: Option<&'a [Node]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parallel: Option<&'a [Node]>,
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Node::Task(task) => task.serialize(serializer),
            Node::Group(group) => GroupForm {
                group,
                sequence: group.sequential.then_some(&group.tasks),
                parallel: (!group.sequential).then_some(&group.tasks),
            }
            .serialize(serializer),
        }
    }
}
