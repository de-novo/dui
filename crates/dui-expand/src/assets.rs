//! Project assets given as inputs and the references that resolve to them.

use crate::options::{ExpandError, InputExactness, error};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

fn hex_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
}

pub(crate) fn input_assets(
    root: &Map<String, Value>,
) -> Result<BTreeMap<String, Value>, ExpandError> {
    let mut out = BTreeMap::new();
    let Some(raw) = root.get("assets") else {
        return Ok(out);
    };
    let entries = raw
        .as_object()
        .ok_or_else(|| error("sourceInputs.assets must be an object"))?;
    for (sha256, entry) in entries {
        if !hex_sha256(sha256) {
            return Err(error(format!(
                "sourceInputs.assets key {sha256:?} is not a lowercase sha256 digest"
            )));
        }
        let entry = entry
            .as_object()
            .ok_or_else(|| error(format!("sourceInputs.assets.{sha256} must be an object")))?;
        if entry
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| value != sha256)
        {
            return Err(error(format!(
                "sourceInputs.assets.{sha256}.sha256 does not match its key"
            )));
        }
        if entry
            .get("encoding")
            .and_then(Value::as_str)
            .is_some_and(|encoding| encoding != "json")
        {
            return Err(error(format!(
                "sourceInputs.assets.{sha256}.encoding must be json"
            )));
        }
        let Some(value) = entry.get("value") else {
            return Err(error(format!(
                "sourceInputs.assets.{sha256} has no hydrated JSON value"
            )));
        };
        out.insert(sha256.clone(), value.clone());
    }
    Ok(out)
}

fn resolve_asset_refs(
    value: &Value,
    assets: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(Value, InputExactness), ExpandError> {
    if depth > 64 {
        return Err(error(
            "sourceInputs asset references exceed the depth bound",
        ));
    }
    match value {
        Value::Object(object) => {
            if let Some(reference) = object.get("$asset").and_then(Value::as_str) {
                if object.len() != 1 {
                    return Err(error(
                        "sourceInputs $asset references must not have sibling fields",
                    ));
                }
                let Some(value) = assets.get(reference) else {
                    return Err(error(format!(
                        "sourceInputs references missing static asset {reference}"
                    )));
                };
                let (value, _) = resolve_asset_refs(value, assets, depth + 1)?;
                return Ok((
                    value,
                    InputExactness {
                        exact: true,
                        ..InputExactness::default()
                    },
                ));
            }
            let mut out = Map::new();
            let mut exact_object = BTreeMap::new();
            for (key, value) in object {
                let (value, exactness) = resolve_asset_refs(value, assets, depth + 1)?;
                if exactness.present() {
                    exact_object.insert(key.clone(), exactness);
                }
                out.insert(key.clone(), value);
            }
            Ok((
                Value::Object(out),
                InputExactness {
                    exact: false,
                    object: exact_object,
                    array: Vec::new(),
                },
            ))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            let mut exact_array = Vec::with_capacity(items.len());
            for item in items {
                let (value, exactness) = resolve_asset_refs(item, assets, depth + 1)?;
                out.push(value);
                exact_array.push(exactness);
            }
            Ok((
                Value::Array(out),
                InputExactness {
                    exact: false,
                    object: BTreeMap::new(),
                    array: exact_array,
                },
            ))
        }
        _ => Ok((value.clone(), InputExactness::default())),
    }
}

pub(crate) type ResolvedAssetMap = (BTreeMap<String, Value>, BTreeMap<String, InputExactness>);

pub(crate) fn resolve_asset_map(
    values: BTreeMap<String, Value>,
    assets: &BTreeMap<String, Value>,
) -> Result<ResolvedAssetMap, ExpandError> {
    let mut resolved = BTreeMap::new();
    let mut exact = BTreeMap::new();
    for (key, value) in values {
        let (value, exactness) = resolve_asset_refs(&value, assets, 0)?;
        if exactness.present() {
            exact.insert(key.clone(), exactness);
        }
        resolved.insert(key, value);
    }
    Ok((resolved, exact))
}
