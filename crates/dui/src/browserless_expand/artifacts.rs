//! Owns finding the built client artifact, its HTML shell and its entry module inside a project.

use super::hashing::sha256_hex;
use serde_json::{Map, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn project_snapshot(model_path: &Path) -> Option<(PathBuf, PathBuf, String, Value)> {
    let path = model_path.parent()?.join("snapshot.json");
    let bytes = fs::read(&path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let root = value.get("projectRoot")?.as_str()?;
    if root.is_empty() {
        return None;
    }
    // The primary directory identifies a project shared by several Git
    // worktrees. Each worktree has its own build and relative input paths.
    let tree = crate::archive::snapshot_tree(Path::new(root), &value)?;
    Some((tree.to_owned(), path, sha256_hex(&bytes), value))
}

pub(super) fn project_app_root_near_model(
    model_path: &Path,
    project_root: &Path,
) -> Option<PathBuf> {
    let bytes = fs::read(model_path.parent()?.join("snapshot.json")).ok()?;
    let snapshot = serde_json::from_slice::<Value>(&bytes).ok()?;
    let app = match snapshot.get("app") {
        None | Some(Value::Null) => return Some(project_root.to_path_buf()),
        Some(value) => value.as_str()?,
    };
    if app.is_empty() || app == "." {
        return Some(project_root.to_path_buf());
    }
    if app.contains('\\')
        || !Path::new(app)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    let root = project_root.canonicalize().ok()?;
    let candidate = root.join(app);
    (candidate.is_dir() && candidate.canonicalize().ok()? == candidate).then_some(candidate)
}

fn has_artifact_evidence(root: &Path) -> bool {
    for directory in [root.join("assets"), root.to_path_buf()] {
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        if entries.flatten().any(|entry| {
            entry.path().extension().is_some_and(|extension| {
                extension == "js" || extension == "mjs" || extension == "html"
            })
        }) {
            return true;
        }
    }
    false
}

pub(super) fn discover_artifact_root(
    project: &Path,
    archive: &Path,
    execution: &Map<String, Value>,
    explicit: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(root) = explicit {
        return Some(root.to_path_buf());
    }
    if let Some(configured) = execution.get("artifactRoot").and_then(Value::as_str) {
        let path = PathBuf::from(configured);
        let path = if path.is_absolute() {
            path
        } else {
            project.join(path)
        };
        if path.is_dir() {
            return Some(path);
        }
        let archived = archive.join(configured);
        if archived.is_dir() {
            return Some(archived);
        }
    }
    [
        project.join("dist/client"),
        project.join("dist"),
        project.join("build/client"),
        project.join("build"),
        project.to_path_buf(),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir() && has_artifact_evidence(candidate))
}

pub(super) fn path_in_project(project: &Path, configured: &str) -> PathBuf {
    let path = PathBuf::from(configured);
    if path.is_absolute() {
        path
    } else {
        project.join(path)
    }
}

fn route_html_candidates(artifact: &Path, base_url: &str) -> Vec<PathBuf> {
    let Ok(url) = url::Url::parse(base_url) else {
        return Vec::new();
    };
    let route = url.path().trim_matches('/');
    if route.is_empty()
        || route
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    if route.ends_with(".html") {
        candidates.push(artifact.join(route));
    }
    candidates.push(artifact.join(format!("{route}.html")));
    candidates.push(artifact.join(route).join("index.html"));
    candidates
}

pub(super) fn discover_html(
    project: &Path,
    archive: &Path,
    artifact: &Path,
    execution: &Map<String, Value>,
    explicit: Option<&Path>,
    base_url: &str,
) -> Option<PathBuf> {
    if let Some(html) = explicit {
        return Some(html.to_path_buf());
    }
    if let Some(configured) = execution.get("html").and_then(Value::as_str) {
        let path = path_in_project(project, configured);
        if path.is_file() {
            return Some(path);
        }
        let archived = archive.join(configured);
        if archived.is_file() {
            return Some(archived);
        }
    }
    route_html_candidates(artifact, base_url)
        .into_iter()
        .chain([artifact.join("index.html"), project.join("index.html")])
        .find(|candidate| candidate.is_file())
}

fn javascript_files(directory: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 2 {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            javascript_files(&path, out, depth + 1);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "js" || extension == "mjs")
        {
            out.push(path);
        }
    }
}

pub(super) fn discover_module(artifact: &Path) -> Option<String> {
    let mut files = Vec::new();
    javascript_files(&artifact.join("assets"), &mut files, 0);
    if files.is_empty() {
        javascript_files(artifact, &mut files, 0);
    }
    files.sort();
    files.dedup();
    if files.len() != 1 {
        return None;
    }
    let file = files.first()?;
    let relative = file
        .strip_prefix(artifact)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    Some(format!("/{}", relative.trim_start_matches('/')))
}

fn manifest_entry_from_object(object: &Map<String, Value>, entries: &mut Vec<String>) {
    for value in object.values() {
        let Some(entry) = value.as_object() else {
            continue;
        };
        let is_entry = entry
            .get("isEntry")
            .or_else(|| entry.get("entry"))
            .and_then(Value::as_bool)
            == Some(true);
        if !is_entry {
            continue;
        }
        if let Some(file) = entry.get("file").and_then(Value::as_str)
            && file.ends_with(".js")
        {
            entries.push(file.to_owned());
        }
    }
}

pub(super) fn module_from_client_manifest(artifact: &Path) -> Option<String> {
    for relative in [".vite/manifest.json", "manifest.json"] {
        let path = artifact.join(relative);
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let mut entries = Vec::new();
        if let Some(object) = value.as_object() {
            manifest_entry_from_object(object, &mut entries);
        }
        if let Some(object) = value.get("entries").and_then(Value::as_object) {
            manifest_entry_from_object(object, &mut entries);
        }
        entries.sort();
        entries.dedup();
        if entries.len() == 1 {
            return entries
                .first()
                .map(|file| format!("/{}", file.trim_start_matches('/')));
        }
    }
    None
}

pub(super) fn module_inside_artifact(artifact: &Path, module: &str) -> bool {
    if module.starts_with("http://") || module.starts_with("https://") {
        return false;
    }
    let clean = module.split(['?', '#']).next().unwrap_or(module);
    let path = artifact.join(clean.trim_start_matches('/'));
    let (Ok(artifact), Ok(path)) = (fs::canonicalize(artifact), fs::canonicalize(&path)) else {
        return false;
    };
    path == artifact || path.starts_with(artifact)
}
