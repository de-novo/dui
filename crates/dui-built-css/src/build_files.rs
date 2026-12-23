//! Finds the files of a build output, and the files the addresses in its documents name.

use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub(crate) fn normalize_relative(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

pub(crate) fn strip_url_tail(raw: &str) -> &str {
    raw.split(['?', '#']).next().unwrap_or(raw)
}

pub(crate) fn local_asset_candidates(
    project: &Path,
    build_root: &Path,
    html_path: &Path,
    raw: &str,
) -> Vec<PathBuf> {
    let raw = strip_url_tail(raw);
    if !is_local_asset(raw) {
        return vec![];
    }
    let mut roots = Vec::new();
    if let Some(stripped) = raw.strip_prefix('/') {
        roots.push(build_root.join(stripped));
        roots.push(project.join(stripped));
        if let Some((_, mounted)) = stripped.split_once('/') {
            // A generated document may expose its build output below a root mount segment.
            // Existence and an exact artifact match decide this fallback; the segment text does not.
            roots.push(build_root.join(mounted));
        }
    } else {
        if let Some(parent) = html_path.parent() {
            roots.push(parent.join(raw));
        }
        roots.push(build_root.join(raw));
        roots.push(project.join(raw));
    }
    let mut out = Vec::new();
    for path in roots {
        let Ok(relative) = path.strip_prefix(project) else {
            continue;
        };
        if let Some(normalized) = normalize_relative(relative)
            && project.join(&normalized).is_file()
            && !out.contains(&normalized)
        {
            out.push(normalized);
        }
    }
    out
}

pub(crate) fn is_local_asset(raw: &str) -> bool {
    !(raw.is_empty()
        || raw.starts_with("data:")
        || raw.starts_with("http:")
        || raw.starts_with("https:")
        || raw.starts_with("//"))
}

pub(crate) fn files_with_extension(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    let mut found = Vec::new();
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

pub(crate) fn css_files(root: &Path) -> Vec<PathBuf> {
    files_with_extension(root, "css")
}
