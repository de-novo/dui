//! Owns running statements and turning their failures into store errors.

use dui_core::storage::StoreError;

pub(crate) fn db_err(error: impl std::fmt::Display) -> StoreError {
    StoreError::Backend(error.to_string())
}
