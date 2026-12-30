//! The cells of the web column: which values of the source model have one, what each is
//! drawn with, and where its fixture is stored.
pub mod cells;
pub mod column;
pub mod css;
pub mod drawn;
pub mod fixture;
pub mod generate;
pub mod markup;
pub mod model;
pub mod reference;
pub mod replaced;
pub mod rows;
pub mod scene;
pub mod scenes;
pub mod special;
pub mod store;
pub mod style_cell;
pub mod test_values;
pub mod unproven;
pub mod values;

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
