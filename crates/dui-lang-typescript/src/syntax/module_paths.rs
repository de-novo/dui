//! Turns module requests into paths inside the project.

use super::File;
use std::path::{Path, PathBuf};
use tree_sitter::Node as Ast;

/// The text between the quotes of a module request.
pub(super) fn request_text<'a>(file: &'a File, node: Ast<'_>) -> Option<&'a str> {
    let raw = file.text(node);
    raw.get(1..raw.len().saturating_sub(1))
}

pub(crate) fn relative(root: &Path, path: &Path) -> Option<String> {
    let full = path.canonicalize().ok()?;
    if !full.is_file() {
        return None;
    }
    Some(
        full.strip_prefix(root)
            .ok()?
            .to_str()?
            .replace(std::path::MAIN_SEPARATOR, "/"),
    )
}

pub(crate) fn module_candidates(path: PathBuf) -> Vec<PathBuf> {
    module_candidates_for(path, false)
}

pub(super) fn module_candidates_for(path: PathBuf, installed_javascript: bool) -> Vec<PathBuf> {
    let mut paths = vec![path.clone()];
    if !matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("ts" | "tsx" | "css" | "mjs" | "js")
    ) {
        for ext in if installed_javascript {
            &["mjs", "js", "ts", "tsx"][..]
        } else {
            &["ts", "tsx"][..]
        } {
            paths.push(PathBuf::from(format!("{}.{ext}", path.display())));
        }
        for ext in if installed_javascript {
            &["mjs", "js", "ts", "tsx"][..]
        } else {
            &["ts", "tsx"][..]
        } {
            paths.push(path.join(format!("index.{ext}")));
        }
    }
    paths
}

pub(super) fn installed_javascript_extension(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str() == "node_modules")
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("mjs" | "js")
        )
}

pub(crate) fn path_in_node_modules(path: &str) -> bool {
    Path::new(path)
        .components()
        .any(|part| part.as_os_str() == "node_modules")
}
