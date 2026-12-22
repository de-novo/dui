//! The stylesheet that proves a container.

use serde::{Deserialize, Serialize};

/// Exact byte-concatenation evidence for one retained stylesheet. `stylesheet` is a
/// constituent artifact; `artifact` is the combined artifact whose exact bytes contain it.
/// This is build-output provenance only: it does not itself say the combined artifact applies.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StylesheetContainerProof {
    /// Project-relative retained constituent stylesheet.
    pub stylesheet: String,
    /// Lowercase hex SHA-256 of the exact constituent bytes.
    pub stylesheet_sha256: String,
    /// Project-relative combined artifact containing the constituent.
    pub artifact: String,
    /// Lowercase hex SHA-256 of the exact combined artifact bytes.
    pub artifact_sha256: String,
}
