//! The cells of the web column: which values of the source model have one, what each is
//! drawn with, and where its fixture is stored.
pub mod cells;
pub mod column;
pub mod generate;
pub mod model;
mod shown;
pub mod store;
pub mod unproven;
pub mod values;
pub mod verdicts;

use std::path::{Path, PathBuf};

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// `adapters/render-web`.
pub fn adapter_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

pub fn repo_root() -> PathBuf {
    adapter_root().join("../..")
}

pub(crate) fn read_json(path: &Path) -> Result<serde_json::Value> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?)
}
