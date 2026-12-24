//! Reads optional JSON files of a run.

use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn read_optional_json(path: &Path) -> Option<Value> {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}
