//! What did not load on a map, kept in its row of the campaign report's history: the lists at the
//! top of the report only know the map that was active last.
use serde_json::Value;
use std::collections::BTreeMap;

/// The errors of the map that is left, from its metadata and its sounds.
pub(super) fn of(metadata: &Value, sounds: Option<&BTreeMap<String, String>>) -> Value {
    let models = &metadata["models"];
    serde_json::json!({
        "texture_errors": metadata["texture_errors"],
        "model_errors": models["errors"],
        "characters_missing": models["characters_missing"],
        "collision_warnings": models["collision_warnings"],
        "collision_models_missing": models["collision_models_missing"],
        "sound_errors": sounds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_that_is_left_keeps_its_errors() {
        let metadata = serde_json::json!({
            "texture_errors": ["decals/a: no surface in reach"],
            "models": {"errors": ["models/b.mdl"], "characters_missing": ["npc_antlion"],
                "collision_warnings": [], "collision_models_missing": 1},
        });
        let sounds = BTreeMap::from([("c.wav".to_owned(), "absent".to_owned())]);
        let left = of(&metadata, Some(&sounds));
        assert_eq!(left["texture_errors"][0], "decals/a: no surface in reach");
        assert_eq!(left["model_errors"][0], "models/b.mdl");
        assert_eq!(left["characters_missing"][0], "npc_antlion");
        assert_eq!(left["collision_models_missing"], 1);
        assert_eq!(left["sound_errors"]["c.wav"], "absent");
        assert!(of(&metadata, None)["sound_errors"].is_null());
    }
}
