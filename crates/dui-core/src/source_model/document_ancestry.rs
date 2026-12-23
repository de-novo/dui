//! The proof of the elements around a screen's root in its document.

use serde::{Deserialize, Serialize};

/// The identity mechanism behind document-ancestry evidence. Version 1 accepts only an
/// explicit element mapping emitted with the build; matching ids, text or subtree shape are
/// not identity evidence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentAncestryIdentity {
    BuildElementMapping,
}

/// One proof-critical build input bound into document-ancestry evidence.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryBuildInput {
    /// Project-relative path with `/` separators.
    pub path: String,
    /// Lowercase hex SHA-256 of the exact bytes the build used or emitted.
    pub sha256: String,
}

/// Build inputs and outputs bound into one document-ancestry proof.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryBuild {
    /// Lowercase hex SHA-256 of the exact build identifier bytes. The shell that stages the
    /// evidence verifies them before the proof enters the model.
    pub id_sha256: String,
    /// Lowercase hex SHA-256 of the archived element-mapping artifact bytes.
    pub mapping_sha256: String,
    /// Proof-critical build inputs, sorted by path. A shell may require this set to be the
    /// complete extraction input set when the proof is first staged.
    pub inputs: Vec<DocumentAncestryBuildInput>,
}

/// One endpoint of a proven document edge. `element` is the source element id resolved
/// from build element mapping; `document` is the element's occurrence-specific XPath in
/// the emitted initial document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryEndpoint {
    pub element: String,
    pub document: String,
}

/// Occurrence-specific proof that `parent` is the direct document parent of `child` in a
/// particular emitted initial document. The evidence is scoped to one application root,
/// concrete route, build, output digest and pre-script input state. It never licenses the
/// same projection after hydration or in another state.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryProof {
    pub identity: DocumentAncestryIdentity,
    /// Project-relative application root, or `.` for the project root.
    pub app: String,
    /// Concrete route whose emitted document carries the proof.
    pub route: String,
    /// Selected pre-script source-input state. The proof is not reusable for any other state.
    pub initial_state: String,
    /// Project-relative emitted HTML output the mapping describes.
    pub output: String,
    /// Lowercase hex SHA-256 of the emitted HTML bytes.
    pub document_sha256: String,
    pub build: DocumentAncestryBuild,
    pub parent: DocumentAncestryEndpoint,
    pub child: DocumentAncestryEndpoint,
    /// Static element instance path from the component root through the child endpoint.
    /// Version 1 is intentionally narrow: every step must be a statically present element
    /// in one component definition, and expansion must still find exactly one occurrence.
    pub source_instance_path: Vec<String>,
    /// Complete document element path for the proven edge, outermost first. For a direct
    /// edge this is exactly the parent endpoint followed by the child endpoint.
    pub document_path: Vec<String>,
}
