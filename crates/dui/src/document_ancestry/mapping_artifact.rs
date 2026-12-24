//! The element mapping that a build writes beside a document.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Artifact {
    pub(super) version: u32,
    pub(super) kind: String,
    pub(super) identity: String,
    pub(super) app: String,
    pub(super) build: ArtifactBuild,
    pub(super) proofs: Vec<ArtifactProof>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactBuild {
    pub(super) id_sha256: String,
    pub(super) output: ArtifactOutput,
    pub(super) inputs: Vec<ArtifactInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactOutput {
    pub(super) path: String,
    pub(super) sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactInput {
    pub(super) path: String,
    pub(super) sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactProof {
    pub(super) route: String,
    pub(super) initial_state: String,
    pub(super) parent: ArtifactEndpoint,
    pub(super) child: ArtifactEndpoint,
    pub(super) document_path: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactEndpoint {
    pub(super) source: ArtifactSource,
    pub(super) document: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ArtifactSource {
    pub(super) file: String,
    pub(super) start: u32,
    pub(super) end: u32,
    pub(super) line: Option<u32>,
    pub(super) column: Option<u32>,
}
