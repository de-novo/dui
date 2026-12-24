//! Owns how an unusable input is reported.

use crate::failure;
use serde_json::Value;

pub(super) fn invalid(reason: impl AsRef<str>) -> (u8, Value) {
    failure(2, &format!("invalid sourceInputs: {}", reason.as_ref()))
}
