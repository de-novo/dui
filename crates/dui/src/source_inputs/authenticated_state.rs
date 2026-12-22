//! Owns the generated state of a signed-in user.

use crate::session_state;
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};

/// Adds a state with the storage, cookies and responses that the source expects of a signed-in
/// user, unless the project declares that state itself.
pub(super) fn add_authenticated_session_state(inputs: &mut Value, model: &SourceModel) {
    const STATE: &str = "mock:authenticated-session";
    if inputs
        .get("states")
        .and_then(Value::as_object)
        .is_some_and(|states| states.contains_key(STATE))
    {
        return;
    }
    let Some(storage) = session_state::derive_storage_session(model) else {
        return;
    };
    let graphql_proofs = std::collections::BTreeMap::new();
    let (resources, resource_provenance, _) =
        session_state::derive_response_mocks(model, &[], &graphql_proofs);
    let mut execution = Map::new();
    insert_strings(&mut execution, "storage", &storage.storage);
    insert_strings(&mut execution, "sessionStorage", &storage.session_storage);
    insert_strings(&mut execution, "cookies", &storage.cookies);
    if !resources.is_empty() {
        execution.insert("resources".into(), json!(resources));
    }
    let mut provenance_execution = Map::new();
    for field in ["storage", "sessionStorage", "cookies"] {
        let of_field = storage
            .provenance
            .iter()
            .filter_map(|(name, provenance)| Some((name.split_once('.')?, provenance)))
            .filter(|((store, _), _)| *store == field)
            .map(|((_, key), provenance)| (key, provenance));
        insert_strings(&mut provenance_execution, field, of_field);
    }
    insert_strings(&mut provenance_execution, "resources", &resource_provenance);
    let entry = json!({
        "execution": Value::Object(execution),
        "generated": true,
        "provenance": {"execution": Value::Object(provenance_execution)}
    });
    if let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut) {
        states.insert(STATE.into(), entry);
    }
}

/// Adds the values below `field` unless there are none.
fn insert_strings<'a, K: Into<String>>(
    target: &mut Map<String, Value>,
    field: &str,
    values: impl IntoIterator<Item = (K, &'a String)>,
) {
    let values: Map<String, Value> = values
        .into_iter()
        .map(|(key, value)| (key.into(), json!(value)))
        .collect();
    if !values.is_empty() {
        target.insert(field.into(), Value::Object(values));
    }
}
