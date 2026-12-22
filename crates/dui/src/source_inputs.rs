//! Explicit runtime inputs for source-model cards. These values are reviewer-supplied
//! fixtures, not source facts: the frozen model stays unchanged and the archive stores the
//! inputs beside it for the viewer to pass through its renderer boundary.
use crate::{failure, session_state};
use dui_core::source_model::{Expr, SlotKind, SourceModel};
use dui_core::state_domain::FiniteDomain;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) const ARCHIVE_FILE: &str = "source-inputs.json";

fn invalid(reason: impl AsRef<str>) -> (u8, Value) {
    failure(2, &format!("invalid sourceInputs: {}", reason.as_ref()))
}

fn object<'a>(value: &'a Value, context: &str) -> Result<&'a Map<String, Value>, (u8, Value)> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{context} must be an object")))
}

fn reject_unknown(
    object: &Map<String, Value>,
    allowed: &[&str],
    context: &str,
) -> Result<(), (u8, Value)> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(format!("unknown field {context}.{key}")));
        }
    }
    Ok(())
}

fn normalized_environment(value: &Value, context: &str) -> Result<Value, (u8, Value)> {
    let environment = object(value, context)?;
    reject_unknown(
        environment,
        &[
            "language",
            "resources",
            "fontMinimums",
            "scrollbar",
            "safeArea",
        ],
        context,
    )?;
    if let Some(raw) = environment.get("safeArea") {
        dui_expand::safe_area_input(raw)
            .map_err(|problem| invalid(format!("{context}.safeArea {problem}")))?;
    }
    if let Some(language) = environment.get("language") {
        match language {
            Value::Null => {}
            Value::String(tag) if dui_expand::valid_bcp47_language_tag(tag) => {}
            _ => {
                return Err(invalid(format!(
                    "{context}.language must be a BCP 47 tag or null"
                )));
            }
        }
    }
    if let Some(raw_minimums) = environment.get("fontMinimums") {
        let minimums = object(raw_minimums, &format!("{context}.fontMinimums"))?;
        reject_unknown(
            minimums,
            &["hardPx", "logicalPx"],
            &format!("{context}.fontMinimums"),
        )?;
        for key in ["hardPx", "logicalPx"] {
            if !minimums
                .get(key)
                .and_then(Value::as_u64)
                .is_some_and(|value| u32::try_from(value).is_ok())
            {
                return Err(invalid(format!(
                    "{context}.fontMinimums.{key} must be a non-negative integer"
                )));
            }
        }
    }
    if let Some(raw_scrollbar) = environment.get("scrollbar") {
        let scrollbar = object(raw_scrollbar, &format!("{context}.scrollbar"))?;
        reject_unknown(
            scrollbar,
            &["type", "autoThickness", "thinThickness"],
            &format!("{context}.scrollbar"),
        )?;
        if !matches!(
            scrollbar.get("type").and_then(Value::as_str),
            Some("classic" | "overlay")
        ) {
            return Err(invalid(format!(
                "{context}.scrollbar.type must be classic or overlay"
            )));
        }
        for key in ["autoThickness", "thinThickness"] {
            if let Some(value) = scrollbar.get(key)
                && !value.as_f64().is_some_and(|number| number > 0.0)
            {
                return Err(invalid(format!(
                    "{context}.scrollbar.{key} must be a positive finite number"
                )));
            }
        }
    }
    if let Some(resources) = environment.get("resources") {
        let resources = object(resources, &format!("{context}.resources"))?;
        for (resource, availability) in resources {
            if resource.is_empty() {
                return Err(invalid(format!(
                    "{context}.resources has an empty resource key"
                )));
            }
            if !matches!(availability.as_str(), Some("loaded" | "failed" | "unknown")) {
                return Err(invalid(format!(
                    "{context}.resources.{resource} must be loaded, failed, or unknown"
                )));
            }
        }
    }
    Ok(value.clone())
}

fn normalized(value: &Value) -> Result<Value, (u8, Value)> {
    let root = object(value, "sourceInputs")?;
    reject_unknown(root, &["defaultState", "states", "assets"], "sourceInputs")?;
    let states_value = root
        .get("states")
        .ok_or_else(|| invalid("states is required"))?;
    let states_object = object(states_value, "sourceInputs.states")?;
    if states_object.is_empty() {
        return Err(invalid("states must name at least one state"));
    }
    let default_state = match root.get("defaultState") {
        None => None,
        Some(value) => {
            let state = value
                .as_str()
                .filter(|state| !state.is_empty())
                .ok_or_else(|| invalid("defaultState must be a non-empty string"))?;
            if !states_object.contains_key(state) {
                return Err(invalid(format!("defaultState {state} has no state entry")));
            }
            Some(state.to_owned())
        }
    };
    let mut states = Map::new();
    for (state, raw) in states_object {
        if state.is_empty() {
            return Err(invalid("state names must be non-empty"));
        }
        let entry = object(raw, &format!("sourceInputs.states.{state}"))?;
        reject_unknown(
            entry,
            &[
                "slots",
                "expressions",
                "provenance",
                "environment",
                "execution",
            ],
            &format!("sourceInputs.states.{state}"),
        )?;
        if !entry.contains_key("slots")
            && !entry.contains_key("expressions")
            && !entry.contains_key("provenance")
            && !entry.contains_key("environment")
        {
            return Err(invalid(format!(
                "state {state} must define slots, expressions, environment, or execution"
            )));
        }
        let mut clean = Map::new();
        for field in ["slots", "expressions"] {
            if let Some(raw_values) = entry.get(field) {
                let values = object(raw_values, &format!("sourceInputs.states.{state}.{field}"))?;
                for key in values.keys() {
                    if key.is_empty() {
                        return Err(invalid(format!("state {state} has an empty {field} key")));
                    }
                }
                clean.insert(field.into(), raw_values.clone());
            }
        }
        if let Some(raw_environment) = entry.get("environment") {
            clean.insert(
                "environment".into(),
                normalized_environment(
                    raw_environment,
                    &format!("sourceInputs.states.{state}.environment"),
                )?,
            );
        }
        if let Some(raw_execution) = entry.get("execution") {
            let execution = object(
                raw_execution,
                &format!("sourceInputs.states.{state}.execution"),
            )?;
            reject_unknown(
                execution,
                &["storage", "sessionStorage", "cookies", "resources"],
                &format!("sourceInputs.states.{state}.execution"),
            )?;
            for field in ["storage", "sessionStorage", "cookies"] {
                if let Some(values) = execution.get(field) {
                    let values = object(
                        values,
                        &format!("sourceInputs.states.{state}.execution.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() || !value.is_string() {
                            return Err(invalid(format!(
                                "state {state} execution {field}.{key} must be a string"
                            )));
                        }
                    }
                }
            }
            if let Some(resources) = execution.get("resources") {
                let resources = object(
                    resources,
                    &format!("sourceInputs.states.{state}.execution.resources"),
                )?;
                for (resource, response) in resources {
                    if resource.is_empty() {
                        return Err(invalid(format!(
                            "state {state} execution resources has an empty key"
                        )));
                    }
                    if response
                        .as_str()
                        .is_some_and(|kind| matches!(kind, "failed" | "unknown"))
                    {
                        continue;
                    }
                    let response = object(
                        response,
                        &format!("sourceInputs.states.{state}.execution.resources.{resource}"),
                    )?;
                    if response.get("body").is_none() {
                        return Err(invalid(format!(
                            "state {state} execution resource {resource} must declare a body"
                        )));
                    }
                }
            }
            clean.insert("execution".into(), raw_execution.clone());
        }
        if let Some(raw_provenance) = entry.get("provenance") {
            let provenance = object(
                raw_provenance,
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            reject_unknown(
                provenance,
                &["slots", "expressions", "execution"],
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            if let Some(execution) = provenance.get("execution") {
                let execution = object(
                    execution,
                    &format!("sourceInputs.states.{state}.provenance.execution"),
                )?;
                for (field, raw_values) in execution {
                    if !matches!(
                        field.as_str(),
                        "storage" | "sessionStorage" | "cookies" | "resources"
                    ) {
                        return Err(invalid(format!(
                            "state {state} provenance.execution has unknown field {field}"
                        )));
                    }
                    let values = object(
                        raw_values,
                        &format!("sourceInputs.states.{state}.provenance.execution.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() || value.as_str().is_none_or(str::is_empty) {
                            return Err(invalid(format!(
                                "state {state} execution provenance {field}.{key} must be a non-empty string"
                            )));
                        }
                    }
                }
            }
            for field in ["slots", "expressions"] {
                if let Some(raw_values) = provenance.get(field) {
                    let values = object(
                        raw_values,
                        &format!("sourceInputs.states.{state}.provenance.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() {
                            return Err(invalid(format!(
                                "state {state} has an empty provenance {field} key"
                            )));
                        }
                        if value.as_str().is_none_or(str::is_empty) {
                            return Err(invalid(format!(
                                "state {state} provenance {field}.{key} must be a non-empty string"
                            )));
                        }
                    }
                }
            }
            clean.insert("provenance".into(), raw_provenance.clone());
        }
        states.insert(state.clone(), Value::Object(clean));
    }
    let mut clean = Map::new();
    if let Some(state) = default_state {
        clean.insert("defaultState".into(), json!(state));
    }
    clean.insert("states".into(), Value::Object(states));
    if let Some(assets) = root.get("assets") {
        let assets = object(assets, "sourceInputs.assets")?;
        for key in assets.keys() {
            if key.len() != 64
                || !key
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
            {
                return Err(invalid(format!(
                    "asset key {key} is not a lowercase sha256 digest"
                )));
            }
        }
        clean.insert("assets".into(), Value::Object(assets.clone()));
    }
    Ok(Value::Object(clean))
}

fn valid_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
}

const MAX_STATIC_ASSET_BYTES: u64 = 16 * 1024 * 1024;
const MAX_STATIC_ASSET_TOTAL_BYTES: u64 = 32 * 1024 * 1024;

fn remember_json_asset(
    assets: &mut Map<String, Value>,
    root: &Path,
    relative: &str,
    declared_sha256: Option<&str>,
) -> Result<String, (u8, Value)> {
    let path = input_file(root, relative)?;
    let bytes = fs::read(&path).map_err(|e| invalid(format!("{relative}: {e}")))?;
    if bytes.is_empty() {
        return Err(invalid(format!(
            "{relative}: empty files are not JSON assets"
        )));
    }
    if bytes.len() as u64 > MAX_STATIC_ASSET_BYTES {
        return Err(invalid(format!(
            "{relative}: JSON asset exceeds the {} byte bound",
            MAX_STATIC_ASSET_BYTES
        )));
    }
    use sha2::{Digest, Sha256};
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    if declared_sha256.is_some_and(|declared| declared != sha256) {
        return Err(invalid(format!(
            "{relative}: file bytes no longer match the extracted sha256"
        )));
    }
    if assets.contains_key(&sha256) {
        return Ok(sha256);
    }
    let total = assets
        .values()
        .filter_map(|asset| asset.get("bytes").and_then(Value::as_u64))
        .sum::<u64>()
        + bytes.len() as u64;
    if total > MAX_STATIC_ASSET_TOTAL_BYTES {
        return Err(invalid(format!(
            "static JSON assets exceed the {} byte total bound",
            MAX_STATIC_ASSET_TOTAL_BYTES
        )));
    }
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| invalid(format!("{relative}: invalid JSON asset: {e}")))?;
    let canonical_root = root
        .canonicalize()
        .map_err(|e| failure(2, &format!("cannot resolve project: {e}")))?;
    let clean_relative = path
        .strip_prefix(&canonical_root)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace('\\', "/");
    assets.insert(
        sha256.clone(),
        json!({
            "path": clean_relative,
            "sha256": sha256,
            "bytes": bytes.len() as u64,
            "encoding": "json",
            "value": value,
        }),
    );
    Ok(sha256)
}

fn rewrite_file_refs(
    value: &Value,
    project: &Path,
    assets: &mut Map<String, Value>,
    depth: usize,
) -> Result<Value, (u8, Value)> {
    if depth > 32 {
        return Err(invalid("file-backed state values exceed the depth bound"));
    }
    match value {
        Value::Object(object) => {
            if object.contains_key("$file") {
                if object.len() != 1 {
                    return Err(invalid("$file values must not have sibling fields"));
                }
                let path = object
                    .get("$file")
                    .and_then(Value::as_str)
                    .filter(|path| !path.is_empty())
                    .ok_or_else(|| invalid("$file must be a non-empty project-relative path"))?;
                let sha256 = remember_json_asset(assets, project, path, None)?;
                return Ok(json!({"$asset":sha256}));
            }
            let mut out = Map::new();
            for (key, value) in object {
                out.insert(
                    key.clone(),
                    rewrite_file_refs(value, project, assets, depth + 1)?,
                );
            }
            Ok(Value::Object(out))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(rewrite_file_refs(item, project, assets, depth + 1)?);
            }
            Ok(Value::Array(out))
        }
        _ => Ok(value.clone()),
    }
}

fn contains_asset_ref(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            (object.len() == 1 && object.get("$asset").and_then(Value::as_str).is_some())
                || object.values().any(contains_asset_ref)
        }
        Value::Array(items) => items.iter().any(contains_asset_ref),
        _ => false,
    }
}

fn rewrite_declared_file_assets(project: &Path, inputs: &mut Value) -> Result<(), (u8, Value)> {
    let mut assets = inputs
        .get("assets")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    for (state_name, state) in states.iter_mut() {
        let Some(state) = state.as_object_mut() else {
            continue;
        };
        let mut referenced = Vec::new();
        for field in ["slots", "expressions"] {
            let Some(values) = state.get_mut(field).and_then(Value::as_object_mut) else {
                continue;
            };
            for (key, value) in values.iter_mut() {
                *value = rewrite_file_refs(value, project, &mut assets, 0)?;
                if contains_asset_ref(value) {
                    referenced.push((field, key.clone()));
                }
            }
        }
        for (field, key) in referenced {
            let provenance_values = state
                .entry("provenance")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| invalid(format!("state {state_name} provenance must be an object")))?
                .entry(field)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| {
                    invalid(format!(
                        "state {state_name} provenance.{field} must be an object"
                    ))
                })?;
            provenance_values
                .entry(key)
                .or_insert_with(|| json!("static-asset"));
        }
    }
    if !assets.is_empty() {
        inputs["assets"] = Value::Object(assets);
    }
    Ok(())
}

fn collect_static_asset_exprs(value: &Value, out: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("staticAsset")
                && let (Some(path), Some(sha256)) = (
                    object.get("path").and_then(Value::as_str),
                    object.get("sha256").and_then(Value::as_str),
                )
                && valid_sha256(sha256)
            {
                out.entry(sha256.to_owned())
                    .and_modify(|existing| {
                        if path < existing.as_str() {
                            *existing = path.to_owned();
                        }
                    })
                    .or_insert_with(|| path.to_owned());
            }
            for child in object.values() {
                collect_static_asset_exprs(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_static_asset_exprs(child, out);
            }
        }
        _ => {}
    }
}

fn attach_static_assets(
    source_root: &Path,
    model: &SourceModel,
    inputs: &mut Value,
) -> Result<(), (u8, Value)> {
    let model_json = serde_json::to_value(model).map_err(|e| failure(3, &e.to_string()))?;
    let mut referenced = BTreeMap::new();
    collect_static_asset_exprs(&model_json, &mut referenced);
    if referenced.is_empty() {
        return Ok(());
    }
    let mut assets = inputs
        .get("assets")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (sha256, path) in referenced {
        if !assets.contains_key(&sha256) {
            remember_json_asset(&mut assets, source_root, &path, Some(&sha256))?;
        }
    }
    if !assets.is_empty() {
        inputs["assets"] = Value::Object(assets);
    }
    Ok(())
}

/// Store source inputs beside a run archive. Large JSON asset payloads are externalized
/// under a content-addressed `assets/` directory; `source-inputs.json` retains only the
/// hash, project path, byte count, and sibling file name.
pub(crate) fn store_archive(path: &Path, inputs: &Value) -> Result<(), (u8, Value)> {
    let mut externalized = inputs.clone();
    if let Some(assets) = externalized
        .get_mut("assets")
        .and_then(Value::as_object_mut)
    {
        let dir = path
            .parent()
            .ok_or_else(|| failure(2, "source-inputs path has no parent"))?
            .join("assets");
        for (sha256, asset) in assets.iter_mut() {
            let Some(object) = asset.as_object_mut() else {
                continue;
            };
            let Some(value) = object.remove("value") else {
                continue;
            };
            fs::create_dir_all(&dir).map_err(|e| failure(2, &e.to_string()))?;
            let name = format!("{sha256}.json");
            let bytes = serde_json::to_vec(&value).map_err(|e| failure(3, &e.to_string()))?;
            fs::write(dir.join(&name), bytes).map_err(|e| failure(2, &e.to_string()))?;
            object.insert("file".into(), json!(format!("assets/{name}")));
        }
    }
    crate::analysis::store(path, &externalized)
}

/// Resolve the same state for CLI expansion and background viewer execution.
/// Only the implicit empty/default selection can run without an inputs archive.
pub(crate) fn selected_values(
    inputs: Option<&Value>,
    state: Option<&str>,
) -> Result<dui_expand::InputValues, String> {
    match (inputs, state) {
        (Some(inputs), _) => dui_expand::input_values(inputs, state).map_err(|e| e.to_string()),
        (None, None | Some("default")) => Ok(dui_expand::InputValues::default()),
        (None, Some(_)) => Err("the selected state requires sourceInputs".to_owned()),
    }
}

/// Hydrate externalized archive asset payloads before handing source inputs to the pure
/// expander. The hash remains the identity established when the adapter read the project;
/// expansion itself performs no file or clock access.
pub(crate) fn hydrate_archive_assets(path: &Path, inputs: &mut Value) -> Result<(), (u8, Value)> {
    let Some(assets) = inputs.get_mut("assets").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    let base = path
        .parent()
        .ok_or_else(|| failure(2, "source-inputs path has no parent"))?;
    for (sha256, asset) in assets.iter_mut() {
        let Some(object) = asset.as_object_mut() else {
            continue;
        };
        if object.contains_key("value") {
            continue;
        }
        let Some(file) = object.get("file").and_then(Value::as_str) else {
            return Err(invalid(format!(
                "asset {sha256} has neither an inline value nor an archive file"
            )));
        };
        if file.starts_with('/') || file.contains('\\') || file.split('/').any(|part| part == "..")
        {
            return Err(invalid(format!(
                "asset {sha256} file must stay inside the archive"
            )));
        }
        let bytes = fs::read(base.join(file)).map_err(|e| invalid(format!("{file}: {e}")))?;
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|e| invalid(format!("{file}: invalid JSON asset: {e}")))?;
        object.insert("value".into(), value);
    }
    Ok(())
}

fn collect_opaque(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                out.insert(text.to_owned());
            }
            for child in object.values() {
                collect_opaque(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_opaque(child, out);
            }
        }
        _ => {}
    }
}

fn validate_references(model: &SourceModel, inputs: &Value) -> Result<(), (u8, Value)> {
    let slots: BTreeSet<&str> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| slot.id.as_str()))
        .collect();
    let model_json = serde_json::to_value(model).map_err(|e| failure(3, &e.to_string()))?;
    let mut opaque = BTreeSet::new();
    collect_opaque(&model_json, &mut opaque);
    let mut unknown_slots = Vec::new();
    let mut unknown_expressions = Vec::new();
    for (state, entry) in inputs["states"]
        .as_object()
        .map(|states| states.iter().collect::<Vec<_>>())
        .unwrap_or_default()
    {
        for key in entry["slots"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|v| v.0)
        {
            if !slots.contains(key.as_str()) {
                unknown_slots.push(format!("{state}:{key}"));
            }
        }
        for key in entry["expressions"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|v| v.0)
        {
            if !opaque.contains(key.as_str()) {
                unknown_expressions.push(format!("{state}:{key}"));
            }
        }
    }
    if !unknown_slots.is_empty() {
        unknown_slots.sort();
        unknown_slots.truncate(8);
        return Err(invalid(format!(
            "slot keys do not exist in the extracted model: {}",
            unknown_slots.join(", ")
        )));
    }
    if !unknown_expressions.is_empty() {
        unknown_expressions.sort();
        unknown_expressions.truncate(8);
        return Err(invalid(format!(
            "expression keys do not exist as opaque source in the extracted model: {}",
            unknown_expressions.join(", ")
        )));
    }
    Ok(())
}

fn input_file(project: &Path, raw: &str) -> Result<PathBuf, (u8, Value)> {
    if raw.is_empty() || raw.starts_with('/') || raw.contains('\\') {
        return Err(invalid("file path must be relative to the project"));
    }
    let root = project
        .canonicalize()
        .map_err(|e| failure(2, &format!("cannot resolve project: {e}")))?;
    let path = root
        .join(raw)
        .canonicalize()
        .map_err(|e| invalid(format!("{raw}: {e}")))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(invalid("file path must stay inside the project"));
    }
    Ok(path)
}

fn location_label(location: &dui_core::source_model::Location) -> String {
    format!("{}:{}", location.file, location.line)
}

#[derive(Clone, Debug)]
struct MockInput {
    slot_id: String,
    component_id: String,
    component_name: String,
    slot_name: String,
    type_name: String,
    shape: Value,
    syntax_shape: Value,
    legacy_compiler_evidence: bool,
    location: dui_core::source_model::Location,
    first_visit: bool,
    environment_conditional_first_visit: bool,
    measurement: bool,
    measured_control: Option<FiniteDomain>,
}

fn expr_has_environment_fact(expr: &Expr) -> bool {
    fn json_has_environment(value: &Value) -> bool {
        match value {
            Value::Object(object) => {
                object.get("kind").and_then(Value::as_str) == Some("environment")
                    || object.values().any(json_has_environment)
            }
            Value::Array(items) => items.iter().any(json_has_environment),
            _ => false,
        }
    }
    serde_json::to_value(expr).is_ok_and(|value| json_has_environment(&value))
}

fn expr_statically_simple(expr: &Expr) -> bool {
    match expr {
        Expr::Literal { .. } | Expr::Undefined => true,
        Expr::Array { items } => items.iter().all(expr_statically_simple),
        Expr::Object { properties } => properties.values().all(expr_statically_simple),
        Expr::Slot { path, .. } => path.is_empty(),
        _ => false,
    }
}

fn shape_from_model_type(
    ty: &dui_core::source_model::TypeRef,
    schemas: &BTreeMap<String, &dui_core::source_model::ItemSchema>,
    depth: usize,
) -> Value {
    use dui_core::source_model::TypeRef as T;
    if depth > 6 {
        return json!({"kind":"unknown"});
    }
    match ty {
        T::Boolean => json!({"kind":"boolean"}),
        T::String => json!({"kind":"string"}),
        T::Number => json!({"kind":"number"}),
        T::Enum { values } => {
            json!({"kind":"union","members":values.iter().map(|value| json!({"kind":"literal","value":value})).collect::<Vec<_>>()})
        }
        T::Array { item } => {
            json!({"kind":"array","item":shape_from_model_type(item, schemas, depth + 1)})
        }
        T::Object { schema } => {
            let Some(item_schema) = schemas.get(schema) else {
                return json!({"kind":"unknown"});
            };
            let fields = item_schema
                .fields
                .iter()
                .map(|field| {
                    json!({
                        "name": field.name,
                        "optional": field.optional,
                        "shape": shape_from_model_type(&field.ty, schemas, depth + 1),
                    })
                })
                .collect::<Vec<_>>();
            json!({"kind":"object","fields":fields})
        }
        T::Node | T::Function | T::Unknown { .. } => json!({"kind":"unknown"}),
    }
}

fn json_component_refs(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if let Some(component) = object.get("component").and_then(Value::as_str) {
                out.insert(component.to_owned());
            }
            for child in object.values() {
                json_component_refs(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                json_component_refs(child, out);
            }
        }
        _ => {}
    }
}

/// Rank components by their distance from declared screens. Screen roots come first;
/// directly instantiated inputs (for example a screen's view child) come next. This keeps
/// the deterministic compiler budget focused on values that decide visible screen structure.
fn screen_component_depths(model: &SourceModel) -> BTreeMap<String, usize> {
    let mut depths = BTreeMap::new();
    let mut queue = Vec::new();
    for screen in &model.screens {
        if depths.insert(screen.component.clone(), 0usize).is_none() {
            queue.push(screen.component.clone());
        }
    }
    let by_id: BTreeMap<_, _> = model
        .components
        .iter()
        .map(|component| (component.id.clone(), component))
        .collect();
    let mut cursor = 0usize;
    while cursor < queue.len() && depths.len() < model.components.len() {
        let id = queue[cursor].clone();
        cursor += 1;
        let Some(depth) = depths.get(&id).copied() else {
            continue;
        };
        if depth >= 8 {
            continue;
        }
        let Some(component) = by_id.get(&id) else {
            continue;
        };
        let Ok(json) = serde_json::to_value(&component.root) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        json_component_refs(&json, &mut refs);
        for target in refs {
            if target != id && !depths.contains_key(&target) && by_id.contains_key(&target) {
                depths.insert(target.clone(), depth + 1);
                queue.push(target);
            }
        }
    }
    depths
}

/// Runtime-owned slots whose values can be controlled as input evidence. Props are
/// intentionally excluded: they are component API values normally bound by the parent;
/// runtime reads are external/query/route/store/context/local slots.
fn mock_candidates(model: &SourceModel, include_first_visit: bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for component in &model.components {
        for slot in &component.slots {
            let runtime_kind = matches!(
                slot.kind,
                SlotKind::External
                    | SlotKind::Query
                    | SlotKind::Route
                    | SlotKind::Store
                    | SlotKind::Context
                    | SlotKind::Local
            );
            if !runtime_kind
                || (!include_first_visit && slot.first_visit.is_some())
                || slot.name == "t"
                || slot.name == "locale"
                || slot.name.starts_with('$')
            {
                continue;
            }
            let runtime_read = slot.kind == SlotKind::Query
                || slot.kind == SlotKind::Route
                || slot.measurement.is_some()
                || slot
                    .initial
                    .as_ref()
                    .is_none_or(|initial| !expr_statically_simple(initial));
            if runtime_read {
                out.push((component.id.clone(), slot.id.clone()));
            }
        }
    }
    let depths = screen_component_depths(model);
    out.sort_by(|left, right| {
        depths
            .get(&left.0)
            .copied()
            .unwrap_or(999)
            .cmp(&depths.get(&right.0).copied().unwrap_or(999))
            .then(left.0.cmp(&right.0))
            .then(left.1.cmp(&right.1))
    });
    out.dedup();
    out
}

pub(crate) const TYPE_QUERY_BUDGET: usize = 384;

pub(crate) fn type_queries(model: &SourceModel) -> Vec<Value> {
    let slots: BTreeMap<&str, &dui_core::source_model::Slot> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| (slot.id.as_str(), slot)))
        .collect();
    let mut queries = Vec::new();
    for (_, slot_id) in mock_candidates(model, true) {
        if let Some(slot) = slots.get(slot_id.as_str()) {
            queries.push(json!({
                "id": slot.id,
                "name": slot.name,
                "slotKind": slot.kind,
                "file": slot.location.file,
                "start": slot.location.start,
                "end": slot.location.end,
                "anyKind": true,
            }));
        }
    }
    queries.truncate(TYPE_QUERY_BUDGET);
    queries
}

pub(crate) const SEMANTIC_TYPE_QUERY_BUDGET: usize = 1024;

/// Batched semantic-overlay queries. Runtime-input candidates come first so the legacy
/// input-mock coverage is preserved; every remaining slot, props included, fills the rest
/// of the bounded batch in deterministic model order.
pub(crate) fn semantic_type_queries(model: &SourceModel) -> Vec<Value> {
    let mut out = type_queries(model);
    let mut have: BTreeSet<String> = out
        .iter()
        .filter_map(|query| query.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect();
    for component in &model.components {
        for slot in &component.slots {
            if slot.name.starts_with('$') {
                continue;
            }
            if have.insert(slot.id.clone()) {
                out.push(json!({
                    "id": slot.id,
                    "name": slot.name,
                    "slotKind": slot.kind,
                    "file": slot.location.file,
                    "start": slot.location.start,
                    "end": slot.location.end,
                    "anyKind": true,
                }));
            }
        }
    }
    out.truncate(SEMANTIC_TYPE_QUERY_BUDGET);
    out
}

fn compiler_shapes(oracle: Option<&Value>) -> BTreeMap<String, (String, Value, bool, bool)> {
    let mut out = BTreeMap::new();
    if let Some(value) = oracle
        .and_then(|v| v.get("inputTypes"))
        .and_then(Value::as_array)
    {
        for row in value {
            let Some(id) = row.get("id").and_then(Value::as_str) else {
                continue;
            };
            let ty = row
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned();
            let shape = row
                .get("shape")
                .cloned()
                .unwrap_or_else(|| json!({"kind":"unknown"}));
            let checked = row.get("evidence").and_then(Value::as_str) != Some("unavailable");
            // The pre-overlay input oracle only matched identifier nodes. The semantic overlay
            // deliberately accepts other expression kinds, but states made representable only by
            // that richer evidence are lower priority than the existing review states.
            let legacy = row
                .get("targetIdentifier")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            out.insert(id.to_owned(), (ty, shape, checked, legacy));
        }
    }
    out
}

/// A checked type bounds a single slot. It does not establish a default,
/// the activation of a branch, or independence from any other slot.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompilerStateDomain<'a> {
    slot_id: &'a str,
    location: &'a dui_core::source_model::Location,
    compiler: &'a str,
    #[serde(rename = "type")]
    type_name: &'a str,
    values: FiniteDomain,
    evidence: &'static str,
}

pub(crate) fn compiler_state_domains<'a>(
    model: &'a SourceModel,
    oracle: Option<&'a Value>,
    source_root: &Path,
) -> Vec<CompilerStateDomain<'a>> {
    let Some(answer) = oracle.filter(|answer| answer["status"] == "ok") else {
        return Vec::new();
    };
    let Some(compiler) = answer["compiler"].as_str().filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    // Never resolve a repeated ID by whichever response happened to arrive last.
    let mut rows = BTreeMap::new();
    for row in answer["inputTypes"].as_array().into_iter().flatten() {
        if let Some(id) = row["id"].as_str() {
            rows.entry(id)
                .and_modify(|previous| *previous = None)
                .or_insert(Some(row));
        }
    }
    let mut domains = Vec::new();
    for slot in model.components.iter().flat_map(|c| &c.slots) {
        let Some(Some(row)) = rows.get(slot.id.as_str()) else {
            continue;
        };
        let loc = &slot.location;
        if row["evidence"] != "checked"
            || row["name"] != slot.name
            || row["slotKind"] != json!(slot.kind)
            || row["start"] != loc.start
            || row["end"] != loc.end
            || row["file"]
                != source_root
                    .join(&loc.file)
                    .to_string_lossy()
                    .replace('\\', "/")
        {
            continue;
        }
        let Some(type_name) = row["type"].as_str().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        if let Some(values) = FiniteDomain::from_shape(&row["shape"]) {
            domains.push(CompilerStateDomain {
                slot_id: &slot.id,
                location: loc,
                compiler,
                type_name,
                values,
                evidence: "compiler-candidate",
            });
        }
    }
    domains.sort_by_key(|domain| domain.slot_id);
    domains
}

fn mock_inputs(model: &SourceModel, oracle: Option<&Value>) -> Vec<MockInput> {
    let schemas: BTreeMap<String, &dui_core::source_model::ItemSchema> = model
        .item_schemas
        .iter()
        .map(|schema| (schema.id.clone(), schema))
        .collect();
    let compiler = compiler_shapes(oracle);
    let candidates: BTreeSet<String> = mock_candidates(model, true)
        .into_iter()
        .map(|(_, slot)| slot)
        .collect();
    let mut out = Vec::new();
    for component in &model.components {
        for slot in &component.slots {
            if !candidates.contains(&slot.id) {
                continue;
            }
            let syntax_shape = shape_from_model_type(&slot.ty, &schemas, 0);
            let fallback_type_name = match &slot.ty {
                dui_core::source_model::TypeRef::Unknown { text } => text.clone(),
                _ => None,
            }
            .unwrap_or_else(|| match slot.ty {
                dui_core::source_model::TypeRef::Boolean => "boolean".into(),
                dui_core::source_model::TypeRef::String => "string".into(),
                dui_core::source_model::TypeRef::Number => "number".into(),
                dui_core::source_model::TypeRef::Enum { .. } => "enum".into(),
                dui_core::source_model::TypeRef::Array { .. } => "array".into(),
                dui_core::source_model::TypeRef::Object { .. } => "object".into(),
                dui_core::source_model::TypeRef::Node => "node".into(),
                dui_core::source_model::TypeRef::Function => "function".into(),
                dui_core::source_model::TypeRef::Unknown { .. } => "unknown".into(),
            });
            let compiler_shape = compiler.get(&slot.id).filter(|(_, _, checked, _)| *checked);
            let legacy_compiler_evidence = compiler_shape
                .map(|(_, _, _, legacy)| *legacy)
                .unwrap_or(false);
            let (type_name, shape) = compiler_shape
                .map(|(ty, shape, _, _)| (ty.clone(), shape.clone()))
                .unwrap_or_else(|| (fallback_type_name, syntax_shape.clone()));
            out.push(MockInput {
                slot_id: slot.id.clone(),
                component_id: component.id.clone(),
                component_name: component.name.clone(),
                slot_name: slot.name.clone(),
                type_name,
                shape,
                syntax_shape,
                legacy_compiler_evidence,
                location: slot.location.clone(),
                first_visit: slot.first_visit.is_some(),
                environment_conditional_first_visit: slot
                    .first_visit
                    .as_ref()
                    .is_some_and(expr_has_environment_fact),
                measurement: slot.measurement.is_some(),
                measured_control: None,
            });
        }
    }
    let domains: BTreeMap<String, FiniteDomain> = out
        .iter()
        .filter(|input| input.measurement)
        .filter_map(|input| {
            FiniteDomain::from_shape(&input.shape).map(|domain| (input.slot_id.clone(), domain))
        })
        .collect();
    let model_slots: BTreeMap<&str, &dui_core::source_model::Slot> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| (slot.id.as_str(), slot)))
        .collect();
    for input in &mut out {
        if !input.measurement {
            continue;
        }
        let Some(domain) = domains.get(&input.slot_id).cloned() else {
            continue;
        };
        let depends_on_finite = model_slots
            .get(input.slot_id.as_str())
            .and_then(|slot| slot.measurement.as_ref())
            .is_some_and(|measurement| {
                measurement
                    .depends_on
                    .iter()
                    .any(|dependency| domains.contains_key(dependency))
            });
        input.measured_control = (!depends_on_finite).then_some(domain);
    }
    out.sort_by_key(|input| input.measured_control.is_none());
    out
}

fn representative_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Option<Value> {
    representative_value_budget(shape, name, depth, budget, None)
}

fn indexed_representative_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
    index: usize,
) -> Option<Value> {
    representative_value_budget(shape, name, depth, budget, Some(index))
}

fn representative_value_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
    item_index: Option<usize>,
) -> Option<Value> {
    if depth > 7 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "boolean" => Some(json!(item_index.is_none_or(|index| index % 2 == 1))),
        "number" => Some(json!(item_index.unwrap_or(1))),
        "string" => Some(json!(match item_index {
            Some(index) => format!("mock {name} {index}"),
            None => format!("mock {name}"),
        })),
        "array" => {
            representative_value_budget(shape.get("item")?, name, depth + 1, budget, item_index)
                .map(|item| json!([item]))
        }
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(value) = representative_value_budget(
                    field.get("shape")?,
                    field_name,
                    depth + 1,
                    budget,
                    item_index,
                ) {
                    object.insert(field_name.to_owned(), value);
                }
            }
            Some(Value::Object(object))
        }
        "union" => {
            let members = shape.get("members")?.as_array()?;
            if members.is_empty() {
                return None;
            }
            let Some(index) = item_index else {
                return members.iter().find_map(|member| {
                    representative_value_budget(member, name, depth + 1, budget, None)
                });
            };
            if members
                .iter()
                .all(|member| member.get("kind").and_then(Value::as_str) == Some("literal"))
            {
                return members[(index - 1) % members.len()].get("value").cloned();
            }
            let non_null = members
                .iter()
                .filter(|member| {
                    member.get("kind").and_then(Value::as_str) != Some("literal")
                        || !member.get("value").is_some_and(Value::is_null)
                })
                .collect::<Vec<_>>();
            let candidates = if non_null.is_empty() {
                members.iter().collect::<Vec<_>>()
            } else {
                non_null
            };
            if !candidates.is_empty() {
                for offset in 0..candidates.len() {
                    let member = candidates[(index - 1 + offset) % candidates.len()];
                    if let Some(value) =
                        representative_value_budget(member, name, depth + 1, budget, item_index)
                    {
                        return Some(value);
                    }
                }
            }
            members.iter().find_map(|member| {
                representative_value_budget(member, name, depth + 1, budget, item_index)
            })
        }
        _ => None,
    }
}

const MOCK_GENERATION_WORK_BUDGET: usize = 512;

fn shape_variants(shape: &Value, name: &str, depth: usize) -> Vec<(String, Value)> {
    let mut budget = MOCK_GENERATION_WORK_BUDGET;
    shape_variants_budget(shape, name, depth, &mut budget)
}

fn variant_label(value: &Value, fallback: &str) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) if text.len() <= 32 => text.replace(' ', "-"),
        Value::Array(items) if items.is_empty() => "empty".into(),
        Value::Array(items) if items.len() == 1 => "one".into(),
        Value::Array(_) => "many".into(),
        Value::Object(_) => "object".into(),
        _ => fallback.into(),
    }
}

fn shape_variants_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Vec<(String, Value)> {
    if depth > 7 || *budget == 0 {
        return Vec::new();
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str) {
        Some("literal") => shape
            .get("value")
            .cloned()
            .map(|value| vec![(variant_label(&value, "literal"), value)])
            .unwrap_or_default(),
        Some("boolean") => vec![("false".into(), json!(false)), ("true".into(), json!(true))],
        Some("number") => vec![("one".into(), json!(1))],
        Some("string") => vec![("value".into(), json!(format!("mock {name}")))],
        Some("array") => {
            let mut variants = vec![("empty".into(), json!([]))];
            if let Some(item) = representative_budget(
                shape.get("item").unwrap_or(&Value::Null),
                name,
                depth + 1,
                budget,
            ) {
                variants.push(("one".into(), json!([item])));
                let item_shape = shape.get("item").unwrap_or(&Value::Null);
                let mut many_budget = MOCK_GENERATION_WORK_BUDGET * 3;
                let many = (1..=3)
                    .map(|index| {
                        indexed_representative_budget(
                            item_shape,
                            name,
                            depth + 1,
                            &mut many_budget,
                            index,
                        )
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(items) = many {
                    variants.push(("many".into(), Value::Array(items)));
                }
            }
            variants
        }
        Some("object") => {
            let Some(fields) = shape.get("fields").and_then(Value::as_array) else {
                return Vec::new();
            };
            let mut per_field = Vec::new();
            for field in fields {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let variants = shape_variants_budget(
                    field.get("shape").unwrap_or(&Value::Null),
                    field_name,
                    depth + 1,
                    budget,
                );
                if !variants.is_empty() {
                    per_field.push((field_name.to_owned(), variants));
                }
            }
            if per_field.is_empty() {
                return Vec::new();
            }
            let mut base = Map::new();
            for (field_name, variants) in &per_field {
                if let Some((_, value)) = variants.first() {
                    base.insert(field_name.clone(), value.clone());
                }
            }
            let mut out = vec![("object".into(), Value::Object(base.clone()))];
            // One-at-a-time field alternates expose nullable, literal and Boolean decisions
            // without a cartesian explosion. This is the rule-based combination boundary.
            for (field_name, variants) in &per_field {
                for (variant, value) in variants.iter().skip(1).take(3) {
                    let mut next = base.clone();
                    next.insert(field_name.clone(), value.clone());
                    out.push((format!("{field_name}={variant}"), Value::Object(next)));
                }
            }
            out
        }
        Some("union") => {
            let mut variants = Vec::new();
            for member in shape
                .get("members")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                variants.extend(shape_variants_budget(member, name, depth + 1, budget));
            }
            let mut seen = BTreeSet::new();
            variants
                .into_iter()
                .filter(|(_, value)| seen.insert(serde_json::to_string(value).unwrap_or_default()))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn state_name(base: &str, used: &mut BTreeSet<String>, uniqueness_key: &str) -> String {
    let mut clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    while clean.contains("--") {
        clean = clean.replace("--", "-");
    }
    let clean = clean.trim_matches('-');
    let mut name = format!("mock:{clean}");
    if used.contains(&name) {
        use sha2::{Digest, Sha256};
        let digest = format!("{:x}", Sha256::digest(uniqueness_key.as_bytes()));
        name = format!("{name}-{}", &digest[..8]);
    }
    used.insert(name.clone());
    name
}

fn canonical_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Rank a candidate for the combined review state. Null, absent-like false values and empty
/// collections are lower than representative content; ties use canonical JSON so compiler
/// union ordering cannot affect the result.
fn representative_score(value: &Value) -> (u8, usize) {
    match value {
        Value::Null => (0, 0),
        Value::Bool(false) => (1, 0),
        Value::Bool(true) => (3, 0),
        Value::Number(_) => (3, 0),
        Value::String(text) if text.is_empty() => (1, 0),
        Value::String(text) => (3, text.len()),
        Value::Array(items) if items.is_empty() => (1, 0),
        Value::Array(items) => (3, items.len()),
        Value::Object(fields) => (3, fields.len()),
    }
}

fn better_representative(candidate: Value, current: Value) -> Value {
    let candidate_score = representative_score(&candidate);
    let current_score = representative_score(&current);
    if candidate_score > current_score
        || (candidate_score == current_score
            && canonical_json(&candidate) < canonical_json(&current))
    {
        candidate
    } else {
        current
    }
}

/// One representative value for combined screen review. Unlike the per-input variants this
/// deliberately chooses non-null, non-empty and true values at every object depth. Unknown,
/// function and node shapes still produce no value; dui does not invent them.
fn representative_state_value(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Option<Value> {
    if depth > 7 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "boolean" => Some(json!(true)),
        "number" => Some(json!(1)),
        "string" => Some(json!(format!("mock {name}"))),
        "array" => representative_state_value(shape.get("item")?, name, depth + 1, budget)
            .map(|item| json!([item])),
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(value) =
                    representative_state_value(field.get("shape")?, field_name, depth + 1, budget)
                {
                    object.insert(field_name.to_owned(), value);
                }
            }
            Some(Value::Object(object))
        }
        "union" => {
            let mut best: Option<Value> = None;
            for member in shape.get("members")?.as_array()? {
                if let Some(value) = representative_state_value(member, name, depth + 1, budget) {
                    best = Some(match best {
                        None => value,
                        Some(current) => better_representative(value, current),
                    });
                }
            }
            best
        }
        _ => None,
    }
}

fn combined_representative(shape: &Value, name: &str) -> Option<Value> {
    let mut budget = 512usize;
    representative_state_value(shape, name, 0, &mut budget)
}

/// Canonical deterministic mock for a compiler-proven structured value. The rules are the
/// closed representative rules used by combined review states: unions choose the best
/// non-null candidate with canonical-JSON ties, Booleans are `true`, numbers are `1`,
/// strings are field-name-based, arrays hold one representative item, objects fill every
/// representable field, and unknown, function or node shapes produce nothing.
pub(crate) fn canonical_representative_value(shape: &Value, name: &str) -> Option<Value> {
    combined_representative(shape, name)
}

fn reachable_components(model: &SourceModel, root: &str) -> BTreeSet<String> {
    let by_id: BTreeMap<_, _> = model
        .components
        .iter()
        .map(|component| (component.id.clone(), component))
        .collect();
    let mut seen = BTreeSet::new();
    let mut queue = vec![root.to_owned()];
    let mut cursor = 0usize;
    while cursor < queue.len() {
        let id = queue[cursor].clone();
        cursor += 1;
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(component) = by_id.get(&id) else {
            continue;
        };
        let Ok(json) = serde_json::to_value(&component.root) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        json_component_refs(&json, &mut refs);
        for target in refs {
            if !seen.contains(&target) {
                queue.push(target);
            }
        }
    }
    seen
}

/// Execution material a state supplies to the browserless worker. Slot and expression
/// values are expansion inputs; they are not runtime facts until execution also carries
/// storage, cookies, or deterministic resource answers.
pub(crate) fn executable_state_material(state: &Value) -> Option<&Map<String, Value>> {
    let execution = state.get("execution")?.as_object()?;
    ["storage", "sessionStorage", "cookies", "resources"]
        .iter()
        .any(|field| {
            execution
                .get(*field)
                .and_then(Value::as_object)
                .is_some_and(|values| !values.is_empty())
        })
        .then_some(execution)
}

fn opaque_expression_keys(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                out.insert(text.to_owned());
            }
            for child in object.values() {
                opaque_expression_keys(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                opaque_expression_keys(child, out);
            }
        }
        _ => {}
    }
}

fn reachable_input_keys(
    model: &SourceModel,
    component: &str,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let reachable = reachable_components(model, component);
    let mut slots = BTreeSet::new();
    let mut expressions = BTreeSet::new();
    for component in model
        .components
        .iter()
        .filter(|entry| reachable.contains(&entry.id))
    {
        for slot in &component.slots {
            slots.insert(slot.id.clone());
            if let Some(initial) = &slot.initial
                && let Ok(json) = serde_json::to_value(initial)
            {
                opaque_expression_keys(&json, &mut expressions);
            }
        }
        if let Ok(json) = serde_json::to_value(&component.root) {
            opaque_expression_keys(&json, &mut expressions);
        }
    }
    (slots, expressions)
}

/// The deterministic state set for one routed component: the expansion default first,
/// then every `mock:` state that can affect this route. Execution-bearing session states
/// can affect runtime navigation anywhere. Slot and expression mocks apply only when they
/// touch the route component's recursive instance closure, the same closure used to build
/// per-screen combined mock states.
pub(crate) fn deterministic_state_names_for_route(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
) -> Vec<String> {
    let Some(states) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
    else {
        return vec!["default".to_owned()];
    };
    let default = inputs
        .and_then(|inputs| inputs.get("defaultState"))
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let (slots, expressions) = reachable_input_keys(model, component);
    let mut mocks = states
        .keys()
        .filter(|name| name.starts_with("mock:") && name.as_str() != default.as_str())
        .cloned()
        .collect::<Vec<_>>();
    mocks.sort_by(|left, right| {
        let left_measured = states
            .get(left)
            .is_some_and(|entry| is_measured_control_state(left, entry));
        let right_measured = states
            .get(right)
            .is_some_and(|entry| is_measured_control_state(right, entry));
        right_measured.cmp(&left_measured).then(left.cmp(right))
    });
    let mut out = vec![default];
    for name in mocks {
        let Some(state) = states.get(&name) else {
            continue;
        };
        let touches_slots = state
            .get("slots")
            .and_then(Value::as_object)
            .is_some_and(|values| values.keys().any(|key| slots.contains(key)));
        let touches_expressions = state
            .get("expressions")
            .and_then(Value::as_object)
            .is_some_and(|values| values.keys().any(|key| expressions.contains(key)));
        if executable_state_material(state).is_some() || touches_slots || touches_expressions {
            out.push(name);
        }
    }
    out
}

pub(crate) const MAX_MEASURED_CONTROL_VARIANTS: usize = 128;
pub(crate) const BASE_MOCK_VARIANTS: usize = 768;
pub(crate) const MOCK_VARIANTS_PER_COMPONENT: usize = 16;
pub(crate) const HARD_MAX_MOCK_VARIANTS: usize = 1536;
pub(crate) const MAX_OMITTED_DIAGNOSTIC_ENTRIES: usize = 512;

#[derive(Clone, Copy, Debug)]
struct GeneratedVariantLimits {
    measured_controls: usize,
    base_mocks: usize,
    per_component_mocks: usize,
    hard_max_mocks: usize,
    max_omitted_diagnostics: usize,
}

impl GeneratedVariantLimits {
    const DEFAULT: Self = Self {
        measured_controls: MAX_MEASURED_CONTROL_VARIANTS,
        base_mocks: BASE_MOCK_VARIANTS,
        per_component_mocks: MOCK_VARIANTS_PER_COMPONENT,
        hard_max_mocks: HARD_MAX_MOCK_VARIANTS,
        max_omitted_diagnostics: MAX_OMITTED_DIAGNOSTIC_ENTRIES,
    };
}

#[derive(Clone, Debug)]
struct PendingVariant {
    component_id: String,
    component_name: String,
    slot_name: String,
    slot_id: String,
    variant: String,
    value: Value,
    provenance: String,
    category: &'static str,
    omission_reason: &'static str,
}

fn select_fair_variants(
    candidates: Vec<PendingVariant>,
    limit: usize,
) -> (Vec<PendingVariant>, Vec<PendingVariant>) {
    if candidates.len() <= limit {
        return (candidates, Vec::new());
    }
    if limit == 0 {
        return (Vec::new(), candidates);
    }
    let mut bucket_index: BTreeMap<String, usize> = BTreeMap::new();
    let mut buckets: Vec<Vec<usize>> = Vec::new();
    for (idx, item) in candidates.iter().enumerate() {
        let bucket = match bucket_index.get(&item.component_id).copied() {
            Some(existing) => existing,
            None => {
                let next = buckets.len();
                bucket_index.insert(item.component_id.clone(), next);
                buckets.push(Vec::new());
                next
            }
        };
        buckets[bucket].push(idx);
    }
    let mut cursors = vec![0usize; buckets.len()];
    let mut chosen = vec![false; candidates.len()];
    let mut taken = 0usize;
    while taken < limit {
        let mut progressed = false;
        for (bucket, indices) in buckets.iter().enumerate() {
            let cursor = cursors[bucket];
            if cursor < indices.len() {
                chosen[indices[cursor]] = true;
                cursors[bucket] = cursor + 1;
                taken += 1;
                progressed = true;
                if taken == limit {
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    let mut kept = Vec::with_capacity(taken);
    let mut omitted = Vec::with_capacity(candidates.len().saturating_sub(taken));
    for (idx, item) in candidates.into_iter().enumerate() {
        if chosen[idx] {
            kept.push(item);
        } else {
            omitted.push(item);
        }
    }
    (kept, omitted)
}

fn is_measured_control_state(name: &str, entry: &Value) -> bool {
    if !name.starts_with("mock:") || name.starts_with("mock:combined-") {
        return false;
    }
    let Some(slot_provenance) = entry
        .get("provenance")
        .and_then(Value::as_object)
        .and_then(|provenance| provenance.get("slots"))
        .and_then(Value::as_object)
    else {
        return false;
    };
    !slot_provenance.is_empty()
        && slot_provenance.values().all(|value| {
            value
                .as_str()
                .is_some_and(|text| text.starts_with("measured: "))
        })
}

#[cfg(test)]
pub(crate) fn ordered_state_names(inputs: &Value) -> Vec<String> {
    let Some(states) = inputs.get("states").and_then(Value::as_object) else {
        return Vec::new();
    };
    let default_state = inputs
        .get("defaultState")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let mut declared = Vec::new();
    let mut measured = Vec::new();
    let mut mocks = Vec::new();
    for (name, entry) in states {
        if !name.starts_with("mock:") {
            declared.push(name.clone());
        } else if is_measured_control_state(name, entry) {
            measured.push(name.clone());
        } else {
            mocks.push(name.clone());
        }
    }
    declared.sort_by(|left, right| {
        let rank = |name: &str| {
            if name == default_state {
                0u8
            } else if name == "default" {
                1u8
            } else {
                2u8
            }
        };
        rank(left).cmp(&rank(right)).then(left.cmp(right))
    });
    measured.sort();
    mocks.sort();
    declared.extend(measured);
    declared.extend(mocks);
    declared
}

/// Add deterministic type-derived mock states. They are separate explicit states: the
/// project default and the first-visit layer are never rewritten. `dui-expand` layers a
/// `mock:` state over the same default base so a mock cannot drop default structure.
fn add_mock_states(inputs: &mut Value, model: &SourceModel, oracle: Option<&Value>) {
    add_mock_states_with_limits(inputs, model, oracle, GeneratedVariantLimits::DEFAULT);
}

fn add_mock_states_with_limits(
    inputs: &mut Value,
    model: &SourceModel,
    oracle: Option<&Value>,
    limits: GeneratedVariantLimits,
) {
    let declared_default = inputs
        .get("defaultState")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut) else {
        return;
    };
    let declared_count = states.len();
    let mut used: BTreeSet<String> = states.keys().cloned().collect();
    let declared_default = declared_default.as_deref();
    let protected_slots: BTreeSet<String> = states
        .iter()
        .filter(|(name, _)| name.as_str() == "default" || declared_default == Some(name.as_str()))
        .filter_map(|(_, state)| state.get("slots").and_then(Value::as_object))
        .flat_map(|slots| slots.keys().cloned())
        .collect();
    let mut generated: Vec<(String, String, Value, String)> = Vec::new();
    let mut representatives: Vec<(String, String, Value, String)> = Vec::new();
    let mut measured_controls = Vec::new();
    // Inputs in the legacy 384-query budget, and inputs already representable from syntax,
    // are existing review evidence. Variants that only richer compiler coverage makes
    // representable are strictly lower priority and can never displace them under the cap.
    let legacy_type_query_slots: BTreeSet<String> = mock_candidates(model, true)
        .into_iter()
        .take(TYPE_QUERY_BUDGET)
        .map(|(_, slot)| slot)
        .collect();
    let mut measured_legacy: Vec<PendingVariant> = Vec::new();
    let mut measured_enriched: Vec<PendingVariant> = Vec::new();
    let mut legacy_variants: Vec<PendingVariant> = Vec::new();
    let mut enriched_variants: Vec<PendingVariant> = Vec::new();
    let mock_inputs = mock_inputs(model, oracle);
    for input in &mock_inputs {
        if protected_slots.contains(&input.slot_id) {
            continue;
        }
        if input.measurement && input.measured_control.is_none() {
            // Measured derivations follow their controlling finite input. They are not
            // independent reviewer choices, and numeric measurements themselves never gain
            // invented values.
            continue;
        }
        let provenance = if input.measurement {
            format!(
                "measured: type {} at {}:{}",
                input.type_name, input.location.file, input.location.line
            )
        } else {
            format!(
                "mock: type {} at {}:{}",
                input.type_name, input.location.file, input.location.line
            )
        };
        if let Some(value) = combined_representative(&input.shape, &input.slot_name) {
            representatives.push((
                input.component_id.clone(),
                input.slot_id.clone(),
                value,
                provenance.clone(),
            ));
        }
        if input.first_visit && !input.environment_conditional_first_visit {
            // A proven first client value remains authoritative for a first visit. It is still
            // available to combined review states, but no single-input mock pretends it is the
            // first-render value.
            continue;
        }
        let variants = if let Some(domain) = &input.measured_control {
            measured_controls.push((input, domain));
            domain
                .values()
                .iter()
                .map(|value| (variant_label(value, "value"), value.clone()))
                .collect::<Vec<_>>()
        } else {
            shape_variants(&input.shape, &input.slot_name, 0)
        };
        if variants.is_empty() {
            continue;
        }
        let legacy_query =
            legacy_type_query_slots.contains(&input.slot_id) && input.legacy_compiler_evidence;
        let syntax_values: BTreeSet<String> = if legacy_query {
            BTreeSet::new()
        } else {
            shape_variants(&input.syntax_shape, &input.slot_name, 0)
                .into_iter()
                .map(|(_, value)| canonical_json(&value))
                .collect()
        };
        for (variant, value) in variants {
            let is_legacy = legacy_query || syntax_values.contains(&canonical_json(&value));
            let is_measured = input.measured_control.is_some();
            let row = PendingVariant {
                component_id: input.component_id.clone(),
                component_name: input.component_name.clone(),
                slot_name: input.slot_name.clone(),
                slot_id: input.slot_id.clone(),
                variant,
                value,
                provenance: provenance.clone(),
                category: if is_measured {
                    "measured-control"
                } else if is_legacy {
                    "mock-legacy"
                } else {
                    "mock-enriched"
                },
                omission_reason: if is_measured {
                    "measured-control-budget-exceeded"
                } else {
                    "mock-budget-exceeded"
                },
            };
            if is_measured {
                if is_legacy {
                    measured_legacy.push(row);
                } else {
                    measured_enriched.push(row);
                }
            } else if is_legacy {
                legacy_variants.push(row);
            } else {
                enriched_variants.push(row);
            }
        }
    }
    let mock_component_count = legacy_variants
        .iter()
        .chain(enriched_variants.iter())
        .map(|item| item.component_id.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let hard_max_mocks = limits.hard_max_mocks.max(limits.base_mocks);
    let mock_budget = mock_component_count
        .saturating_mul(limits.per_component_mocks)
        .clamp(limits.base_mocks, hard_max_mocks);
    let measured_candidates: Vec<PendingVariant> = measured_legacy
        .into_iter()
        .chain(measured_enriched)
        .collect();
    let (kept_measured, omitted_measured) =
        select_fair_variants(measured_candidates, limits.measured_controls);
    let (kept_legacy_mocks, omitted_legacy_mocks) =
        select_fair_variants(legacy_variants, mock_budget);
    let remaining_mock_budget = mock_budget.saturating_sub(kept_legacy_mocks.len());
    let (kept_enriched_mocks, omitted_enriched_mocks) =
        select_fair_variants(enriched_variants, remaining_mock_budget);
    let kept_measured_count = kept_measured.len();
    let kept_mocks_count = kept_legacy_mocks.len() + kept_enriched_mocks.len();
    let omitted_measured_count = omitted_measured.len();
    let omitted_mocks_count = omitted_legacy_mocks.len() + omitted_enriched_mocks.len();
    for item in kept_measured
        .into_iter()
        .chain(kept_legacy_mocks)
        .chain(kept_enriched_mocks)
    {
        let base = format!(
            "{}.{}={}",
            item.component_name, item.slot_name, item.variant
        );
        let name = state_name(
            &base,
            &mut used,
            &format!("{}={}", item.slot_id, item.variant),
        );
        generated.push((name, item.slot_id, item.value, item.provenance));
    }
    let total_omitted = omitted_measured_count + omitted_mocks_count;
    let mut omitted_entries = Vec::new();
    if total_omitted > 0 {
        let mut omitted_used = used.clone();
        for item in omitted_measured
            .into_iter()
            .chain(omitted_legacy_mocks)
            .chain(omitted_enriched_mocks)
        {
            let base = format!(
                "{}.{}={}",
                item.component_name, item.slot_name, item.variant
            );
            let name = state_name(
                &base,
                &mut omitted_used,
                &format!("{}={}", item.slot_id, item.variant),
            );
            if omitted_entries.len() < limits.max_omitted_diagnostics {
                omitted_entries.push(json!({
                    "state": name,
                    "slot": item.slot_id,
                    "component": item.component_id,
                    "category": item.category,
                    "reason": item.omission_reason,
                }));
            }
        }
    }
    let mut first_slots = Map::new();
    let mut first_provenance = Map::new();
    let mut last_slots = Map::new();
    let mut last_provenance = Map::new();
    let mut by_slot: BTreeMap<String, Vec<(String, Value, String)>> = BTreeMap::new();
    for (state, slot, value, provenance) in generated {
        let mut entry = Map::new();
        entry.insert("slots".into(), json!({ slot.clone(): value.clone() }));
        entry.insert(
            "provenance".into(),
            json!({ "slots": { slot.clone(): provenance.clone() } }),
        );
        states.insert(state.clone(), Value::Object(entry));
        by_slot
            .entry(slot)
            .or_default()
            .push((state, value, provenance));
    }
    for (slot, rows) in &by_slot {
        if let Some((_, value, provenance)) = rows.first() {
            first_slots.insert(slot.clone(), value.clone());
            first_provenance.insert(slot.clone(), json!(provenance));
        }
        if let Some((_, value, provenance)) = rows.last() {
            last_slots.insert(slot.clone(), value.clone());
            last_provenance.insert(slot.clone(), json!(provenance));
        }
    }
    let mut reps_by_slot: BTreeMap<String, (String, Value, String)> = BTreeMap::new();
    for (component, slot, value, provenance) in representatives {
        reps_by_slot.insert(slot, (component, value, provenance));
    }
    if !measured_controls.is_empty() {
        let mut additions = Vec::new();
        for (input, domain) in &measured_controls {
            let Some(slot) = model
                .components
                .iter()
                .flat_map(|component| component.slots.iter())
                .find(|slot| slot.id == input.slot_id)
            else {
                continue;
            };
            let Some(expr) = slot
                .measurement
                .as_ref()
                .and_then(|measurement| measurement.first_render.as_ref())
            else {
                continue;
            };
            let Some(value) = partial_json(expr) else {
                continue;
            };
            if domain.contains(&value) {
                additions.push((
                    input.slot_id.clone(),
                    value,
                    format!(
                        "default state: first-render measured value proven from project source at {}",
                        location_label(&slot.location)
                    ),
                ));
            }
        }
        if !additions.is_empty()
            && let Some(default_state) = states.get_mut("default").and_then(Value::as_object_mut)
        {
            for (slot, value, provenance_text) in additions {
                if let Some(slots) = default_state
                    .entry("slots".to_owned())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                {
                    slots.entry(slot.clone()).or_insert(value);
                }
                if let Some(slot_provenance) = default_state
                    .entry("provenance".to_owned())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .and_then(|provenance| {
                        provenance
                            .entry("slots".to_owned())
                            .or_insert_with(|| json!({}))
                            .as_object_mut()
                    })
                {
                    slot_provenance
                        .entry(slot)
                        .or_insert_with(|| json!(provenance_text));
                }
            }
        }
    }
    for screen in &model.screens {
        let reachable = reachable_components(model, &screen.component);
        let mut screen_slots = Map::new();
        let mut screen_provenance = Map::new();
        for (slot, (component, value, provenance)) in &reps_by_slot {
            if reachable.contains(component) {
                screen_slots.insert(slot.clone(), value.clone());
                screen_provenance.insert(slot.clone(), json!(provenance));
            }
        }
        if screen_slots.is_empty() {
            continue;
        }
        let name = state_name(
            &format!("combined-{}", screen.name),
            &mut used,
            &format!("combined-screen:{}", screen.id),
        );
        states.insert(
            name,
            json!({
                "slots": screen_slots.clone(),
                "provenance": { "slots": screen_provenance.clone() },
            }),
        );
        for (input, domain) in &measured_controls {
            if !reachable.contains(&input.component_id) {
                continue;
            }
            for value in domain.values() {
                let mut variant_slots = screen_slots.clone();
                let mut variant_provenance = screen_provenance.clone();
                variant_slots.insert(input.slot_id.clone(), value.clone());
                variant_provenance.insert(
                    input.slot_id.clone(),
                    json!(format!(
                        "measured: type {} at {}:{}",
                        input.type_name, input.location.file, input.location.line
                    )),
                );
                let variant = variant_label(value, "value");
                let variant_name = state_name(
                    &format!(
                        "combined-{}-{}.{}-{}",
                        screen.name, input.component_name, input.slot_name, variant
                    ),
                    &mut used,
                    &format!(
                        "combined-screen:{}:{}={}",
                        screen.id, input.slot_id, variant
                    ),
                );
                states.insert(
                    variant_name,
                    json!({
                        "slots": variant_slots,
                        "provenance": { "slots": variant_provenance },
                    }),
                );
            }
        }
    }

    if !first_slots.is_empty() {
        for (name, slots, provenance) in [
            ("mock:combined-first", first_slots, first_provenance),
            ("mock:combined-last", last_slots, last_provenance),
        ] {
            let mut unique = name.to_owned();
            if used.contains(&unique) {
                unique = state_name(name, &mut used, name);
            } else {
                used.insert(unique.clone());
            }
            states.insert(
                unique,
                json!({
                    "slots": slots,
                    "provenance": { "slots": provenance },
                }),
            );
        }
    }

    if total_omitted > 0 {
        let total_kept = kept_measured_count + kept_mocks_count;
        let omitted_unlisted = total_omitted.saturating_sub(omitted_entries.len());
        let message = format!(
            "{total_omitted} generated state variant{} omitted due to bounded state budget ({total_kept}/{} kept)",
            if total_omitted == 1 { "" } else { "s" },
            total_kept + total_omitted
        );
        inputs["diagnostics"] = json!({
            "truncated": true,
            "code": "generated-state-budget-exceeded",
            "message": message,
            "budget": {
                "measuredControls": limits.measured_controls,
                "mocks": mock_budget,
                "baseMocks": limits.base_mocks,
                "perComponentMocks": limits.per_component_mocks,
                "hardMaxMocks": hard_max_mocks,
                "mockComponents": mock_component_count,
            },
            "counts": {
                "declared": declared_count,
                "measuredControlsKept": kept_measured_count,
                "measuredControlsOmitted": omitted_measured_count,
                "mocksKept": kept_mocks_count,
                "mocksOmitted": omitted_mocks_count,
                "generatedKept": total_kept,
                "generatedOmitted": total_omitted,
            },
            "omitted": omitted_entries,
            "omittedUnlistedCount": omitted_unlisted,
        });
    }
}

/// Convert the closed literal parts of a modeled catalog object. Opaque function entries
/// stay absent rather than becoming invented strings or executable values.
fn partial_json(expr: &Expr) -> Option<Value> {
    match expr {
        Expr::Literal { value } => Some(value.clone()),
        Expr::Array { items } => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(partial_json(item).unwrap_or(Value::Null));
            }
            Some(Value::Array(out))
        }
        Expr::Object { properties } => {
            let mut out = Map::new();
            for (key, value) in properties {
                if let Some(value) = partial_json(value) {
                    out.insert(key.clone(), value);
                }
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

fn catalog_value(initial: &Expr) -> Option<(String, Value)> {
    let Expr::Index { object, key } = initial else {
        return None;
    };
    let Expr::Object { properties } = object.as_ref() else {
        return None;
    };
    let Expr::Literal {
        value: Value::String(locale),
    } = key.as_ref()
    else {
        return None;
    };
    let catalog = properties.get(locale).and_then(partial_json)?;
    Some((locale.clone(), catalog))
}

fn opaque_texts<'a>(expr: &'a Expr, out: &mut BTreeSet<&'a str>) {
    match expr {
        Expr::Opaque { text, .. } => {
            out.insert(text);
        }
        Expr::Array { items } => {
            for item in items {
                opaque_texts(item, out);
            }
        }
        Expr::Object { properties } => {
            for value in properties.values() {
                opaque_texts(value, out);
            }
        }
        Expr::Index { object, key } | Expr::OptionalIndex { object, key } => {
            opaque_texts(object, out);
            opaque_texts(key, out);
        }
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_texts(condition, out);
            opaque_texts(consequent, out);
            opaque_texts(alternate, out);
        }
        Expr::Unary { value, .. } => opaque_texts(value, out),
        Expr::Binary { left, right, .. } => {
            opaque_texts(left, out);
            opaque_texts(right, out);
        }
        Expr::Record { base, fields } => {
            if let Some(base) = base {
                opaque_texts(base, out);
            }
            for value in fields.values() {
                opaque_texts(value, out);
            }
        }
        Expr::Project { source, body, .. } => {
            opaque_texts(source, out);
            opaque_texts(body, out);
        }
        Expr::Function { body, .. } => opaque_texts(body, out),
        Expr::Call { callee, arguments } => {
            opaque_texts(callee, out);
            for argument in arguments {
                opaque_texts(argument, out);
            }
        }
        Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                opaque_texts(argument, out);
            }
        }
        Expr::SelectRows { source, equals, .. } => {
            opaque_texts(source, out);
            opaque_texts(equals, out);
        }
        Expr::Entries { source } | Expr::MapPairs { source } => opaque_texts(source, out),
        _ => {}
    }
}

struct StateValueTarget<'a> {
    slots: &'a mut Map<String, Value>,
    expressions: &'a mut Map<String, Value>,
    slot_provenance: &'a mut Map<String, Value>,
    expression_provenance: &'a mut Map<String, Value>,
}

fn insert_state_value(
    target: &mut StateValueTarget<'_>,
    slot_id: Option<&str>,
    expression: Option<&str>,
    value: Value,
    provenance: String,
) {
    if let Some(id) = slot_id {
        target.slots.entry(id).or_insert_with(|| value.clone());
        target
            .slot_provenance
            .entry(id)
            .or_insert_with(|| provenance.clone().into());
    }
    if let Some(text) = expression {
        target
            .expressions
            .entry(text)
            .or_insert_with(|| value.clone());
        target
            .expression_provenance
            .entry(text)
            .or_insert_with(|| provenance.into());
    }
}

/// Build the product-defined first-visit state. Values come only from the state
/// contract itself (empty storage/query) or from a fallback/catalog value already present
/// in the extracted source model. Custom host globals deliberately receive no value.
fn collect_static_asset_refs(value: &Value, refs: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("staticAsset")
                && let (Some(path), Some(sha256)) = (
                    object.get("path").and_then(Value::as_str),
                    object.get("sha256").and_then(Value::as_str),
                )
            {
                refs.insert(sha256.to_owned(), path.to_owned());
            }
            for child in object.values() {
                collect_static_asset_refs(child, refs);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_static_asset_refs(child, refs);
            }
        }
        _ => {}
    }
}

fn first_visit_input_value(project: &Path, model: &SourceModel, expr: &Expr) -> Option<Value> {
    let encoded = serde_json::to_value(expr).ok()?;
    let mut refs = BTreeMap::new();
    collect_static_asset_refs(&encoded, &mut refs);
    let mut assets = BTreeMap::new();
    for (sha256, path) in refs {
        let bytes = fs::read(project.join(path)).ok()?;
        assets.insert(sha256, serde_json::from_slice(&bytes).ok()?);
    }
    dui_expand::evaluate_static_expression(model, expr, assets)
}

fn generated_default_state(project: &Path, model: &SourceModel) -> Option<Value> {
    let mut slots = Map::new();
    let mut expressions = Map::new();
    let mut slot_provenance = Map::new();
    let mut expression_provenance = Map::new();
    let mut target = StateValueTarget {
        slots: &mut slots,
        expressions: &mut expressions,
        slot_provenance: &mut slot_provenance,
        expression_provenance: &mut expression_provenance,
    };
    for component in &model.components {
        for slot in &component.slots {
            let at = location_label(&slot.location);
            if slot.kind == SlotKind::Query
                && matches!(slot.initial, Some(Expr::Literal { value: Value::Null }))
            {
                let key = slot.source.as_deref().unwrap_or(&slot.name);
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    Value::Null,
                    format!("default state: URL query empty → no {key:?} parameter at {at}"),
                );
            }
            if let Some(Expr::StaticAsset { sha256, path }) = &slot.initial {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    json!({"$asset":sha256}),
                    format!("static-asset: {path}"),
                );
            }
            if let Some(first_visit) = &slot.first_visit
                && let Some(value) = first_visit_input_value(project, model, first_visit)
            {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    value,
                    format!(
                        "default state: first client external-store snapshot proven from project source at {at}"
                    ),
                );
            }
            if slot.name == "locale"
                && slot.source.as_deref() == Some("useI18n()")
                && let Some(Expr::Literal {
                    value: Value::String(locale),
                }) = &slot.initial
            {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    Value::String(locale.clone()),
                    format!(
                        "default state: locale {locale:?} is the source-declared i18n fallback at {at}"
                    ),
                );
            }
            if slot.name == "t"
                && slot.source.as_deref() == Some("useI18n()")
                && let Some(initial) = &slot.initial
                && let Some((locale, catalog)) = catalog_value(initial)
            {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    catalog,
                    format!(
                        "default state: locale {locale:?} is the source-declared i18n fallback at {at}"
                    ),
                );
            }
            if let Some(initial) = &slot.initial {
                let mut texts = BTreeSet::new();
                opaque_texts(initial, &mut texts);
                for text in texts {
                    let trimmed = text.trim();
                    let (value, rule) = if trimmed == "location.search" {
                        (
                            Value::String(String::new()),
                            "URL query empty → location.search is empty".to_owned(),
                        )
                    } else if trimmed.starts_with("localStorage.getItem(")
                        || trimmed.starts_with("window.localStorage.getItem(")
                    {
                        (
                            Value::Null,
                            "localStorage empty → getItem is null".to_owned(),
                        )
                    } else if trimmed.starts_with("new URLSearchParams(location.search).get(") {
                        (
                            Value::Null,
                            "URL query empty → search parameter is null".to_owned(),
                        )
                    } else {
                        continue;
                    };
                    insert_state_value(
                        &mut target,
                        None,
                        Some(text),
                        value,
                        format!("default state: {rule} at {at}"),
                    );
                }
            }
        }
    }
    let mut state = Map::new();
    if !slots.is_empty() {
        state.insert("slots".into(), Value::Object(slots));
    }
    if !expressions.is_empty() {
        state.insert("expressions".into(), Value::Object(expressions));
    }
    let mut provenance = Map::new();
    if !slot_provenance.is_empty() {
        provenance.insert("slots".into(), Value::Object(slot_provenance));
    }
    if !expression_provenance.is_empty() {
        provenance.insert("expressions".into(), Value::Object(expression_provenance));
    }
    state.insert("provenance".into(), Value::Object(provenance));
    let mut states = Map::new();
    states.insert("default".into(), Value::Object(state));
    Some(json!({"defaultState":"default","states":states}))
}

fn merge_state_generated(generated: &mut Value, configured: &Value) {
    let Some(generated_states) = generated
        .get_mut("states")
        .and_then(Value::as_object_mut)
        .and_then(|states| states.get_mut("default"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(configured_state) = configured
        .get("states")
        .and_then(Value::as_object)
        .and_then(|states| states.get("default"))
        .and_then(Value::as_object)
    else {
        return;
    };
    for field in ["slots", "expressions"] {
        let Some(configured_values) = configured_state.get(field).and_then(Value::as_object) else {
            continue;
        };
        let generated_values = generated_states
            .entry(field)
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(generated_values) = generated_values.as_object_mut() else {
            continue;
        };
        let overridden = configured_values.keys().cloned().collect::<Vec<_>>();
        for (key, value) in configured_values {
            generated_values.insert(key.clone(), value.clone());
        }
        if let Some(provenance) = generated_states
            .get_mut("provenance")
            .and_then(Value::as_object_mut)
            .and_then(|p| p.get_mut(field))
            .and_then(Value::as_object_mut)
        {
            for key in overridden {
                provenance.remove(&key);
            }
        }
    }
}

fn with_generated_default(configured: Option<Value>, generated: Option<Value>) -> Option<Value> {
    let Some(mut generated) = generated else {
        return configured;
    };
    let Some(mut configured) = configured else {
        return Some(generated);
    };
    merge_state_generated(&mut generated, &configured);
    if let (Some(configured_states), Some(generated_states)) = (
        configured.get_mut("states").and_then(Value::as_object_mut),
        generated.get_mut("states").and_then(Value::as_object_mut),
    ) {
        for (name, state) in generated_states {
            if name == "default" {
                configured_states.insert(name.clone(), state.clone());
            } else {
                configured_states.entry(name).or_insert(state.clone());
            }
        }
    }
    if configured.get("defaultState").is_none() {
        configured["defaultState"] = json!("default");
    }
    Some(configured)
}

/// Read, normalize, and validate the project-supplied source renderer inputs for one
/// extraction. A malformed or unmatched input is a CLI error rather than a silent placeholder
/// because the value was explicit reviewer evidence.
fn add_authenticated_session_state(inputs: &mut Value, _source_root: &Path, model: &SourceModel) {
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

pub(crate) fn configured(
    project: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    configured_with_root(project, project, model)
}

/// Member-local fixture files may still use the app-relative identifiers from older maps.
pub(crate) fn configured_with_root(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    configured_with_root_and_oracle(project, source_root, model, None)
}

pub(crate) fn configured_with_root_and_oracle(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
    oracle: Option<&Value>,
) -> Result<Option<Value>, (u8, Value)> {
    let generated = generated_default_state(project, model);
    let manifest_path = project.join("dui.json");
    let Ok(manifest_bytes) = fs::read(&manifest_path) else {
        let mut merged = with_generated_default(None, generated);
        if let Some(inputs) = merged.as_mut() {
            add_mock_states(inputs, model, oracle);
            add_authenticated_session_state(inputs, source_root, model);
            attach_static_assets(source_root, model, inputs)?;
            validate_references(model, inputs)?;
        }
        return Ok(merged);
    };
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| failure(2, &format!("invalid dui.json: {e}")))?;
    let Some(configured) = manifest.get("sourceInputs") else {
        let mut merged = with_generated_default(None, generated);
        if let Some(inputs) = merged.as_mut() {
            add_mock_states(inputs, model, oracle);
            add_authenticated_session_state(inputs, source_root, model);
            attach_static_assets(source_root, model, inputs)?;
            validate_references(model, inputs)?;
        }
        return Ok(merged);
    };
    let raw = if let Some(file) = configured.as_str() {
        let path = input_file(project, file)?;
        serde_json::from_slice(&fs::read(&path).map_err(|e| failure(2, &e.to_string()))?)
            .map_err(|e| invalid(format!("{}: {e}", path.display())))?
    } else {
        configured.clone()
    };
    let mut normalized = normalized(&raw)?;
    rewrite_declared_file_assets(project, &mut normalized)?;
    if project != source_root
        && let Ok(member) = project.strip_prefix(source_root)
    {
        let ids: BTreeSet<&str> = model
            .components
            .iter()
            .flat_map(|c| c.slots.iter().map(|s| s.id.as_str()))
            .collect();
        for state in normalized["states"]
            .as_object_mut()
            .into_iter()
            .flat_map(|states| states.values_mut())
        {
            if let Some(slots) = state.get_mut("slots").and_then(Value::as_object_mut) {
                for old in slots
                    .keys()
                    .filter(|id| !ids.contains(id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let new = format!("{}/{}", member.display(), old);
                    if ids.contains(new.as_str()) {
                        if slots.contains_key(&new) {
                            return Err(invalid(format!("duplicate slot after qualifying {old}")));
                        }
                        if let Some(value) = slots.remove(&old) {
                            slots.insert(new, value);
                        }
                    }
                }
            }
        }
    }
    validate_references(model, &normalized)?;
    let mut merged = with_generated_default(Some(normalized), generated);
    if let Some(inputs) = merged.as_mut() {
        add_mock_states(inputs, model, oracle);
        add_authenticated_session_state(inputs, source_root, model);
        attach_static_assets(source_root, model, inputs)?;
        validate_references(model, inputs)?;
    }
    Ok(merged)
}

#[cfg(test)]
mod source_inputs_regression_test;

#[cfg(test)]
mod tests {
    use super::*;

    fn state_model() -> SourceModel {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"fixture","version":"1"},
            "files": [],
            "screens": [],
            "components": [
                {
                    "id":"src/app.tsx#Redirector",
                    "name":"Redirector",
                    "location":location,
                    "slots":[{
                        "id":"src/app.tsx#Redirector.mode",
                        "name":"mode",
                        "kind":"local",
                        "type":{"kind":"string"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"element",
                        "id":"src/app.tsx#Redirector@0",
                        "tag":"main",
                        "children":[{
                            "kind":"instance",
                            "id":"src/app.tsx#Redirector@0.0",
                            "component":"src/app.tsx#Child",
                            "props":{},
                            "location":location,
                        }],
                        "location":location,
                    }
                },
                {
                    "id":"src/app.tsx#Child",
                    "name":"Child",
                    "location":location,
                    "slots":[{
                        "id":"src/app.tsx#Child.count",
                        "name":"count",
                        "kind":"local",
                        "type":{"kind":"number"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"text",
                        "id":"src/app.tsx#Child@0",
                        "parts":[{"kind":"opaque","text":"child opaque"}],
                        "location":location,
                    }
                },
                {
                    "id":"src/other.tsx#Elsewhere",
                    "name":"Elsewhere",
                    "location":location,
                    "slots":[{
                        "id":"src/other.tsx#Elsewhere.mode",
                        "name":"mode",
                        "kind":"local",
                        "type":{"kind":"string"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"placeholder",
                        "id":"src/other.tsx#Elsewhere@0",
                        "reason":"fixture",
                        "location":location,
                    }
                }
            ],
            "diagnostics": []
        }))
        .expect("state model")
    }

    #[test]
    fn deterministic_route_states_include_only_applicable_mocks_after_default() {
        let model = state_model();
        let inputs = json!({
            "defaultState":"default",
            "states":{
                "default":{},
                "mock:session":{"execution":{"storage":{"session":"mock"}}},
                "mock:parent-slot":{"slots":{"src/app.tsx#Redirector.mode":"x"}},
                "mock:child-slot":{"slots":{"src/app.tsx#Child.count":1}},
                "mock:child-expression":{"expressions":{"child opaque":"x"}},
                "mock:elsewhere":{"slots":{"src/other.tsx#Elsewhere.mode":"x"}},
                "declared":{"slots":{"src/app.tsx#Redirector.mode":"x"}}
            }
        });
        assert_eq!(
            deterministic_state_names_for_route(Some(&inputs), &model, "src/app.tsx#Redirector"),
            [
                "default",
                "mock:child-expression",
                "mock:child-slot",
                "mock:parent-slot",
                "mock:session",
            ]
        );
        assert_eq!(
            deterministic_state_names_for_route(None, &model, "src/app.tsx#Redirector"),
            ["default"]
        );
    }

    #[test]
    fn type_shape_variants_cover_scalars_unions_arrays_and_object_alternates() {
        let nullable = json!({"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"string"}
        ]});
        let variants = shape_variants(&nullable, "session", 0);
        assert_eq!(
            variants,
            vec![
                ("null".to_owned(), Value::Null),
                ("value".to_owned(), json!("mock session")),
            ]
        );

        let list = json!({"kind":"array","item":{"kind":"string"}});
        let variants = shape_variants(&list, "screens", 0);
        assert_eq!(variants[0], ("empty".to_owned(), json!([])));
        assert_eq!(variants[1].1.as_array().map(Vec::len), Some(1));
        assert_eq!(variants[2].1.as_array().map(Vec::len), Some(3));

        let object = json!({"kind":"object","fields":[
            {"name":"error","shape":{"kind":"union","members":[{"kind":"literal","value":null},{"kind":"string"}]}},
            {"name":"enabled","shape":{"kind":"boolean"}}
        ]});
        let variants = shape_variants(&object, "bag", 0);
        assert!(variants.iter().any(|(name, _)| name == "object"));
        assert!(variants.iter().any(|(name, value)| {
            name == "error=value" && value["error"] == json!("mock error")
        }));
        assert!(
            variants
                .iter()
                .any(|(name, value)| { name == "enabled=true" && value["enabled"] == json!(true) })
        );
        assert!(shape_variants(&json!({"kind":"unknown"}), "opaque", 0).is_empty());
    }

    #[test]
    fn many_array_items_are_distinguishable_typed_and_deterministic() {
        let list = json!({"kind":"array","item":{"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"name","shape":{"kind":"string"}},
            {"name":"count","shape":{"kind":"number"}},
            {"name":"enabled","shape":{"kind":"boolean"}},
            {"name":"status","shape":{"kind":"union","members":[
                {"kind":"literal","value":"open"},
                {"kind":"literal","value":"closed"}
            ]}},
            {"name":"note","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},
                {"kind":"string"}
            ]}},
            {"name":"tags","shape":{"kind":"array","item":{"kind":"string"}}}
        ]}});
        let variants = shape_variants(&list, "organizations", 0);
        let one = variants
            .iter()
            .find(|(name, _)| name == "one")
            .expect("one variant")
            .1
            .as_array()
            .expect("one array");
        assert_eq!(one[0]["name"], json!("mock name"));
        assert_eq!(one[0]["count"], json!(1));
        assert_eq!(one[0]["note"], Value::Null);
        assert_eq!(one[0]["tags"], json!(["mock tags"]));

        let many = variants
            .iter()
            .find(|(name, _)| name == "many")
            .expect("many variant")
            .1
            .as_array()
            .expect("many array");
        assert_eq!(many.len(), 3);
        assert_eq!(
            many.iter()
                .map(|item| item["name"].clone())
                .collect::<Vec<_>>(),
            vec![
                json!("mock name 1"),
                json!("mock name 2"),
                json!("mock name 3")
            ]
        );
        let ids = many
            .iter()
            .map(|item| item["id"].as_str().expect("id").to_owned())
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), 3, "identifier-like strings must be unique");
        assert_eq!(
            many.iter()
                .map(|item| item["count"].clone())
                .collect::<Vec<_>>(),
            vec![json!(1), json!(2), json!(3)]
        );
        assert!(
            many.iter().all(|item| item["enabled"].is_boolean()),
            "booleans must remain valid boolean values"
        );
        assert_eq!(
            many.iter()
                .map(|item| item["status"].clone())
                .collect::<Vec<_>>(),
            vec![json!("open"), json!("closed"), json!("open")],
            "literal unions may cycle through their finite domain"
        );
        assert_eq!(
            many.iter()
                .map(|item| item["note"].clone())
                .collect::<Vec<_>>(),
            vec![
                json!("mock note 1"),
                json!("mock note 2"),
                json!("mock note 3")
            ],
            "mixed nullable unions prefer indexable non-null values"
        );
        assert_eq!(many[0]["tags"], json!(["mock tags 1"]));
        assert_eq!(many[1]["tags"], json!(["mock tags 2"]));
        assert_eq!(many[2]["tags"], json!(["mock tags 3"]));
        assert_ne!(many[0], many[1]);
        assert_ne!(many[1], many[2]);
        assert_eq!(shape_variants(&list, "organizations", 0), variants);
    }

    #[test]
    fn wide_array_items_keep_a_many_variant_within_the_work_bound() {
        let fields = (0..200)
            .map(|index| json!({"name":format!("field{index}"),"shape":{"kind":"string"}}))
            .collect::<Vec<_>>();
        let list = json!({"kind":"array","item":{"kind":"object","fields":fields}});
        let variants = shape_variants(&list, "rows", 0);
        let one = variants
            .iter()
            .find(|(name, _)| name == "one")
            .expect("one variant");
        assert_eq!(one.1[0]["field0"], json!("mock field0"));
        let many = variants
            .iter()
            .find(|(name, _)| name == "many")
            .expect("wide object arrays still have a many variant");
        assert_eq!(many.1[0]["field199"], json!("mock field199 1"));
        assert_eq!(many.1[2]["field199"], json!("mock field199 3"));
    }

    #[test]
    fn nested_array_many_variants_are_distinguishable() {
        let object = json!({"kind":"object","fields":[
            {"name":"tags","shape":{"kind":"array","item":{"kind":"string"}}}
        ]});
        let variants = shape_variants(&object, "bag", 0);
        let nested = variants
            .iter()
            .find(|(name, _)| name == "tags=many")
            .expect("nested many variant");
        assert_eq!(
            nested.1["tags"],
            json!(["mock tags 1", "mock tags 2", "mock tags 3"])
        );
    }

    #[test]
    fn compiler_candidates_require_unique_checked_evidence_at_the_mapped_slot() {
        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("App.tsx"),
            r#"
export default function Panel({locale, open}: {locale: "ko" | "en"; open: boolean}) {
  return <main lang={locale} hidden={!open} />;
}
"#,
        )
        .expect("source");
        let model = dui_lang_typescript::extract(dir.path(), Path::new("App.tsx")).expect("model");
        let mut queries = crate::tsx_map::semantic_queries(&model, dir.path());
        queries.retain(|q| matches!(q["name"].as_str(), Some("locale" | "open")));
        assert_eq!(queries.len(), 2);
        for row in &mut queries {
            row["evidence"] = json!("checked");
            if row["name"] == "locale" {
                row["type"] = json!("Locale");
                row["shape"] = json!({"kind":"union","members":[{"kind":"literal","value":"ko"},{"kind":"literal","value":"en"}]});
            } else {
                row["type"] = json!("boolean");
                row["shape"] = json!({"kind":"boolean"});
            }
        }
        let mut oracle = json!({"status":"ok","compiler":"7.0.0","inputTypes":queries});
        let project =
            |oracle: &Value| json!(compiler_state_domains(&model, Some(oracle), dir.path()));
        let domains = project(&oracle);
        assert_eq!(domains[0]["values"], json!(["en", "ko"]));
        assert_eq!(domains[0]["compiler"], "7.0.0");
        assert_eq!(domains[0]["type"], "Locale");
        assert_eq!(domains[0]["location"]["file"], "App.tsx");
        assert_eq!(domains[0]["evidence"], "compiler-candidate");
        assert_eq!(domains[1]["values"], json!([false, true]));
        assert_eq!(domains.as_array().expect("domains").len(), 2);
        oracle["inputTypes"]
            .as_array_mut()
            .expect("queries")
            .reverse();
        assert_eq!(domains, project(&oracle));
        assert!(compiler_state_domains(&model, None, dir.path()).is_empty());
        assert!(
            compiler_state_domains(&model, Some(&oracle), &dir.path().join("other")).is_empty()
        );
        for (key, bad) in [("status", json!("error")), ("compiler", Value::Null)] {
            let mut incomplete = oracle.clone();
            incomplete[key] = bad;
            assert_eq!(project(&incomplete), json!([]));
        }
        for (key, bad) in [
            ("evidence", json!("unavailable")),
            ("evidence", Value::Null),
            ("name", json!("other")),
            ("start", json!(999)),
            ("slotKind", json!("local")),
            ("type", Value::Null),
            ("shape", json!({"kind":"string"})),
        ] {
            let mut incomplete = oracle.clone();
            incomplete["inputTypes"][0][key] = bad;
            assert_eq!(
                project(&incomplete).as_array().expect("domains").len(),
                1,
                "{key}"
            );
        }
        let repeat = oracle["inputTypes"][0].clone();
        oracle["inputTypes"]
            .as_array_mut()
            .expect("queries")
            .push(repeat);
        assert_eq!(project(&oracle).as_array().expect("domains").len(), 1);
    }

    #[test]
    fn measured_hook_with_compiled_first_visit_keeps_compiler_type_query() {
        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("App.tsx"),
            r#"
import {useLayoutEffect,useState} from 'react';
type PanelWidth = 'wide'|'medium'|'narrow'|'mobile';
function usePanelWidth(): PanelWidth {
  const [width,setWidth]=useState<PanelWidth>('wide');
  useLayoutEffect(()=>{
    const observer=new ResizeObserver((entries)=>{
      const px=entries[0].contentRect.width;
      setWidth(px >= 1200 ? 'wide' : px >= 900 ? 'medium' : px >= 640 ? 'narrow' : 'mobile');
    });
    observer.observe(document.documentElement);
    return ()=>observer.disconnect();
  },[]);
  return width;
}
export default function Panel(){
  const width=usePanelWidth();
  return <main data-width={width} />
}
"#,
        )
        .expect("app");
        let model =
            dui_lang_typescript::extract(dir.path(), Path::new("App.tsx")).expect("extract");
        let panel = model
            .components
            .iter()
            .find(|component| component.name == "Panel")
            .expect("Panel");
        let panel_id = panel.id.clone();
        let width = panel
            .slots
            .iter()
            .find(|slot| slot.name == "width")
            .expect("width slot");
        let width_id = width.id.clone();
        let location = serde_json::to_value(&width.location).expect("location json");
        let initial = serde_json::to_string(width.initial.as_ref().expect("compiled initial"))
            .expect("initial json");
        assert!(initial.contains("\"kind\":\"call\""), "{initial}");
        assert!(initial.contains("\"kind\":\"function\""), "{initial}");
        assert!(initial.contains("\"value\":\"wide\""), "{initial}");
        assert!(!initial.contains("\"kind\":\"opaque\""), "{initial}");
        assert_eq!(
            width
                .measurement
                .as_ref()
                .and_then(|measurement| measurement.first_render.as_ref()),
            Some(&Expr::Literal {
                value: json!("wide")
            })
        );
        let mut raw = serde_json::to_value(&model).expect("model json");
        raw["screens"] = json!([{
            "id":"route:/",
            "name":"Panel",
            "route":"/",
            "component":panel_id,
            "origin":"syntax",
            "location":location.clone(),
        }]);
        let noise_slots = (0..384)
            .map(|index| {
                json!({
                    "id":format!("src/noise.tsx#Noise.flag{index}"),
                    "name":format!("flag{index}"),
                    "kind":"external",
                    "type":{"kind":"boolean"},
                    "origin":"syntax",
                    "location":location.clone(),
                })
            })
            .collect::<Vec<_>>();
        raw["components"]
            .as_array_mut()
            .expect("components")
            .insert(
                0,
                json!({
                    "id":"src/noise.tsx#Noise",
                    "name":"Noise",
                    "location":location.clone(),
                    "slots":noise_slots,
                    "root":{
                        "kind":"element",
                        "id":"src/noise.tsx#Noise@0",
                        "tag":"main",
                        "children":[],
                        "location":location.clone(),
                    },
                }),
            );
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        assert!(
            type_queries(&model)
                .iter()
                .any(|query| query["id"] == json!(width_id)),
            "a measured slot remains runtime-controlled even when its first visit compiles"
        );
        let oracle = json!({"inputTypes":[{
            "id":width_id.clone(),
            "type":"PanelWidth",
            "shape":{"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]}
        }]});
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let state = &inputs["states"]["mock:Panel.width-mobile"];
        assert_eq!(state["slots"][width_id.as_str()], json!("mobile"));
        assert!(
            state["provenance"]["slots"][width_id.as_str()]
                .as_str()
                .expect("provenance")
                .starts_with("measured: type PanelWidth at App.tsx:")
        );
        assert_eq!(
            inputs["states"]["default"]["slots"][width_id.as_str()],
            json!("wide")
        );
    }

    #[test]
    fn measured_finite_domains_generate_controls_defaults_and_combined_variants() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let location = json!({"file":"src/shell.tsx","line":10,"column":3,"start":100,"end":110});
        raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":location.clone()}]);
        let login = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .find(|component| component["id"] == json!("src/routes/login.tsx#LoginPage"))
            .expect("LoginPage");
        let slots = login["slots"].as_array_mut().expect("slots");
        let shell_px = "src/routes/login.tsx#LoginPage.shellPx";
        let width = "src/routes/login.tsx#LoginPage.width";
        let mobile = "src/routes/login.tsx#LoginPage.mobile";
        slots.extend([
            json!({
                "id": shell_px,
                "name": "shellPx",
                "kind": "external",
                "type": {"kind":"unknown"},
                "measurement": {"kind":"element","firstRender":{"kind":"literal","value":null}},
                "origin": "syntax",
                "location": location.clone(),
            }),
            json!({
                "id": width,
                "name": "width",
                "kind": "external",
                "type": {"kind":"unknown"},
                "initial": {"kind":"literal","value":"wide"},
                "measurement": {"kind":"element","dependsOn":[shell_px],"firstRender":{"kind":"literal","value":"wide"}},
                "origin": "syntax",
                "location": location.clone(),
            }),
            json!({
                "id": mobile,
                "name": "mobile",
                "kind": "external",
                "type": {"kind":"boolean"},
                "measurement": {"kind":"element","dependsOn":[width],"firstRender":{"kind":"literal","value":false}},
                "origin": "syntax",
                "location": location.clone(),
            }),
        ]);
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let oracle = json!({"inputTypes":[
            {"id":shell_px,"type":"number | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},{"kind":"number"}
            ]}},
            {"id":width,"type":"PanelWidth","shape":{"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]}},
            {"id":mobile,"type":"boolean","shape":{"kind":"boolean"}}
        ]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        for variant in ["medium", "mobile", "narrow", "wide"] {
            let name = format!("mock:LoginPage.width-{variant}");
            assert_eq!(
                states[name.as_str()]["slots"][width],
                json!(variant),
                "{name} must control the finite measured width"
            );
            assert!(
                states[name.as_str()]["provenance"]["slots"][width]
                    .as_str()
                    .expect("provenance")
                    .starts_with("measured: type PanelWidth at src/shell.tsx:10")
            );
        }
        assert!(
            states
                .keys()
                .all(|name| !name.starts_with("mock:LoginPage.shellPx-")),
            "numeric element measurements must not gain invented control values"
        );
        assert!(
            states
                .keys()
                .all(|name| !name.starts_with("mock:LoginPage.mobile-")),
            "derived finite measurements must follow their controlling width input"
        );
        assert_eq!(inputs["states"]["default"]["slots"][width], json!("wide"));
        assert!(
            inputs["states"]["default"]["provenance"]["slots"][width]
                .as_str()
                .expect("default provenance")
                .starts_with("default state: first-render measured value")
        );
        let combined = states
            .get("mock:combined-Login-LoginPage.width-mobile")
            .expect("combined measured mobile variant");
        assert_eq!(combined["slots"][width], json!("mobile"));
        assert!(
            combined["provenance"]["slots"][width]
                .as_str()
                .expect("combined provenance")
                .starts_with("measured: type PanelWidth")
        );
        let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            inputs, again,
            "measured input generation must be deterministic"
        );
    }

    #[test]
    fn proven_first_visit_snapshots_enter_only_the_default_layer() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let slot = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .flat_map(|component| component["slots"].as_array_mut().expect("slots").iter_mut())
            .find(|slot| slot["id"] == json!(slot_id))
            .expect("slot");
        slot["firstVisit"] = json!({"kind":"literal","value":false});
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root(dir.path(), dir.path(), &model)
            .expect("inputs")
            .expect("generated");
        assert_eq!(inputs["states"]["default"]["slots"][slot_id], json!(false));
        assert!(
            inputs["states"]["default"]["provenance"]["slots"][slot_id]
                .as_str()
                .expect("provenance")
                .starts_with("default state: first client external-store snapshot")
        );
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .all(|state| {
                    state == "default"
                        || !state.starts_with("mock:src/routes/login.tsx#LoginPage.session")
                })
        );
    }

    #[test]
    fn environment_conditional_first_visit_keeps_type_derived_mock_states() {
        let slot_id = "src/test.tsx#Page.ready";
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":[{
                "id":"src/test.tsx#Page",
                "name":"Page",
                "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                "slots":[{
                    "id":slot_id,
                    "name":"ready",
                    "kind":"external",
                    "type":{"kind":"unknown"},
                    "origin":"syntax",
                    "location":{"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1},
                    "firstVisit":{
                        "kind":"conditional",
                        "condition":{"kind":"binary","operator":"===","left":{"kind":"environment","fact":"resourceAvailability","resource":"script-url"},"right":{"kind":"literal","value":"failed"}},
                        "consequent":{"kind":"literal","value":false},
                        "alternate":{"kind":"opaque","text":"unproven load","reads":[]}
                    }
                }],
                "root":{"kind":"text","id":"src/test.tsx#Page@0","parts":[{"kind":"literal","value":"ready"}],"location":{"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3}}
            }]
        }))
        .expect("model");
        let oracle = json!({"inputTypes":[{
            "id":slot_id,
            "type":"boolean",
            "shape":{"kind":"boolean"}
        }]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .any(|state| state.starts_with("mock:Page.ready")),
            "an environment-selected first visit must not remove reviewer mock states"
        );
    }

    #[test]
    fn unproven_store_snapshots_keep_type_derived_mock_fallbacks() {
        let model: SourceModel = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let oracle = json!({"inputTypes":[{
            "id":slot_id,
            "type":"boolean",
            "shape":{"kind":"boolean"}
        }]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        assert_eq!(
            states["mock:LoginPage.session-false"]["slots"][slot_id],
            json!(false)
        );
        assert_eq!(
            states["mock:LoginPage.session-true"]["slots"][slot_id],
            json!(true)
        );
        assert!(
            states["mock:LoginPage.session-false"]["provenance"]["slots"][slot_id]
                .as_str()
                .expect("provenance")
                .starts_with("mock: type boolean at ")
        );
    }

    #[test]
    fn combined_screen_states_choose_nonempty_representatives_deterministically() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        raw["screens"] = json!([{"id":"route:/","name":"Login","route":"/","component":"src/routes/login.tsx#LoginPage","origin":"syntax","location":raw["components"][0]["location"]}]);
        let session = "src/routes/login.tsx#LoginPage.session";
        let site_key = "src/routes/login.tsx#LoginPage.siteKey";
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let oracle = json!({"inputTypes":[
            {"id":session,"type":"Session | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},
                {"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}
            ]}},
            {"id":site_key,"type":"string | null","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},{"kind":"string"}
            ]}}
        ]});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let state = inputs["states"]["mock:combined-Login"]
            .as_object()
            .expect("combined");
        assert_eq!(state["slots"][site_key], json!("mock siteKey"));
        assert_eq!(state["slots"][session]["email"], json!("mock email"));
        assert!(state["slots"][session].is_object());
        assert!(
            state["provenance"]["slots"][session]
                .as_str()
                .expect("provenance")
                .starts_with("mock: type Session | null")
        );
        let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        assert_eq!(inputs, again);
    }

    #[test]
    fn declared_and_default_values_are_not_overridden_by_generated_mocks() {
        let model: SourceModel = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let dir = tempfile::tempdir().expect("project");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        fs::write(
            dir.path().join("dui.json"),
            json!({
                "sourceInputs": {
                    "defaultState": "declared",
                    "states": {"declared": {"slots": {slot_id: {"email":"declared"}}}}
                }
            })
            .to_string(),
        )
        .expect("dui.json");
        let oracle = json!({"inputTypes":[{"id":slot_id,"type":"Session | null","shape":{"kind":"union","members":[{"kind":"literal","value":null},{"kind":"object","fields":[{"name":"email","shape":{"kind":"string"}}]}]}}]});
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        for (name, state) in inputs["states"].as_object().expect("states") {
            if name.starts_with("mock:") {
                assert!(
                    !state["slots"]
                        .as_object()
                        .is_some_and(|slots| slots.contains_key(slot_id)),
                    "{name} must not override declared input {slot_id}"
                );
            }
        }
    }

    #[test]
    fn normalization_rejects_typos_and_bad_default_states() {
        assert!(normalized(&json!({"states":{"populated":{"slots":{"a":1}}}})).is_ok());
        assert!(normalized(&json!({"states":{"populated":{"slot":{"a":1}}}})).is_err());
        assert!(
            normalized(&json!({"defaultState":"missing","states":{"populated":{"slots":{"a":1}}}}))
                .is_err()
        );
    }

    #[test]
    fn normalization_validates_safe_area_environment_facts() {
        let state = |safe_area: Value| {
            normalized(&json!({"states":{"populated":{"environment":{"safeArea":safe_area}}}}))
        };
        assert!(state(json!({"top":47,"right":0,"bottom":34,"left":0})).is_ok());
        assert!(state(json!({"top":-1,"right":0,"bottom":0,"left":0})).is_err());
        assert!(state(json!({"top":1})).is_err());
    }

    #[test]
    fn normalization_validates_scrollbar_environment_facts() {
        let valid = |scrollbar: Value| {
            normalized(&json!({"states":{"populated":{"environment":{"scrollbar":scrollbar}}}}))
        };
        assert!(valid(json!({"type":"overlay"})).is_ok());
        assert!(valid(json!({"type":"classic","autoThickness":15,"thinThickness":11})).is_ok());
        assert!(valid(json!({"type":"hidden"})).is_err());
        assert!(valid(json!({"autoThickness":15})).is_err());
        assert!(valid(json!({"type":"classic","autoThickness":0})).is_err());
        assert!(valid(json!({"type":"classic","thinThickness":"11"})).is_err());
        assert!(valid(json!({"type":"classic","platformThickness":15})).is_err());
    }
    #[test]
    fn file_backed_declared_state_uses_a_content_addressed_json_asset() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.bag";
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let dir = tempfile::tempdir().expect("project");
        std::fs::write(
            dir.path().join("sample.json"),
            r#"{"session":"ready","attempts":2}"#,
        )
        .expect("sample");
        std::fs::write(
            dir.path().join("dui.json"),
            json!({
                "sourceInputs":{
                    "states":{"populated":{"slots":{slot_id:{"$file":"sample.json"}}}}
                }
            })
            .to_string(),
        )
        .expect("dui.json");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        let value = inputs["states"]["populated"]["slots"][slot_id].clone();
        let sha = value["$asset"].as_str().expect("asset reference");
        assert_eq!(sha.len(), 64);
        assert_eq!(inputs["assets"][sha]["path"], json!("sample.json"));
        assert_eq!(inputs["assets"][sha]["value"]["session"], json!("ready"));
        assert_eq!(
            inputs["states"]["populated"]["provenance"]["slots"][slot_id],
            json!("static-asset")
        );
        let values = dui_expand::input_values(&inputs, Some("populated")).expect("expand inputs");
        assert_eq!(values.slots[slot_id]["attempts"], json!(2));
        let again = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        assert_eq!(inputs, again);
    }
    #[test]
    fn compiled_first_visit_pure_data_enters_only_the_default_layer() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let slot = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .flat_map(|component| component["slots"].as_array_mut().expect("slots").iter_mut())
            .find(|slot| slot["id"] == json!(slot_id))
            .expect("slot");
        slot["firstVisit"] = json!({
            "kind":"call",
            "callee":{
                "kind":"function",
                "parameters":[{"kind":"identifier","name":"raw"}],
                "body":{"kind":"object","properties":{
                    "total":{"kind":"index","object":{"kind":"binding","name":"raw"},"key":{"kind":"literal","value":"total"}}
                }}
            },
            "arguments":[{"kind":"literal","value":{"total":7}}]
        });
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root(dir.path(), dir.path(), &model)
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            inputs["states"]["default"]["slots"][slot_id],
            json!({"total":7.0})
        );
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .all(|name| name == "default" || !name.starts_with("mock:")),
            "compiled first-render data must not become a mock override"
        );
    }

    #[test]
    fn measured_controls_reserve_own_budget_and_preserve_multi_component_mocks() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        let mut components = Vec::new();
        let mut screens = Vec::new();
        let mut oracle_rows = Vec::new();

        // Measured finite-domain control (4 variants) like Obora's shell width.
        let width_slot = "src/shell.tsx#Shell.width";
        components.push(json!({
            "id": "src/shell.tsx#Shell",
            "name": "Shell",
            "location": location.clone(),
            "slots": [{
                "id": width_slot,
                "name": "width",
                "kind": "external",
                "type": {"kind":"unknown"},
                "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                "origin": "syntax",
                "location": location.clone(),
            }],
            "root": {
                "kind": "element",
                "id": "src/shell.tsx#Shell@0",
                "tag": "main",
                "children": [],
                "location": location.clone(),
            }
        }));
        screens.push(json!({
            "id": "route:/",
            "name": "Shell",
            "route": "/",
            "component": "src/shell.tsx#Shell",
            "origin": "syntax",
            "location": location.clone(),
        }));
        oracle_rows.push(json!({
            "id": width_slot,
            "type": "PanelWidth",
            "shape": {"kind":"union","members":[
                {"kind":"literal","value":"wide"},
                {"kind":"literal","value":"medium"},
                {"kind":"literal","value":"narrow"},
                {"kind":"literal","value":"mobile"}
            ]},
            "evidence": "checked",
            "targetIdentifier": true
        }));

        // 48 earlier components contributing 16 boolean-slot variants each (= 768 ordinary mocks).
        for comp_idx in 0..48usize {
            let comp_id = format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}");
            let slots = (0..8usize)
                .map(|slot_idx| {
                    json!({
                        "id": format!("{comp_id}.flag{slot_idx}"),
                        "name": format!("flag{slot_idx}"),
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    })
                })
                .collect::<Vec<_>>();
            components.push(json!({
                "id": comp_id,
                "name": format!("Comp{comp_idx:02}"),
                "location": location.clone(),
                "slots": slots,
                "root": {
                    "kind": "element",
                    "id": format!("src/c{comp_idx:02}.tsx#Comp{comp_idx:02}@0"),
                    "tag": "div",
                    "children": [],
                    "location": location.clone(),
                }
            }));
        }

        // Tail components matching the four ordinary mocks dropped on Obora in #668.
        components.push(json!({
            "id": "src/list.tsx#ListLines",
            "name": "ListLines",
            "location": location.clone(),
            "slots": [{
                "id": "src/list.tsx#ListLines.grouped",
                "name": "grouped",
                "kind": "external",
                "type": {"kind":"array","item":{"kind":"string"}},
                "origin": "syntax",
                "location": location.clone(),
            }],
            "root": {
                "kind": "element",
                "id": "src/list.tsx#ListLines@0",
                "tag": "ul",
                "children": [],
                "location": location.clone(),
            }
        }));
        components.push(json!({
            "id": "src/list.tsx#ListRow",
            "name": "ListRow",
            "location": location.clone(),
            "slots": [
                {
                    "id": "src/list.tsx#ListRow.isSelected",
                    "name": "isSelected",
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                },
                {
                    "id": "src/list.tsx#ListRow.key",
                    "name": "key",
                    "kind": "external",
                    "type": {"kind":"string"},
                    "origin": "syntax",
                    "location": location.clone(),
                }
            ],
            "root": {
                "kind": "element",
                "id": "src/list.tsx#ListRow@0",
                "tag": "li",
                "children": [],
                "location": location.clone(),
            }
        }));

        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": screens,
            "components": components,
            "diagnostics": []
        }))
        .expect("model");
        let oracle = json!({"inputTypes": oracle_rows});
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, Some(&oracle))
            .expect("inputs")
            .expect("generated");
        let states = inputs["states"].as_object().expect("states");
        for expected in [
            "mock:Shell.width-wide",
            "mock:Shell.width-medium",
            "mock:Shell.width-narrow",
            "mock:Shell.width-mobile",
            "mock:ListLines.grouped-many",
            "mock:ListRow.isSelected-true",
            "mock:ListRow.isSelected-false",
            "mock:ListRow.key-value",
        ] {
            assert!(
                states.contains_key(expected),
                "expected state {expected} to survive alongside measured controls"
            );
        }
        assert!(
            inputs.get("diagnostics").is_none(),
            "no truncation diagnostic should be emitted when all variants fit within budget"
        );
    }

    #[test]
    fn fair_budgeting_preserves_small_components_and_reports_truncation_diagnostics() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        // Giant component with 6 boolean slots (12 variants) followed by two small components
        // with 2 and 1 variants respectively (= 15 mock variants total), plus 3 measured controls.
        let giant_slots = (0..6usize)
            .map(|idx| {
                json!({
                    "id": format!("src/giant.tsx#Giant.flag{idx}"),
                    "name": format!("flag{idx}"),
                    "kind": "external",
                    "type": {"kind":"boolean"},
                    "origin": "syntax",
                    "location": location.clone(),
                })
            })
            .collect::<Vec<_>>();
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [],
            "components": [
                {
                    "id": "src/shell.tsx#Shell",
                    "name": "Shell",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/shell.tsx#Shell.mode",
                        "name": "mode",
                        "kind": "external",
                        "type": {"kind":"enum","values":["wide","narrow","mobile"]},
                        "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/shell.tsx#Shell@0","tag":"main","children":[],"location":location.clone()}
                },
                {
                    "id": "src/giant.tsx#Giant",
                    "name": "Giant",
                    "location": location.clone(),
                    "slots": giant_slots,
                    "root": {"kind":"element","id":"src/giant.tsx#Giant@0","tag":"div","children":[],"location":location.clone()}
                },
                {
                    "id": "src/row.tsx#ListRow",
                    "name": "ListRow",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/row.tsx#ListRow.isSelected",
                        "name": "isSelected",
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/row.tsx#ListRow@0","tag":"li","children":[],"location":location.clone()}
                },
                {
                    "id": "src/row.tsx#ListKey",
                    "name": "ListKey",
                    "location": location.clone(),
                    "slots": [{
                        "id": "src/row.tsx#ListKey.key",
                        "name": "key",
                        "kind": "external",
                        "type": {"kind":"string"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }],
                    "root": {"kind":"element","id":"src/row.tsx#ListKey@0","tag":"span","children":[],"location":location.clone()}
                }
            ],
            "diagnostics": []
        }))
        .expect("model");

        let tight_limits = GeneratedVariantLimits {
            measured_controls: 2,
            base_mocks: 8,
            per_component_mocks: 2,
            hard_max_mocks: 8,
            max_omitted_diagnostics: 5,
        };
        let mut inputs = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
        add_mock_states_with_limits(&mut inputs, &model, None, tight_limits);

        let states = inputs["states"].as_object().expect("states");
        // Small components keep all their variants via fair round-robin instead of being starved by Giant.
        for small in [
            "mock:ListRow.isSelected-false",
            "mock:ListRow.isSelected-true",
            "mock:ListKey.key-value",
        ] {
            assert!(
                states.contains_key(small),
                "small component variant {small} must not be starved by Giant"
            );
        }
        let diag = inputs["diagnostics"]
            .as_object()
            .expect("truncation diagnostics must be emitted");
        assert_eq!(diag["truncated"], json!(true));
        assert_eq!(diag["code"], json!("generated-state-budget-exceeded"));
        assert_eq!(diag["counts"]["declared"], json!(1));
        assert_eq!(diag["counts"]["measuredControlsKept"], json!(2));
        assert_eq!(diag["counts"]["measuredControlsOmitted"], json!(1));
        assert_eq!(diag["counts"]["mocksKept"], json!(8));
        assert_eq!(diag["counts"]["mocksOmitted"], json!(7));
        assert_eq!(diag["counts"]["generatedKept"], json!(10));
        assert_eq!(diag["counts"]["generatedOmitted"], json!(8));
        let omitted = diag["omitted"].as_array().expect("omitted list");
        assert_eq!(
            omitted.len(),
            5,
            "omitted list must respect max_omitted_diagnostics cap"
        );
        assert_eq!(diag["omittedUnlistedCount"], json!(3));
        assert_eq!(omitted[0]["category"], json!("measured-control"));
        assert_eq!(
            omitted[0]["reason"],
            json!("measured-control-budget-exceeded")
        );
        assert_eq!(omitted[1]["category"], json!("mock-legacy"));
        assert_eq!(omitted[1]["reason"], json!("mock-budget-exceeded"));
        for entry in omitted {
            let state_key = entry["state"].as_str().expect("omitted state key");
            assert!(
                !states.contains_key(state_key),
                "omitted state {state_key} must not also be emitted in states"
            );
        }

        // Repeat to confirm exact determinism of selection, omitted list, and JSON output.
        let mut again = json!({"defaultState":"default","states":{"default":{"provenance":{}}}});
        add_mock_states_with_limits(&mut again, &model, None, tight_limits);
        assert_eq!(inputs, again);
    }

    #[test]
    fn deterministic_ordering_places_declared_then_measured_then_mocks() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [{
                "id": "route:/",
                "name": "Home",
                "route": "/",
                "component": "src/app.tsx#Home",
                "origin": "syntax",
                "location": location.clone(),
            }],
            "components": [{
                "id": "src/app.tsx#Home",
                "name": "Home",
                "location": location.clone(),
                "slots": [
                    {
                        "id": "src/app.tsx#Home.alpha",
                        "name": "alpha",
                        "kind": "external",
                        "type": {"kind":"boolean"},
                        "origin": "syntax",
                        "location": location.clone(),
                    },
                    {
                        "id": "src/app.tsx#Home.zetaWidth",
                        "name": "zetaWidth",
                        "kind": "external",
                        "type": {"kind":"enum","values":["wide","mobile"]},
                        "measurement": {"kind":"element","firstRender":{"kind":"literal","value":"wide"}},
                        "origin": "syntax",
                        "location": location.clone(),
                    },
                    {
                        "id": "src/app.tsx#Home.declaredSlot",
                        "name": "declaredSlot",
                        "kind": "local",
                        "type": {"kind":"string"},
                        "origin": "syntax",
                        "location": location.clone(),
                    }
                ],
                "root": {"kind":"element","id":"src/app.tsx#Home@0","tag":"main","children":[],"location":location.clone()}
            }],
            "diagnostics": []
        }))
        .expect("model");

        let dir = tempfile::tempdir().expect("project");
        fs::write(
            dir.path().join("dui.json"),
            json!({
                "sourceInputs": {
                    "defaultState": "review",
                    "states": {
                        "review": {"slots": {"src/app.tsx#Home.declaredSlot": "reviewed"}},
                        "empty": {"slots": {"src/app.tsx#Home.declaredSlot": ""}}
                    }
                }
            })
            .to_string(),
        )
        .expect("dui.json");

        let first = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        let second = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            first, second,
            "generation must be deterministic across runs"
        );

        let ordered = ordered_state_names(&first);
        let declared_end = ordered
            .iter()
            .position(|name| name.starts_with("mock:"))
            .expect("mock states start");
        assert_eq!(&ordered[..declared_end], &["review", "default", "empty"]);

        let measured_positions: Vec<usize> =
            ["mock:Home.zetaWidth-mobile", "mock:Home.zetaWidth-wide"]
                .iter()
                .map(|name| {
                    ordered
                        .iter()
                        .position(|entry| entry == name)
                        .unwrap_or_else(|| panic!("missing measured state {name}: {ordered:?}"))
                })
                .collect();
        let mock_positions: Vec<usize> = ["mock:Home.alpha-false", "mock:Home.alpha-true"]
            .iter()
            .map(|name| {
                ordered
                    .iter()
                    .position(|entry| entry == name)
                    .unwrap_or_else(|| panic!("missing mock state {name}: {ordered:?}"))
            })
            .collect();
        assert!(
            measured_positions.iter().all(|m| *m >= declared_end),
            "measured controls must follow declared states: {ordered:?}"
        );
        assert!(
            measured_positions
                .iter()
                .all(|m| mock_positions.iter().all(|k| m < k)),
            "measured controls must precede ordinary mocks even when ordinary mock names sort earlier: {ordered:?}"
        );

        let route_order =
            deterministic_state_names_for_route(Some(&first), &model, "src/app.tsx#Home");
        let route_measured = route_order
            .iter()
            .position(|name| name == "mock:Home.zetaWidth-wide")
            .expect("route measured control");
        let route_mock = route_order
            .iter()
            .position(|name| name == "mock:Home.alpha-false")
            .expect("route ordinary mock");
        assert_eq!(route_order[0], "review");
        assert!(
            route_measured < route_mock,
            "route state ordering must place measured controls before ordinary mocks: {route_order:?}"
        );
    }

    #[test]
    fn hard_mock_cap_strictly_bounds_state_count_and_size_on_large_models() {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        // 120 components × 20 variants each = 2,400 mock variants -> strictly capped at HARD_MAX_MOCK_VARIANTS (1,536).
        let components = (0..120usize)
            .map(|comp_idx| {
                let comp_id = format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}");
                let slots = (0..10usize)
                    .map(|slot_idx| {
                        json!({
                            "id": format!("{comp_id}.flag{slot_idx}"),
                            "name": format!("flag{slot_idx}"),
                            "kind": "external",
                            "type": {"kind":"boolean"},
                            "origin": "syntax",
                            "location": location.clone(),
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "id": comp_id,
                    "name": format!("Comp{comp_idx:03}"),
                    "location": location.clone(),
                    "slots": slots,
                    "root": {
                        "kind": "element",
                        "id": format!("src/c{comp_idx:03}.tsx#Comp{comp_idx:03}@0"),
                        "tag": "div",
                        "children": [],
                        "location": location.clone(),
                    }
                })
            })
            .collect::<Vec<_>>();
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "fixture", "version": "1"},
            "files": [],
            "screens": [],
            "components": components,
            "diagnostics": []
        }))
        .expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root_and_oracle(dir.path(), dir.path(), &model, None)
            .expect("inputs")
            .expect("generated");
        let diag = inputs["diagnostics"].as_object().expect("diagnostics");
        assert_eq!(diag["truncated"], json!(true));
        assert_eq!(diag["budget"]["mocks"], json!(HARD_MAX_MOCK_VARIANTS));
        assert_eq!(diag["counts"]["mocksKept"], json!(HARD_MAX_MOCK_VARIANTS));
        assert_eq!(
            diag["counts"]["mocksOmitted"],
            json!(2400 - HARD_MAX_MOCK_VARIANTS)
        );
        assert_eq!(
            diag["omitted"].as_array().expect("omitted").len(),
            MAX_OMITTED_DIAGNOSTIC_ENTRIES
        );
        assert_eq!(
            diag["omittedUnlistedCount"],
            json!((2400 - HARD_MAX_MOCK_VARIANTS) - MAX_OMITTED_DIAGNOSTIC_ENTRIES)
        );
        // Every single one of the 120 components retains fair coverage (at least 12 variants each).
        let states = inputs["states"].as_object().expect("states");
        for comp_idx in 0..120usize {
            let prefix = format!("mock:Comp{comp_idx:03}.");
            let count = states.keys().filter(|k| k.starts_with(&prefix)).count();
            assert!(
                count >= 12,
                "component Comp{comp_idx:03} should retain fair mock coverage, got {count}"
            );
        }
    }
}
