//! The error a model check reports.

use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelError {
    /// JSON Pointer to the offending value.
    pub pointer: String,
    pub message: String,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pointer.is_empty() {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{}: {}", self.pointer, self.message)
        }
    }
}
