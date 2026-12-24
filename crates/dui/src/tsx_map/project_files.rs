//! Owns finding and naming the TSX files of a project.

use crate::replay::io;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

const MAX_SCAN_DEPTH: usize = 8;
const MAX_SCAN_FILES: usize = 2000;
pub(super) const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;

const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "coverage",
    "vendor",
    "third_party",
    "__tests__",
    "__mocks__",
    "__fixtures__",
    "tests",
    "test",
    "spec",
    "e2e",
    "cypress",
    "playwright",
    "stories",
    "storybook",
];

const METADATA_EXCLUDED_DIRS: &[&str] = &["node_modules", ".git", ".dui"];

fn is_excluded_scan_dir(name: &str) -> bool {
    name.starts_with('.') || EXCLUDED_DIRS.contains(&name)
}

fn is_non_app_tsx_name(name: &str) -> bool {
    name.ends_with(".test.tsx")
        || name.ends_with(".spec.tsx")
        || name.ends_with(".stories.tsx")
        || name.ends_with(".story.tsx")
        || name.ends_with(".d.tsx")
        || name.ends_with(".bench.tsx")
}

pub(super) fn normalize_lexical(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(part) => out.push(part),
        }
    }
    Some(out)
}

fn to_posix_relative(root: &Path, canonical: &Path) -> Option<String> {
    canonical
        .strip_prefix(root)
        .ok()?
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}

pub(super) fn canonical_tsx_in_project(
    root: &Path,
    candidate: &Path,
    strict_scan_exclusions: bool,
) -> Option<(String, PathBuf)> {
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(root) || !canonical.is_file() {
        return None;
    }
    if canonical.extension().is_none_or(|ext| ext != "tsx") {
        return None;
    }
    let rel = canonical.strip_prefix(root).ok()?;
    let file_name = rel.file_name().and_then(|n| n.to_str())?;
    if strict_scan_exclusions && is_non_app_tsx_name(file_name) {
        return None;
    }
    if let Some(parent) = rel.parent() {
        for component in parent.components() {
            if let Component::Normal(part) = component
                && let Some(name) = part.to_str()
            {
                if strict_scan_exclusions && is_excluded_scan_dir(name) {
                    return None;
                }
                if !strict_scan_exclusions && METADATA_EXCLUDED_DIRS.contains(&name) {
                    return None;
                }
            }
        }
    }
    let rel_str = to_posix_relative(root, &canonical)?;
    Some((rel_str, canonical))
}

pub(super) fn is_dynamic_or_remote_spec(spec: &str) -> bool {
    let trimmed = spec.trim();
    trimmed.is_empty()
        || trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("//")
        || trimmed.starts_with("data:")
        || trimmed.starts_with("blob:")
        || trimmed.starts_with("javascript:")
        || trimmed.starts_with("mailto:")
        || trimmed.contains("node_modules/")
        || trimmed.contains("node_modules\\")
        || trimmed
            .chars()
            .any(|c| matches!(c, '$' | '`' | '*' | '?' | '[' | ']' | '(' | ')'))
}

pub(super) fn collect_project_tsx_files(
    root: &Path,
) -> Result<BTreeMap<String, PathBuf>, (u8, Value)> {
    let mut found = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let mut dir_entries: Vec<_> = fs::read_dir(&dir)
            .map_err(io)?
            .filter_map(Result::ok)
            .collect();
        dir_entries.sort_by_key(|entry| entry.file_name());
        let mut subdirs = Vec::new();
        for entry in dir_entries {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            let Some(name_str) = name.to_str() else {
                continue;
            };
            let path = entry.path();
            if file_type.is_dir() {
                if depth < MAX_SCAN_DEPTH && !is_excluded_scan_dir(name_str) {
                    subdirs.push((path, depth + 1));
                }
            } else if file_type.is_file()
                && name_str.ends_with(".tsx")
                && !is_non_app_tsx_name(name_str)
                && let Some((rel, canonical)) = canonical_tsx_in_project(root, &path, true)
            {
                found.insert(rel, canonical);
                if found.len() >= MAX_SCAN_FILES {
                    return Ok(found);
                }
            }
        }
        subdirs.reverse();
        stack.extend(subdirs);
    }
    Ok(found)
}

pub(crate) fn project_relative_entry(project: &Path, entry: &Path) -> Option<String> {
    let root = project.canonicalize().ok()?;
    let full = if entry.is_absolute() {
        entry.to_owned()
    } else {
        root.join(entry)
    };
    let full = full.canonicalize().ok()?;
    full.strip_prefix(root)
        .ok()?
        .to_str()
        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
}
