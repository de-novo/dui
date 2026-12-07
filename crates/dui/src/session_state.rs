//! Generic authenticated-session evidence for browserless execution.
//!
//! This module extracts only source-visible facts: whether a screen is behind a declared
//! session gate, which standard storage keys a session implementation reads, and which
//! same-origin response bodies are constrained by types already present in the source model.
//! It never names or emulates a framework or auth library.

use dui_core::source_model::{ItemSchema, SlotKind, SourceModel, TypeRef};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct DerivedSession {
    pub storage: BTreeMap<String, String>,
    pub session_storage: BTreeMap<String, String>,
    pub provenance: BTreeMap<String, String>,
}

fn auth_vocabulary(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["auth", "session", "identity", "token", "credential"]
        .iter()
        .any(|word| lower.contains(word))
}

fn storage_key_reads(text: &str) -> Vec<(&'static str, String)> {
    let pattern = Regex::new(
        r#"(?:window\s*\.\s*)?(localStorage|sessionStorage)\s*\.\s*getItem\s*\(\s*["'`]([^"'`]+)["'`]"#,
    )
    .expect("storage key extraction pattern");
    pattern
        .captures_iter(text)
        .map(|capture| {
            (
                if &capture[1] == "localStorage" {
                    "localStorage"
                } else {
                    "sessionStorage"
                },
                capture[2].to_owned(),
            )
        })
        .collect()
}

/// Derive deterministic session storage values from standard Web storage reads in files that
/// the model records as project source. A file must also contain auth/session vocabulary;
/// otherwise storage used for preferences or caches is not treated as session material.
pub fn derive_storage_session(source_root: &Path, model: &SourceModel) -> Option<DerivedSession> {
    let mut derived = DerivedSession::default();
    for file in &model.files {
        if file.path.contains("node_modules/")
            || !(file.path.ends_with(".ts")
                || file.path.ends_with(".tsx")
                || file.path.ends_with(".js")
                || file.path.ends_with(".jsx")
                || file.path.ends_with(".mts")
                || file.path.ends_with(".cts"))
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(source_root.join(&file.path)) else {
            continue;
        };
        if !auth_vocabulary(&text) {
            continue;
        }
        for (storage, key) in storage_key_reads(&text) {
            if key.is_empty() || key.len() > 160 {
                continue;
            }
            let value = format!("mock session {key}");
            let target = if storage == "localStorage" {
                &mut derived.storage
            } else {
                &mut derived.session_storage
            };
            target.entry(key.clone()).or_insert(value);
            derived.provenance.insert(
                format!("{storage}.{key}"),
                format!("mock: storage key {key} read in {}", file.path),
            );
        }
    }
    (!derived.storage.is_empty() || !derived.session_storage.is_empty()).then_some(derived)
}

fn literal_truthy(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(value)) => *value,
        Some(Value::Null) | None => false,
        Some(Value::String(value)) => !value.is_empty() && value != "false",
        Some(_) => true,
    }
}

fn auth_requirement_key(key: &str) -> bool {
    let normalized = key
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    matches!(
        normalized.as_str(),
        "auth"
            | "authenticated"
            | "requireauth"
            | "requiresauth"
            | "requireauthentication"
            | "requiresauthentication"
    )
}

fn session_word(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["auth", "session", "identity", "token", "credential"]
        .iter()
        .any(|word| lower.contains(word))
}

fn scan_gate_node(node: &Value, hits: &mut Vec<String>, depth: usize) {
    if depth > 80 {
        return;
    }
    if let Some(object) = node.as_object() {
        if object.get("kind").and_then(Value::as_str) == Some("element")
            && let Some(props) = object.get("props").and_then(Value::as_object)
        {
            for (key, expression) in props {
                if auth_requirement_key(key) {
                    let truthy = match expression.get("kind").and_then(Value::as_str) {
                        Some("literal") => literal_truthy(expression.get("value")),
                        Some("slot") | Some("opaque") => true,
                        _ => false,
                    };
                    if truthy {
                        hits.push(format!("declared session requirement {key}"));
                    }
                }
            }
        }
        if object.get("kind").and_then(Value::as_str) == Some("branch")
            && let Some(condition) = object
                .get("condition")
                .or_else(|| object.get("on"))
                .and_then(Value::as_str)
            && session_word(condition)
        {
            hits.push("session branch condition".into());
        }
        for value in object.values() {
            scan_gate_node(value, hits, depth + 1);
        }
    } else if let Some(items) = node.as_array() {
        for value in items {
            scan_gate_node(value, hits, depth + 1);
        }
    }
}

fn range_contains(outer_start: u32, outer_end: u32, inner_start: u32, inner_end: u32) -> bool {
    outer_start <= inner_start && inner_end <= outer_end
}

fn component_gate_evidence(component: &dui_core::source_model::Component) -> Vec<String> {
    let mut hits = Vec::new();
    scan_gate_node(
        &serde_json::to_value(&component.root).unwrap_or_else(|_| json!({})),
        &mut hits,
        0,
    );
    for slot in &component.slots {
        if session_word(&slot.name) || slot.source.as_deref().is_some_and(session_word) {
            hits.push(format!("session state slot {}", slot.name));
        }
    }
    hits.sort();
    hits.dedup();
    hits
}

/// Return generic source evidence that this component's screen is controlled by a session gate.
/// The route element is often nested inside an application shell whose component source range
/// contains the route declaration, so exact layout-chain expansion is not required here.
pub fn screen_gate_evidence(model: &SourceModel, component_id: &str) -> Option<String> {
    let screen = model
        .screens
        .iter()
        .find(|screen| screen.component == component_id)?;
    let mut hits = Vec::new();
    for component in &model.components {
        let same_file_container = component.location.file == screen.location.file
            && range_contains(
                component.location.start,
                component.location.end,
                screen.location.start,
                screen.location.end,
            );
        let in_chain = component.id == component_id || screen.layout_chain.contains(&component.id);
        if !(same_file_container || in_chain) {
            continue;
        }
        hits.extend(component_gate_evidence(component));
    }
    hits.sort();
    hits.dedup();
    hits.first().cloned()
}

pub fn any_gate_evidence(model: &SourceModel) -> bool {
    model
        .components
        .iter()
        .any(|component| !component_gate_evidence(component).is_empty())
}

fn collect_opaque_texts(value: &Value, output: &mut Vec<String>, depth: usize) {
    if depth > 40 {
        return;
    }
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                output.push(text.to_owned());
            }
            for child in object.values() {
                collect_opaque_texts(child, output, depth + 1);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_opaque_texts(child, output, depth + 1);
            }
        }
        _ => {}
    }
}

fn type_name(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Boolean => "boolean".into(),
        TypeRef::String => "string".into(),
        TypeRef::Number => "number".into(),
        TypeRef::Enum { .. } => "enum".into(),
        TypeRef::Array { .. } => "array".into(),
        TypeRef::Object { schema } => schema.clone(),
        TypeRef::Node => "node".into(),
        TypeRef::Function => "function".into(),
        TypeRef::Unknown { text } => text.clone().unwrap_or_else(|| "unknown".into()),
    }
}

fn sample_type(
    ty: &TypeRef,
    schemas: &BTreeMap<String, &ItemSchema>,
    label: &str,
    index: usize,
    depth: usize,
) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    match ty {
        TypeRef::Boolean => Some(Value::Bool(index % 2 == 0)),
        TypeRef::String => Some(Value::String(format!("{label} {index}"))),
        TypeRef::Number => Some(Value::Number((index + 1).into())),
        TypeRef::Enum { values } => values
            .get(index % values.len().max(1))
            .cloned()
            .or_else(|| values.first().cloned()),
        TypeRef::Array { item } => Some(Value::Array(
            (0..3)
                .map(|row| sample_type(item, schemas, label, index + row + 1, depth + 1))
                .collect::<Option<Vec<_>>>()?,
        )),
        TypeRef::Object { schema } => {
            let schema = schemas.get(schema)?;
            let mut object = Map::new();
            for field in &schema.fields {
                if field.optional {
                    continue;
                }
                object.insert(
                    field.name.to_string(),
                    sample_type(
                        &field.ty,
                        schemas,
                        &format!("{label} {}", field.name),
                        index,
                        depth + 1,
                    )?,
                );
            }
            Some(Value::Object(object))
        }
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => None,
    }
}

/// Derive response bodies for same-origin literal fetches from the type of the slot whose own
/// source names the request. This intentionally covers simple typed fetch expressions first;
/// unresolved shapes remain pending in the worker rather than receiving invented data.
pub fn derive_response_mocks(
    model: &SourceModel,
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, String>,
    Vec<String>,
) {
    let schemas = model
        .item_schemas
        .iter()
        .map(|schema| (schema.id.clone(), schema))
        .collect::<BTreeMap<_, _>>();
    let fetch_path = Regex::new(r#"fetch\s*\(\s*["'](/[^"'#]+)["']"#)
        .expect("same-origin fetch extraction pattern");
    let mut resources = BTreeMap::<String, Value>::new();
    let mut provenance = BTreeMap::<String, String>::new();
    let mut unresolved = Vec::<String>::new();
    for component in &model.components {
        for slot in &component.slots {
            if !matches!(
                slot.kind,
                SlotKind::Query | SlotKind::External | SlotKind::Store | SlotKind::Local
            ) {
                continue;
            }
            let mut texts = slot.source.clone().into_iter().collect::<Vec<_>>();
            if let Some(initial) = &slot.initial {
                collect_opaque_texts(
                    &serde_json::to_value(initial).unwrap_or_else(|_| json!({})),
                    &mut texts,
                    0,
                );
            }
            let mut paths = Vec::<String>::new();
            for text in texts {
                for capture in fetch_path.captures_iter(&text) {
                    paths.push(capture[1].to_owned());
                }
            }
            paths.sort();
            paths.dedup();
            for path in paths {
                let Some(body) = sample_type(&slot.ty, &schemas, "mock", 0, 0) else {
                    unresolved.push(format!(
                        "{path}: response type is unresolved at {}:{}",
                        slot.location.file, slot.location.line
                    ));
                    continue;
                };
                let resource = json!({"body":body,"contentType":"application/json"});
                if let Some(existing) = resources.get(&path) {
                    if existing != &resource {
                        resources.remove(&path);
                        provenance.remove(&path);
                        unresolved.push(format!("{path}: conflicting response shapes"));
                        continue;
                    }
                } else {
                    resources.insert(path.clone(), resource);
                    provenance.insert(
                        path,
                        format!(
                            "mock: type {} at {}:{}",
                            type_name(&slot.ty),
                            slot.location.file,
                            slot.location.line
                        ),
                    );
                }
            }
        }
    }
    unresolved.sort();
    unresolved.dedup();
    (resources, provenance, unresolved)
}
