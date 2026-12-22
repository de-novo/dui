//! Source files, languages and locations.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Extractor {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceFile {
    /// Project-relative path with `/` separators.
    pub path: String,
    pub language: Language,
    /// Lowercase hex SHA-256 of the file bytes the model was built from.
    pub sha256: String,
    /// Project files this file imports, sorted. Packages are not listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    Typescript,
    Vue,
    Svelte,
    Swift,
    Kotlin,
    Dart,
    Css,
    Html,
    Json,
}

/// Where a fact came from. `inferred` marks a gap filled by AI or a heuristic.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Syntax,
    Compiler,
    Inferred,
}

/// A source range. `line` and `column` are 1-based (column counts Unicode scalar values);
/// `start` and `end` are 0-based UTF-8 byte offsets, `end` exclusive.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
}
