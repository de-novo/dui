//! Resolve explicit source exports on installed first-party workspace links.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

#[derive(Default)]
pub(super) struct WorkspacePackages {
    pub(super) member_only: bool,
    local_owners: BTreeMap<PathBuf, Option<PathBuf>>,
    owners: BTreeMap<PathBuf, Owner>,
    declared: Option<BTreeMap<String, Option<PathBuf>>>,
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

fn linked_package(
    root: &Path,
    importer: &Path,
    name: &str,
    declared: &mut Option<BTreeMap<String, Option<PathBuf>>>,
) -> Option<(PathBuf, Value)> {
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
    let names = declared.get_or_insert_with(|| super::workspace_scope::declared_packages(root));
    let package = names.get(name)?.as_ref()?;
    let exports = manifest(package)?.get("exports")?.clone();
    Some((package.clone(), exports))
}

#[derive(Default)]
struct Owner {
    workspace_dependencies: BTreeSet<String>,
    unexported_self: Option<(String, PathBuf)>,
}

fn owner(root: &Path, importer: &Path) -> Owner {
    let owner = importer
        .ancestors()
        .take_while(|dir| dir.starts_with(root))
        .find(|dir| dir.join("package.json").is_file())
        .and_then(|dir| Some((dir, manifest(dir)?)));
    let mut info = Owner::default();
    if let Some((dir, owner)) = owner {
        if owner.get("exports").is_none() {
            info.unexported_self = owner
                .get("name")
                .and_then(Value::as_str)
                .map(|name| (name.into(), dir.to_owned()));
        }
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
                        info.workspace_dependencies.insert(name.clone());
                    }
                }
            }
        }
    }
    info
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

/// For packages without an exports map, a self import still has to resolve through the installed
/// package link. A hoisted link may live above the selected root; only its identity is inspected.
/// Source files must canonicalize into the importing package and the selected root.
fn linked_self_subpath(
    root: &Path,
    importer: &Path,
    package: &Path,
    name: &str,
    subpath: &str,
) -> Option<String> {
    let link = importer
        .ancestors()
        .map(|dir| dir.join("node_modules").join(name))
        .find(|path| fs::symlink_metadata(path).is_ok())?;
    if !fs::symlink_metadata(&link).ok()?.is_symlink() || link.canonicalize().ok()? != package {
        return None;
    }
    super::syntax::module_candidates(package.join(subpath))
        .into_iter()
        .find_map(|candidate| {
            let file = candidate.canonicalize().ok()?;
            let relative = file.strip_prefix(package).ok()?;
            if !file.is_file()
                || !source_file(&file)
                || relative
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
        })
}

impl WorkspacePackages {
    // A selected app may follow its own relative files and aliases, or a declared
    // first-party dependency. Explicit whole-workspace mapping retains its broader scope.
    pub(super) fn allows_local(&mut self, root: &Path, from: &str, to: &Path) -> bool {
        if !self.member_only {
            return true;
        }
        let owner_dir = |start: &Path| {
            start
                .ancestors()
                .take_while(|dir| dir.starts_with(root))
                .find(|dir| dir.join("package.json").is_file())
                .map(Path::to_owned)
        };
        let Some(from_dir) = root.join(from).parent().map(Path::to_owned) else {
            return false;
        };
        let Some(to_dir) = to.parent() else {
            return false;
        };
        let Some(from_owner) = self
            .local_owners
            .entry(from_dir.clone())
            .or_insert_with(|| owner_dir(&from_dir))
            .clone()
        else {
            return false;
        };
        let Some(to_owner) = self
            .local_owners
            .entry(to_dir.to_owned())
            .or_insert_with(|| owner_dir(to_dir))
            .clone()
        else {
            return false;
        };
        if from_owner == to_owner {
            return true;
        }
        let Some(pkg) = manifest(&to_owner) else {
            return false;
        };
        let Some(name) = pkg["name"].as_str() else {
            return false;
        };
        self.owners
            .entry(from_dir.clone())
            .or_insert_with(|| owner(root, &from_dir))
            .workspace_dependencies
            .contains(name)
            && self
                .declared
                .get_or_insert_with(|| super::workspace_scope::declared_packages(root))
                .get(name)
                .and_then(Option::as_deref)
                == Some(to_owner.as_path())
    }

    pub(super) fn resolve(&mut self, root: &Path, from: &str, request: &str) -> Option<String> {
        let (name, subpath) = package_request(request)?;
        let dir = root.join(from).parent()?.to_owned();
        let owner = self
            .owners
            .entry(dir.clone())
            .or_insert_with(|| owner(root, &dir));
        if let Some((self_name, package)) = &owner.unexported_self
            && self_name == name
            && !subpath.is_empty()
        {
            return linked_self_subpath(root, &dir, package, name, subpath);
        }
        if !owner.workspace_dependencies.contains(name) {
            return None;
        }
        let (package, exports) = self
            .packages
            .entry((dir.clone(), name.to_owned()))
            .or_insert_with(|| linked_package(root, &dir, name, &mut self.declared))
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
