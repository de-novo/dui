//! Where the file of an image is, from the path the page asks for.

use super::format::image_extension;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Map a same-origin path the executor loaded into the served build output, exactly as
/// `ExecutedDocument` defines it: the served root joined with the URL path. The file must
/// stay inside the served root.
pub(super) fn served_image_path(
    served_root: &Path,
    url_path: &str,
) -> Option<(PathBuf, &'static str)> {
    if !url_path.starts_with('/') || url_path.contains('?') || url_path.contains('#') {
        return None;
    }
    let root = served_root.canonicalize().ok()?;
    let file = url::Url::from_directory_path(&root)
        .ok()?
        .join(url_path.trim_start_matches('/'))
        .ok()?
        .to_file_path()
        .ok()?;
    let extension = image_extension(file.to_str()?)?;
    let full = file.canonicalize().ok()?;
    (full.starts_with(&root) && full.is_file()).then_some((full, extension))
}

pub(super) fn served_root_of(model: &Value) -> Option<PathBuf> {
    let root = model.get("executedDocument")?.get("servedRoot")?.as_str()?;
    served_root_path(root)
}

pub(super) fn served_root_path(root: &str) -> Option<PathBuf> {
    url::Url::parse(root).ok()?.to_file_path().ok()
}

pub(super) fn project_image_path(project: &Path, src: &str) -> Option<(PathBuf, &'static str)> {
    let src = src.split('#').next().unwrap_or(src);
    if src.is_empty()
        || src.contains('?')
        || src.contains('%')
        || src.contains('\\')
        || src.chars().any(char::is_control)
        || src.starts_with("//")
    {
        return None;
    }
    let first = src.split('/').next().unwrap_or_default();
    if first.contains(':') {
        return None;
    }
    let absolute = src.starts_with('/');
    let mut relative = src.trim_start_matches('/').to_owned();
    while let Some(rest) = relative.strip_prefix("./") {
        relative = rest.to_owned();
    }
    if relative.is_empty()
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let extension = image_extension(&relative)?;
    let root = project.canonicalize().ok()?;
    let mut candidates = vec![root.join(&relative)];
    if absolute {
        candidates.push(root.join("public").join(&relative));
    }
    for candidate in candidates {
        let Ok(full) = candidate.canonicalize() else {
            continue;
        };
        if full.starts_with(&root) && full.is_file() {
            return Some((full, extension));
        }
    }
    None
}

pub(super) fn asset_name_parts(asset: &str) -> Option<(&str, &'static str)> {
    let rest = asset.strip_prefix("asset-")?;
    let (digest, extension) = rest.rsplit_once('.')?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        || extension != extension.to_ascii_lowercase()
    {
        return None;
    }
    let canonical = image_extension(asset)?;
    Some((digest, canonical))
}

/// The folder of the page of a static site a node is written in.
pub(super) fn page_folder(node: &Value) -> Option<String> {
    let file = node.pointer("/location/file").and_then(Value::as_str)?;
    Path::new(file)
        .extension()
        .filter(|extension| *extension == "html" || *extension == "htm")?;
    Some(
        file.rsplit_once('/')
            .map_or("", |(folder, _)| folder)
            .to_owned(),
    )
}

pub(super) fn parent_directory(path: &Path) -> Option<PathBuf> {
    path.parent().map(|parent| {
        if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        }
    })
}

pub(super) fn project_root_near_model(model_path: &Path) -> Option<PathBuf> {
    let snapshot = model_path.parent()?.join("snapshot.json");
    let value: Value = serde_json::from_slice(&fs::read(snapshot).ok()?).ok()?;
    let root = value.get("projectRoot")?.as_str()?;
    (!root.is_empty()).then(|| PathBuf::from(root))
}
