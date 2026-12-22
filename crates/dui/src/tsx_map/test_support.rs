//! Fixtures shared by the unit tests of these modules.

use std::{fs, path::Path};

pub(super) fn write_file(root: &Path, rel: &str, contents: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(full, contents).expect("write fixture file");
}
