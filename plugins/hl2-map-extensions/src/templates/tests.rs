use super::{MAX_DEPTH, Templates, expand};
use serde_json::{Value, json};

fn templates(entries: Vec<(&str, Value)>) -> Templates {
    entries
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

#[test]
fn object_merge_recurses_and_removes_use() {
    let set = templates(vec![(
        "base",
        json!({
            "name": "base",
            "nested": {"a": 1, "b": 2},
            "keep": true
        }),
    )]);
    let out = expand(
        &set,
        json!({
            "use": "base",
            "nested": {"b": 3, "c": 4},
            "extra": "x"
        }),
    )
    .unwrap();
    assert_eq!(
        out,
        json!({
            "name": "base",
            "nested": {"a": 1, "b": 3, "c": 4},
            "keep": true,
            "extra": "x"
        })
    );
}

#[test]
fn arrays_and_scalars_replace() {
    let set = templates(vec![(
        "base",
        json!({
            "arr": [1, 2, 3],
            "nested": {"arr": [1, 2], "value": "old"},
            "flag": true
        }),
    )]);
    let out = expand(
        &set,
        json!({
            "use": "base",
            "arr": [9],
            "nested": {"arr": []},
            "flag": false
        }),
    )
    .unwrap();
    assert_eq!(
        out,
        json!({
            "arr": [9],
            "nested": {"arr": [], "value": "old"},
            "flag": false
        })
    );
}

#[test]
fn nested_use_works_in_objects_and_arrays() {
    let set = templates(vec![
        ("part", json!({"kind": "part", "size": 1})),
        (
            "base",
            json!({
                "parts": [{"use": "part", "size": 2}],
                "slot": {"from": "base", "only_base": true}
            }),
        ),
        ("replacement", json!({"from": "replacement"})),
    ]);
    let out = expand(
        &set,
        json!({
            "use": "base",
            "slot": {"use": "replacement", "x": 2},
            "more": [{"use": "part", "size": 3}]
        }),
    )
    .unwrap();
    assert_eq!(
        out,
        json!({
            "parts": [{"kind": "part", "size": 2}],
            "slot": {"from": "replacement", "x": 2},
            "more": [{"kind": "part", "size": 3}]
        })
    );
}

#[test]
fn chained_templates_merge_in_order_and_allow_entry_id() {
    let set = templates(vec![
        (
            "base",
            json!({"a": 1, "b": 2, "nested": {"x": 1}, "from_base": true}),
        ),
        (
            "middle",
            json!({"use": "base", "b": 3, "nested": {"y": 2}, "from_middle": true}),
        ),
    ]);
    let out = expand(
        &set,
        json!({
            "use": "middle",
            "c": 4,
            "id": "entry-id",
            "nested": {"z": 3}
        }),
    )
    .unwrap();
    assert_eq!(
        out,
        json!({
            "a": 1,
            "b": 3,
            "c": 4,
            "id": "entry-id",
            "nested": {"x": 1, "y": 2, "z": 3},
            "from_base": true,
            "from_middle": true
        })
    );
}

#[test]
fn rejects_invalid_entries_uses_and_templates() {
    let err = expand(&Templates::new(), json!([1])).unwrap_err();
    assert!(err.contains("object"), "{err}");

    let err = expand(&Templates::new(), json!({"use": 7})).unwrap_err();
    assert!(err.contains("use") && err.contains("string"), "{err}");

    let err = expand(&Templates::new(), json!({"use": "missing"})).unwrap_err();
    assert!(err.contains("missing") && err.contains("unknown"), "{err}");

    let set = templates(vec![
        ("bad_use", json!({"nested": {"use": 42}})),
        ("source", json!({"use": "absent"})),
        ("not_object", json!([1, 2])),
        ("has_id", json!({"id": "forbidden", "a": 1})),
    ]);

    let err = expand(&set, json!({"use": "bad_use"})).unwrap_err();
    assert!(err.contains("bad_use") && err.contains("string"), "{err}");

    let err = expand(&set, json!({"use": "source"})).unwrap_err();
    assert!(err.contains("source") && err.contains("absent"), "{err}");

    let err = expand(&set, json!({"use": "not_object"})).unwrap_err();
    assert!(
        err.contains("not_object") && err.contains("object"),
        "{err}"
    );

    let err = expand(&set, json!({"use": "has_id"})).unwrap_err();
    assert!(err.contains("has_id") && err.contains("id"), "{err}");
}

#[test]
fn rejects_template_cycles_at_top_level_and_nested() {
    let set = templates(vec![("a", json!({"use": "b"})), ("b", json!({"use": "a"}))]);
    let err = expand(&set, json!({"use": "a"})).unwrap_err();
    assert!(
        err.contains("cycle") && err.contains('a') && err.contains('b'),
        "{err}"
    );

    let set = templates(vec![
        ("outer", json!({"items": [{"use": "inner"}]})),
        ("inner", json!({"deep": {"use": "outer"}})),
    ]);
    let err = expand(&set, json!({"use": "outer"})).unwrap_err();
    assert!(err.contains("cycle"), "{err}");
    assert!(err.contains("outer") && err.contains("inner"), "{err}");
}

#[test]
fn bounds_depth_and_total_nodes() {
    let mut deep = Templates::new();
    deep.insert("t0".to_owned(), json!({"leaf": 1}));
    for i in 1..=MAX_DEPTH + 2 {
        let below = format!("t{}", i - 1);
        deep.insert(format!("t{i}"), json!({"use": below}));
    }
    let err = expand(&deep, json!({"use": format!("t{}", MAX_DEPTH + 2)})).unwrap_err();
    assert!(err.contains("depth"), "{err}");

    let mut wide = Templates::new();
    wide.insert("t0".to_owned(), json!({"leaf": 1}));
    for i in 1..=20 {
        let below = format!("t{}", i - 1);
        let left = below.clone();
        wide.insert(
            format!("t{i}"),
            json!({"a": {"use": left}, "b": {"use": below}}),
        );
    }
    let err = expand(&wide, json!({"use": "t20"})).unwrap_err();
    assert!(err.contains("nodes"), "{err}");
}
