//! Discovery and ordering evidence for built CSS artifacts.
//!
//! This crate reads build output only. It never uses file names or hashes as cascade ordering
//! evidence; hashes only prove that a copied artifact is byte-identical to the file named by the
//! build's HTML or JavaScript. Framework adapters consume the resulting evidence but do not own it.

#![deny(clippy::wildcard_enum_match_arm)]

mod build_files;
mod cascade;
mod chunk_groups;
mod concatenation;
mod discovery;
mod document_links;
mod inventory;
mod loaded_sheets;
mod order;
pub mod remote;
pub mod woff;
pub mod woff2;

pub use cascade::{BuiltCssCascadeEvidence, cascade_model};
pub use discovery::discover;
use dui_core::source_model as m;
pub use inventory::stylesheets_with_digests;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct OrderedBuiltCss {
    pub path: PathBuf,
    pub order_group: u32,
    pub order_tied: bool,
}

#[derive(Clone, Debug)]
pub struct BuiltCssInput {
    /// Empty when a build was found but no unconditional input can be established.
    /// Callers must preserve the diagnostic and suppress source-CSS fallback.
    pub files: Vec<OrderedBuiltCss>,
    /// Project-relative build output root that emitted these artifacts.
    pub output_root: PathBuf,
    /// Generated HTML documents inside the build output that link discovered stylesheets.
    /// These are ordering/applicability evidence only; their names do not participate.
    pub html_files: Vec<PathBuf>,
    /// Exact byte-concatenation evidence for retained constituent stylesheets. Each row names
    /// the combined build artifact whose bytes contain the constituent at a proven position.
    pub stylesheet_containers: Vec<BuiltCssStylesheetContainer>,
    pub diagnostics: Vec<m::Diagnostic>,
}

/// Exact byte-concatenation evidence between two build artifacts. `stylesheet` is the retained
/// constituent; `artifact` is the combined artifact. Hashes are of the exact artifact bytes on disk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltCssStylesheetContainer {
    pub stylesheet: PathBuf,
    pub stylesheet_sha256: String,
    pub artifact: PathBuf,
    pub artifact_sha256: String,
}

impl BuiltCssInput {
    pub fn single(path: &Path) -> Self {
        Self {
            files: vec![OrderedBuiltCss {
                path: path.to_path_buf(),
                order_group: 0,
                order_tied: false,
            }],
            output_root: PathBuf::new(),
            html_files: vec![],
            stylesheet_containers: vec![],
            diagnostics: vec![],
        }
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }
}
