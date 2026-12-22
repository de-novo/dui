//! Owns what a capture manifest says about the target it names.

use serde_json::Value;
use std::{fs, path::Path};

pub(crate) fn manifest_has_explicit_target(spec_path: &Path) -> bool {
    let Ok(raw) = fs::read(spec_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_slice::<Value>(&raw) else {
        return false;
    };
    val["path"].as_str().is_some_and(|s| !s.is_empty())
        || val["host"].as_str().is_some_and(|s| !s.is_empty())
}
