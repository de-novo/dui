//! Owns reading plain values out of executor evidence and recording new evidence in it.

use serde_json::Value;
use std::path::Path;

pub(super) fn json_u64(value: Option<&Value>) -> u64 {
    value.and_then(Value::as_u64).unwrap_or_default()
}

pub(super) fn project_relative_evidence_path(path: &str, project_root: &Path) -> Option<String> {
    let input = Path::new(path);
    let full = input.canonicalize().unwrap_or_else(|_| input.to_path_buf());
    let root = project_root
        .canonicalize()
        .unwrap_or_else(|_| project_root.to_path_buf());
    full.strip_prefix(root)
        .ok()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .filter(|path| !path.is_empty())
}

pub(super) fn numeric_u32(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

/// Stores evidence in the output and in its metrics, which outlive the output.
pub(super) fn record_evidence(output: &mut Value, name: &str, evidence: Value) {
    output[name] = evidence.clone();
    if let Some(metrics) = output.get_mut("metrics").and_then(Value::as_object_mut) {
        metrics.insert(name.into(), evidence);
    }
}
