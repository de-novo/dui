//! Owns the ways a preparation ends before an executed model is proven.

use serde_json::Value;

pub(super) enum Stop {
    /// The static expansion stays and is labelled with this reason.
    Fallback {
        reason: String,
        evidence: Option<Value>,
    },
    /// The command itself fails with this exit code and error.
    Failure((u8, Value)),
}

impl Stop {
    pub(super) fn fallback(reason: impl Into<String>) -> Self {
        Self::Fallback {
            reason: reason.into(),
            evidence: None,
        }
    }
}

impl From<(u8, Value)> for Stop {
    fn from(failure: (u8, Value)) -> Self {
        Self::Failure(failure)
    }
}
