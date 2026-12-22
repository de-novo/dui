//! Owns storing inputs beside a run and reading them back.

use super::problem::invalid;
use crate::failure;
use serde_json::{Value, json};
use std::{fs, path::Path};

pub(crate) const ARCHIVE_FILE: &str = "source-inputs.json";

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
