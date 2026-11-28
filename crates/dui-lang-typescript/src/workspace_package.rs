//! Resolve explicit source exports on installed first-party workspace links.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

#[derive(Default)]
pub(super) struct WorkspacePackages {
    dependencies: BTreeMap<PathBuf, BTreeSet<String>>,
    packages: BTreeMap<(PathBuf, String), Option<(PathBuf, Value)>>,
}

fn package_request(request: &str) -> Option<(&str, &str)> {
    if request.starts_with(['.', '/'])
        || request.contains(['\\', ':', '%', '#', '?'])
        || request
            .split('/')
            .any(|part| matches!(part, "" | "." | ".." | "node_modules"))
    {
        return None;
    }
    let mut separators = request.match_indices('/');
    if request.starts_with('@') {
        let (first, _) = separators.next()?;
        if first <= 1 {
            return None;
        }
    }
    let end = separators.next().map_or(request.len(), |(index, _)| index);
    Some((&request[..end], request.get(end + 1..).unwrap_or("")))
}

fn manifest(dir: &Path) -> Option<Value> {
    let file = dir.join("package.json").canonicalize().ok()?;
    let metadata = fs::metadata(&file).ok()?;
    if !file.starts_with(dir) || !metadata.is_file() || metadata.len() > 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn linked_package(root: &Path, importer: &Path, name: &str) -> Option<(PathBuf, Value)> {
    for dir in importer.ancestors().take_while(|dir| dir.starts_with(root)) {
        let link = dir.join("node_modules").join(name);
        if let Ok(metadata) = fs::symlink_metadata(&link) {
            if !metadata.is_symlink() {
                return None;
            }
            let package = link.canonicalize().ok()?;
            let relative = package.strip_prefix(root).ok()?;
            if relative
                .components()
                .any(|part| part.as_os_str() == "node_modules")
            {
                return None;
            }
            let manifest = manifest(&package)?;
            if manifest.get("name")?.as_str()? != name {
                return None;
            }
            return Some((package, manifest.get("exports")?.clone()));
        }
    }
    None
}

fn workspace_dependencies(root: &Path, importer: &Path) -> BTreeSet<String> {
    let owner = importer
        .ancestors()
        .take_while(|dir| dir.starts_with(root))
        .find(|dir| dir.join("package.json").is_file())
        .and_then(manifest);
    let mut names = BTreeSet::new();
    if let Some(owner) = owner {
        for field in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            if let Some(dependencies) = owner.get(field).and_then(Value::as_object) {
                for (name, version) in dependencies {
                    if version
                        .as_str()
                        .is_some_and(|value| value.starts_with("workspace:"))
                    {
                        names.insert(name.clone());
                    }
                }
            }
        }
    }
    names
}

fn source_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("ts" | "tsx" | "css")
    ) && !path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".d.ts"))
}

impl WorkspacePackages {
    pub(super) fn resolve(&mut self, root: &Path, from: &str, request: &str) -> Option<String> {
        let (name, subpath) = package_request(request)?;
        let dir = root.join(from).parent()?.to_owned();
        if !self
            .dependencies
            .entry(dir.clone())
            .or_insert_with(|| workspace_dependencies(root, &dir))
            .contains(name)
        {
            return None;
        }
        let (package, exports) = self
            .packages
            .entry((dir.clone(), name.to_owned()))
            .or_insert_with(|| linked_package(root, &dir, name))
            .as_ref()?;
        // Node rejects an exports map that mixes subpaths with top-level conditions.
        if exports.as_object().is_some_and(|entries| {
            entries
                .keys()
                .any(|key| key != "." && !key.starts_with("./"))
        }) {
            return None;
        }
        let value = if subpath.is_empty() {
            exports.as_str().or_else(|| exports.get(".")?.as_str())?
        } else {
            exports.get(format!("./{subpath}"))?.as_str()?
        };
        let target = value.strip_prefix("./")?;
        if target.contains(['\\', '%', '?', '#', '*'])
            || target
                .split('/')
                .any(|part| matches!(part, "" | "." | ".." | "node_modules"))
            || !Path::new(target)
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            || !source_file(Path::new(target))
        {
            return None;
        }
        let file = package.join(target).canonicalize().ok()?;
        if !file.starts_with(package)
            || !source_file(&file)
            || !file.is_file()
            || file
                .strip_prefix(package)
                .ok()?
                .components()
                .any(|part| part.as_os_str() == "node_modules")
        {
            return None;
        }
        Some(
            file.strip_prefix(root)
                .ok()?
                .to_str()?
                .replace(std::path::MAIN_SEPARATOR, "/"),
        )
    }
}
