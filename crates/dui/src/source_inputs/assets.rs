//! Owns the JSON files that inputs refer to by the hash of their content.

use super::problem::invalid;
use crate::failure;
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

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

pub(super) fn rewrite_declared_file_assets(
    project: &Path,
    inputs: &mut Value,
) -> Result<(), (u8, Value)> {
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

pub(super) fn attach_static_assets(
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

pub(super) fn input_file(project: &Path, raw: &str) -> Result<PathBuf, (u8, Value)> {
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

/// Build the product-defined first-visit state. Values come only from the state
/// contract itself (empty storage/query) or from a fallback/catalog value already present
/// in the extracted source model. Custom host globals deliberately receive no value.
pub(super) fn collect_static_asset_refs(value: &Value, refs: &mut BTreeMap<String, String>) {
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

#[cfg(test)]
mod tests {
    use crate::source_inputs::configured_with_root_and_oracle;
    use dui_core::source_model::SourceModel;
    use serde_json::{Value, json};

    #[test]
    fn file_backed_declared_state_uses_a_content_addressed_json_asset() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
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
}
