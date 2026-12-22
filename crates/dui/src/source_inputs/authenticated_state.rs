//! Owns the generated state of a signed-in user.

use crate::session_state;
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::path::Path;

/// Read, normalize, and validate the project-supplied source renderer inputs for one
/// extraction. A malformed or unmatched input is a CLI error rather than a silent placeholder
/// because the value was explicit reviewer evidence.
pub(super) fn add_authenticated_session_state(
    inputs: &mut Value,
    _source_root: &Path,
    model: &SourceModel,
) {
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
    if !storage.storage.is_empty() {
        execution.insert(
            "storage".into(),
            Value::Object(
                storage
                    .storage
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    if !storage.session_storage.is_empty() {
        execution.insert(
            "sessionStorage".into(),
            Value::Object(
                storage
                    .session_storage
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    if !storage.cookies.is_empty() {
        execution.insert(
            "cookies".into(),
            Value::Object(
                storage
                    .cookies
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    if !resources.is_empty() {
        execution.insert(
            "resources".into(),
            Value::Object(
                resources
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ),
        );
    }
    let mut provenance_execution = Map::new();
    let mut storage_provenance = Map::new();
    let mut session_provenance = Map::new();
    let mut cookie_provenance = Map::new();
    for (compound, provenance) in storage.provenance {
        let Some((field, key)) = compound.split_once('.') else {
            continue;
        };
        if field == "storage" {
            storage_provenance.insert(key.into(), json!(provenance));
        } else if field == "sessionStorage" {
            session_provenance.insert(key.into(), json!(provenance));
        } else if field == "cookies" {
            cookie_provenance.insert(key.into(), json!(provenance));
        }
    }
    if !storage_provenance.is_empty() {
        provenance_execution.insert("storage".into(), Value::Object(storage_provenance));
    }
    if !session_provenance.is_empty() {
        provenance_execution.insert("sessionStorage".into(), Value::Object(session_provenance));
    }
    if !cookie_provenance.is_empty() {
        provenance_execution.insert("cookies".into(), Value::Object(cookie_provenance));
    }
    if !resource_provenance.is_empty() {
        provenance_execution.insert(
            "resources".into(),
            Value::Object(
                resource_provenance
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    let entry = json!({
        "execution": Value::Object(execution),
        "generated": true,
        "provenance": {"execution": Value::Object(provenance_execution)}
    });
    if let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut) {
        states.insert(STATE.into(), entry);
    }
}
