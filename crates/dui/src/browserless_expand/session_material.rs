//! Owns the authenticated-session inputs proven by the project or by observed reads.

use super::{
    artifacts::path_in_project, pending_requests::observed_pending_requests,
    probe_context::ProbeContext,
};
use crate::{graphql_shape, session_state};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn manifest_execution_material(app_root: &Path) -> Option<(String, Map<String, Value>, Value)> {
    let manifest_path = app_root.join("dui.json");
    let manifest: Value = serde_json::from_slice(&fs::read(manifest_path).ok()?).ok()?;
    let mut execution = Map::new();
    let mut provenance = Map::new();
    let mut insert_string_map = |field: &str, values: Option<&Value>| {
        let Some(values) = values.and_then(Value::as_object) else {
            return;
        };
        let mut clean = Map::new();
        let mut keys = Vec::new();
        for (key, raw) in values {
            let Some(raw) = raw.as_str() else {
                continue;
            };
            let Some(value) =
                dui_core::auth::resolve_env_value(raw, |name| std::env::var(name).ok())
            else {
                continue;
            };
            clean.insert(key.clone(), json!(value));
            keys.push(key.clone());
        }
        if !clean.is_empty() {
            execution.insert(field.into(), Value::Object(clean));
            provenance.insert(field.into(), json!({"declared":"dui.json","keys":keys}));
        }
    };
    insert_string_map("storage", manifest.get("localStorage"));
    insert_string_map("sessionStorage", manifest.get("sessionStorage"));
    insert_string_map("cookies", manifest.get("cookies"));
    if let Some(storage_state) = manifest.get("storageState").and_then(Value::as_str) {
        let path = path_in_project(app_root, storage_state);
        if let Ok(bytes) = fs::read(&path)
            && let Ok(raw) = serde_json::from_slice::<Value>(&bytes)
        {
            let bundle = dui_core::auth::parse_storage_state_json(&raw);
            for (field, values) in [
                ("cookies", bundle.cookies),
                ("storage", bundle.local_storage),
                ("sessionStorage", bundle.session_storage),
            ] {
                if values.is_empty() {
                    continue;
                }
                let keys = values.keys().cloned().collect::<Vec<_>>();
                let target = execution
                    .entry(field)
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .expect("manifest session object");
                for (key, value) in values {
                    target.insert(key, json!(value));
                }
                provenance.insert(
                    field.into(),
                    json!({"declared":"dui.json storageState","keys":keys}),
                );
            }
        }
    }
    if let Some(responses) = manifest.get("mockResponses").and_then(Value::as_object) {
        let mut resources = Map::new();
        for (path, body) in responses {
            resources.insert(
                path.clone(),
                json!({"body":body,"contentType":"application/json"}),
            );
        }
        if !resources.is_empty() {
            let keys = resources.keys().cloned().collect::<Vec<_>>();
            execution.insert("resources".into(), Value::Object(resources));
            provenance.insert(
                "resources".into(),
                json!({"declared":"dui.json mockResponses","keys":keys}),
            );
        }
    }
    (!execution.is_empty()).then(|| {
        (
            "declared:dui.json".into(),
            execution,
            Value::Object(provenance),
        )
    })
}

fn nested_derived_provenance(
    storage: &std::collections::BTreeMap<String, String>,
    resources: &std::collections::BTreeMap<String, String>,
) -> Value {
    let mut out = Map::new();
    for (compound, text) in storage {
        let Some((field, key)) = compound.split_once('.') else {
            continue;
        };
        out.entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("nested execution provenance")
            .insert(key.to_owned(), json!(text));
    }
    if !resources.is_empty() {
        out.insert(
            "resources".into(),
            Value::Object(
                resources
                    .iter()
                    .map(|(key, value)| (key.clone(), json!(value)))
                    .collect(),
            ),
        );
    }
    Value::Object(out)
}

pub(super) fn mocked_execution_values(
    material: &Map<String, Value>,
    provenance: &Value,
) -> Vec<Value> {
    let mut out = Vec::new();
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        let Some(values) = material.get(field).and_then(Value::as_object) else {
            continue;
        };
        for (key, value) in values {
            let provenance_text = provenance
                .get(field)
                .and_then(|group| group.get(key))
                .and_then(Value::as_str);
            if provenance_text.is_some_and(|text| text.starts_with("mock:")) {
                out.push(json!({
                    "expression": format!("execution.{field}.{key}"),
                    "value": value,
                    "provenance": provenance_text,
                }));
            }
        }
    }
    out
}

fn parse_observed_storage_read(entry: &Value) -> Option<session_state::ObservedStorageRead> {
    let key = entry
        .get("key")
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())?;
    let mechanism = match entry.get("area").and_then(Value::as_str) {
        Some("localStorage") => dui_core::source_model::SessionReadMechanism::LocalStorage,
        Some("sessionStorage") => dui_core::source_model::SessionReadMechanism::SessionStorage,
        Some("cookie") => dui_core::source_model::SessionReadMechanism::CookieStore,
        _ => return None,
    };
    Some(session_state::ObservedStorageRead {
        mechanism,
        key: key.to_owned(),
        value_type: entry
            .get("valueType")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// Every stored key that the run asked for, whether it was there or not.
pub(super) fn observed_storage_reads(output: &Value) -> Vec<session_state::ObservedStorageRead> {
    let reads = output["storageReads"].as_array().into_iter().flatten();
    reads.filter_map(parse_observed_storage_read).collect()
}

/// The stores and keys that the run found something under. The cookies are one text without a key.
pub(super) fn observed_present_keys(output: &Value) -> Vec<(&'static str, Option<String>)> {
    let reads = output["storageReads"].as_array().into_iter().flatten();
    reads
        .filter(|read| read["present"] == true)
        .filter_map(|read| {
            let store = match read["area"].as_str()? {
                "localStorage" => "storage",
                "sessionStorage" => "sessionStorage",
                "cookie" => "cookies",
                _ => return None,
            };
            Some((store, read["key"].as_str().map(str::to_owned)))
        })
        .collect()
}

pub(super) fn observed_absent_storage_reads(
    output: &Value,
) -> Vec<session_state::ObservedStorageRead> {
    let mut absent = BTreeMap::<(u8, String), session_state::ObservedStorageRead>::new();
    let mut present = BTreeSet::<(u8, String)>::new();
    for entry in output
        .get("storageReads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(read) = parse_observed_storage_read(entry) else {
            continue;
        };
        let id = (read.mechanism as u8, read.key.clone());
        match entry.get("present").and_then(Value::as_bool) {
            Some(true) => {
                present.insert(id);
            }
            Some(false) => {
                absent.entry(id).or_insert(read);
            }
            None => {}
        }
    }
    absent
        .into_values()
        .filter(|read| !present.contains(&(read.mechanism as u8, read.key.clone())))
        .collect()
}

pub(super) fn observed_absent_web_storage_reads(
    output: &Value,
) -> Vec<session_state::ObservedStorageRead> {
    observed_absent_storage_reads(output)
        .into_iter()
        .filter(|read| {
            matches!(
                read.mechanism,
                dui_core::source_model::SessionReadMechanism::LocalStorage
                    | dui_core::source_model::SessionReadMechanism::SessionStorage
            )
        })
        .collect()
}

pub(super) fn merge_observed_session_material(
    material: &mut Map<String, Value>,
    provenance: &mut Value,
    observed: &session_state::DerivedSession,
) -> Vec<String> {
    let mut added = Vec::new();
    for (field, values) in [
        ("storage", &observed.storage),
        ("sessionStorage", &observed.session_storage),
        ("cookies", &observed.cookies),
    ] {
        if values.is_empty() {
            continue;
        }
        let target = material
            .entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("session material object");
        let provenance_target = provenance
            .as_object_mut()
            .expect("session provenance object")
            .entry(field)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("session provenance field object");
        for (key, value) in values {
            if target.contains_key(key) {
                continue;
            }
            target.insert(key.clone(), json!(value));
            let compound = format!("{field}.{key}");
            if let Some(text) = observed.provenance.get(&compound) {
                provenance_target.insert(key.clone(), json!(text));
            }
            added.push(compound);
        }
    }
    added
}

pub(super) fn material_from_derived_session(
    derived: &session_state::DerivedSession,
) -> (Map<String, Value>, Value) {
    let mut execution = Map::new();
    for (field, values) in [
        ("storage", &derived.storage),
        ("sessionStorage", &derived.session_storage),
        ("cookies", &derived.cookies),
    ] {
        if !values.is_empty() {
            execution.insert(
                field.into(),
                Value::Object(
                    values
                        .iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect(),
                ),
            );
        }
    }
    (
        execution,
        nested_derived_provenance(&derived.provenance, &std::collections::BTreeMap::new()),
    )
}

pub(super) struct SessionExecutionCandidate {
    pub(super) source: &'static str,
    pub(super) name: String,
    pub(super) material: Map<String, Value>,
    pub(super) provenance: Value,
    pub(super) unresolved_requests: Vec<String>,
    pub(super) runtime_observed_keys: Vec<String>,
    pub(super) key_sources: BTreeMap<String, &'static str>,
}

fn execution_key_sources(
    material: &Map<String, Value>,
    source: &'static str,
) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            for key in values.keys() {
                out.insert(format!("{field}.{key}"), source);
            }
        }
    }
    out
}

pub(super) fn derived_session_key_names(derived: &session_state::DerivedSession) -> Vec<String> {
    let mut out = Vec::new();
    for (field, values) in [
        ("storage", &derived.storage),
        ("sessionStorage", &derived.session_storage),
        ("cookies", &derived.cookies),
    ] {
        out.extend(values.keys().map(|key| format!("{field}.{key}")));
    }
    out.sort();
    out
}

pub(super) fn declared_session_candidates(
    inputs: Option<&Value>,
    include_generated_session_state: bool,
) -> Vec<SessionExecutionCandidate> {
    let mut out = Vec::new();
    if let Some(states) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
    {
        let mut names = states.keys().cloned().collect::<Vec<_>>();
        names.sort_by_key(|name| (name.starts_with("mock:"), name.clone()));
        for name in names {
            let generated = states
                .get(&name)
                .and_then(|state| state.get("generated"))
                .and_then(Value::as_bool)
                == Some(true);
            let excluded = name == "mock:authenticated-session" && !include_generated_session_state;
            if generated && (excluded || crate::source_inputs::is_request_state(&name)) {
                continue;
            }
            let Some(execution) = states
                .get(&name)
                .and_then(crate::source_inputs::executable_state_material)
            else {
                continue;
            };
            let provenance = states
                .get(&name)
                .and_then(|state| state.get("provenance"))
                .and_then(|value| value.get("execution"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            let source = if generated { "derived" } else { "declared" };
            out.push(SessionExecutionCandidate {
                source,
                name,
                material: execution.clone(),
                provenance,
                unresolved_requests: Vec::new(),
                runtime_observed_keys: Vec::new(),
                key_sources: execution_key_sources(execution, source),
            });
        }
    }
    out
}

pub(super) fn session_execution_materials_for(
    inputs: Option<&Value>,
    model: &SourceModel,
    context: &ProbeContext,
    default_output: &Value,
) -> (Vec<SessionExecutionCandidate>, Vec<String>) {
    let mut out = declared_session_candidates(inputs, false);
    if let Some((name, material, provenance)) = manifest_execution_material(&context.app_root) {
        let key_sources = execution_key_sources(&material, "declared");
        out.push(SessionExecutionCandidate {
            source: "declared",
            name,
            material,
            provenance,
            unresolved_requests: Vec::new(),
            runtime_observed_keys: Vec::new(),
            key_sources,
        });
    }

    let observed_requests = observed_pending_requests(default_output, &context.base_url);
    let graphql_proofs =
        graphql_shape::prove_graphql_response_shapes(&context.project_root, &observed_requests);
    let (derived_resources, derived_resource_provenance, unresolved_requests) =
        session_state::derive_response_mocks(model, &observed_requests, &graphql_proofs);
    let derived_storage = session_state::derive_storage_session(model);
    if !derived_resources.is_empty() {
        for candidate in &mut out {
            candidate.add_derived_resources(&derived_resources, &derived_resource_provenance);
        }
    }
    if derived_storage.is_some() || !derived_resources.is_empty() {
        out.extend(derived_candidate(
            derived_storage.unwrap_or_default(),
            derived_resources,
            &derived_resource_provenance,
            &unresolved_requests,
        ));
    }
    if let Some(observed) = session_state::derive_observed_storage_session(
        model,
        &observed_absent_storage_reads(default_output),
    ) {
        add_observed_session(&mut out, &observed, &unresolved_requests);
    }
    if !unresolved_requests.is_empty() {
        for candidate in &mut out {
            if candidate.unresolved_requests.is_empty() {
                candidate.unresolved_requests = unresolved_requests.clone();
            }
        }
    }
    (out, unresolved_requests)
}

impl SessionExecutionCandidate {
    /// Adds the proven answers this session does not have an answer of its own for.
    fn add_derived_resources(
        &mut self,
        resources: &BTreeMap<String, Value>,
        texts: &BTreeMap<String, String>,
    ) {
        let own = self
            .material
            .entry("resources")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("session resources object");
        for (path, resource) in resources {
            if !own.contains_key(path) {
                own.insert(path.clone(), resource.clone());
                self.key_sources
                    .insert(format!("resources.{path}"), "derived");
            }
        }
        let provenance = self
            .provenance
            .as_object_mut()
            .expect("session provenance object")
            .entry("resources")
            .or_insert_with(|| json!({}));
        if let Some(target) = provenance.as_object_mut() {
            for (path, text) in texts {
                target.entry(path.clone()).or_insert_with(|| json!(text));
            }
        }
    }
}

/// The stored values that a run looked for and did not find, and that nothing states: neither the
/// source nor the state it ran with. Only the project can say what they hold.
pub(super) fn needed_session_keys(model: &SourceModel, output: &Value) -> Vec<String> {
    session_state::unstated_keys(model, &observed_absent_storage_reads(output))
}

/// The states of the project that supply one of the `<store>.<key>` in `keys`, in name order.
pub(super) fn states_supplying<'a>(inputs: Option<&'a Value>, keys: &[String]) -> Vec<&'a str> {
    let supplies = |state: &Value| {
        let material = crate::source_inputs::executable_state_material(state);
        state.get("generated").and_then(Value::as_bool) != Some(true)
            && keys.iter().any(|key| {
                key.split_once('.')
                    .and_then(|(store, key)| material?.get(store)?.get(key))
                    .is_some()
            })
    };
    let states = inputs.and_then(|inputs| inputs.get("states")?.as_object());
    let mut names: Vec<&str> = states
        .into_iter()
        .flatten()
        .filter(|(_, state)| supplies(state))
        .map(|(name, _)| name.as_str())
        .collect();
    names.sort_unstable();
    names
}

/// The evidence of a failure with the keys that the screen needs a session for.
pub(super) fn with_needed_session(
    evidence: Option<Value>,
    model: &SourceModel,
    output: &Value,
) -> Option<Value> {
    let keys = needed_session_keys(model, output);
    if keys.is_empty() {
        return evidence;
    }
    let mut evidence = evidence.unwrap_or_else(|| json!({}));
    if let Some(evidence) = evidence.as_object_mut() {
        evidence.insert("needsSession".into(), json!(keys));
    }
    Some(evidence)
}

/// The signed-in session the source proves by itself, or none when it proves no value.
fn derived_candidate(
    session: session_state::DerivedSession,
    resources: BTreeMap<String, Value>,
    resource_provenance: &BTreeMap<String, String>,
    unresolved_requests: &[String],
) -> Option<SessionExecutionCandidate> {
    let provenance = nested_derived_provenance(&session.provenance, resource_provenance);
    let mut execution = Map::new();
    for (field, values) in [
        ("storage", session.storage),
        ("sessionStorage", session.session_storage),
        ("cookies", session.cookies),
    ] {
        if !values.is_empty() {
            execution.insert(
                field.into(),
                Value::Object(values.into_iter().map(|(k, v)| (k, json!(v))).collect()),
            );
        }
    }
    if !resources.is_empty() {
        execution.insert(
            "resources".into(),
            Value::Object(resources.into_iter().collect()),
        );
    }
    if execution.is_empty() {
        return None;
    }
    let key_sources = execution_key_sources(&execution, "derived");
    Some(SessionExecutionCandidate {
        source: "derived",
        name: "mock:authenticated-session".into(),
        material: execution,
        provenance,
        unresolved_requests: unresolved_requests.to_vec(),
        runtime_observed_keys: Vec::new(),
        key_sources,
    })
}

/// Adds the stored values the first run looked for and did not find: to every session there
/// is, or as a session of their own.
fn add_observed_session(
    candidates: &mut Vec<SessionExecutionCandidate>,
    observed: &session_state::DerivedSession,
    unresolved_requests: &[String],
) {
    if candidates.is_empty() {
        let (material, provenance) = material_from_derived_session(observed);
        let key_sources = execution_key_sources(&material, "runtime-observed");
        candidates.push(SessionExecutionCandidate {
            source: "runtime-observed",
            name: "mock:authenticated-session".into(),
            material,
            provenance,
            unresolved_requests: unresolved_requests.to_vec(),
            runtime_observed_keys: derived_session_key_names(observed),
            key_sources,
        });
        return;
    }
    for candidate in candidates {
        let added = merge_observed_session_material(
            &mut candidate.material,
            &mut candidate.provenance,
            observed,
        );
        candidate
            .runtime_observed_keys
            .extend(added.iter().cloned());
        for key in added {
            candidate.key_sources.insert(key, "runtime-observed");
        }
    }
}
