//! Resolves a package request to the JavaScript installed for it.

use super::module_paths::{installed_javascript_extension, module_candidates_for, relative};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) fn is_framework_host_binding(request: &str) -> bool {
    matches!(
        request,
        "react"
            | "react/jsx-runtime"
            | "react/jsx-dev-runtime"
            | "react-dom"
            | "next/link"
            | "next/navigation"
    ) || request.starts_with("react-dom/")
}

pub(super) fn installed_relative_javascript(
    root: &Path,
    from: &str,
    request: &str,
) -> Option<String> {
    if !request.starts_with('.') || !from.contains("node_modules/") {
        return None;
    }
    let path = root.join(Path::new(from).parent()?).join(request);
    module_candidates_for(path, true)
        .into_iter()
        .filter(|candidate| installed_javascript_extension(candidate))
        .filter_map(|candidate| {
            let canonical = candidate.canonicalize().ok()?;
            if !canonical.starts_with(root) || !canonical.is_file() {
                return None;
            }
            let metadata = fs::metadata(&canonical).ok()?;
            (metadata.len() <= PACKAGE_MODULE_LIMIT).then_some(canonical)
        })
        .find_map(|candidate| relative(root, &candidate))
}

pub(super) const PACKAGE_MODULE_LIMIT: u64 = 1_048_576;

fn valid_package_part(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn package_request(request: &str) -> Option<(&str, &str)> {
    if request.starts_with('.') || request.starts_with('/') || request.contains('\\') {
        return None;
    }
    let (package, subpath) = if let Some(rest) = request.strip_prefix('@') {
        let (scope, rest) = rest.split_once('/')?;
        let (name, subpath) = rest.split_once('/').unwrap_or((rest, ""));
        if !valid_package_part(scope) || !valid_package_part(name) {
            return None;
        }
        (&request[..scope.len() + name.len() + 2], subpath)
    } else {
        let (name, subpath) = request.split_once('/').unwrap_or((request, ""));
        if !valid_package_part(name) {
            return None;
        }
        (name, subpath)
    };
    if !subpath.is_empty()
        && (subpath
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
            || !subpath
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/')))
    {
        return None;
    }
    Some((package, subpath))
}

fn installed_package_dir(root: &Path, from: &str, package: &str) -> Option<PathBuf> {
    for parent in root
        .join(from)
        .parent()?
        .ancestors()
        .take_while(|p| p.starts_with(root))
    {
        let directory = parent.join("node_modules").join(package);
        let Ok(metadata) = fs::symlink_metadata(&directory) else {
            continue;
        };
        let directory = if metadata.file_type().is_symlink() {
            let canonical = directory.canonicalize().ok()?;
            let canonical_root = root.canonicalize().ok()?;
            if !canonical.starts_with(&canonical_root)
                || !canonical.strip_prefix(&canonical_root).is_ok_and(|rest| {
                    rest.components()
                        .any(|part| part.as_os_str() == "node_modules")
                })
            {
                continue;
            }
            canonical
        } else if metadata.is_dir() {
            directory
        } else {
            continue;
        };
        let manifest = directory.join("package.json");
        let bytes = fs::read(manifest).ok()?;
        if bytes.len() > 1024 * 1024 {
            continue;
        }
        let manifest: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        if manifest.get("name").and_then(serde_json::Value::as_str) == Some(package) {
            return Some(directory);
        }
    }
    None
}

fn export_condition(value: &serde_json::Value, depth: usize) -> Option<&str> {
    if depth > 8 {
        return None;
    }
    match value {
        serde_json::Value::String(target) => Some(target.as_str()),
        serde_json::Value::Array(entries) => entries
            .iter()
            .find_map(|entry| export_condition(entry, depth + 1)),
        serde_json::Value::Object(conditions) => ["import", "module", "default"]
            .into_iter()
            .find_map(|condition| {
                conditions
                    .get(condition)
                    .and_then(|entry| export_condition(entry, depth + 1))
            }),
        _ => None,
    }
}

fn package_manifest_export_target(
    exports: &serde_json::Value,
    subpath: &str,
    depth: usize,
) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let key = if subpath.is_empty() {
        ".".to_owned()
    } else {
        format!("./{subpath}")
    };
    if let Some(target) = exports.as_str() {
        return (key == ".").then_some(target.to_owned());
    }
    let object = exports.as_object()?;
    if !object.keys().any(|key| key.starts_with('.')) {
        return (key == ".").then(|| export_condition(exports, 0).map(str::to_owned))?;
    }
    if let Some(exact) = object.get(&key) {
        return export_condition(exact, 0).map(str::to_owned);
    }
    let mut best: Option<(usize, String)> = None;
    for (pattern, target) in object {
        let Some((prefix, suffix)) = pattern.split_once('*') else {
            continue;
        };
        if !key.starts_with(prefix)
            || !key.ends_with(suffix)
            || key.len() < prefix.len() + suffix.len()
        {
            continue;
        }
        let matched = &key[prefix.len()..key.len() - suffix.len()];
        if matched.is_empty() || matched.split('/').any(|part| part == "." || part == "..") {
            continue;
        }
        let Some(target) = export_condition(target, depth + 1) else {
            continue;
        };
        if !target.contains('*') {
            continue;
        }
        let candidate = target.replacen('*', matched, 1);
        if best.as_ref().is_none_or(|(len, _)| prefix.len() > *len) {
            best = Some((prefix.len(), candidate));
        }
    }
    best.map(|(_, target)| target)
}

/// Resolve an installed package's JavaScript entry or exported subpath. The package is
/// data input only: resolution follows its manifest and static module graph, never executes it.
pub(super) fn installed_script(root: &Path, from: &str, request: &str) -> Option<String> {
    // Framework runtime imports are semantic host bindings for the adapter, not package
    // modules to interpret.
    if is_framework_host_binding(request) {
        return None;
    }
    let (package, subpath) = package_request(request)?;
    let directory = installed_package_dir(root, from, package)?;
    let manifest = fs::read(directory.join("package.json")).ok()?;
    if manifest.len() > 1024 * 1024 {
        return None;
    }
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
    let target = if let Some(exports) = manifest.get("exports") {
        package_manifest_export_target(exports, subpath, 0)?
    } else if subpath.is_empty() {
        manifest
            .get("module")
            .and_then(serde_json::Value::as_str)
            .or_else(|| manifest.get("main").and_then(serde_json::Value::as_str))?
            .to_owned()
    } else {
        return None;
    };
    if !target.starts_with("./") || target.contains("\\") || target.contains('\0') {
        return None;
    }
    if target[2..]
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let base = directory.join(target);
    module_candidates_for(base, true)
        .into_iter()
        .filter(|path| installed_javascript_extension(path))
        .filter_map(|path| {
            let canonical = path.canonicalize().ok()?;
            if !canonical.starts_with(&directory) || !canonical.is_file() {
                return None;
            }
            let metadata = fs::metadata(&canonical).ok()?;
            (metadata.len() <= PACKAGE_MODULE_LIMIT).then_some(canonical)
        })
        .find_map(|path| relative(root, &path))
}

#[cfg(test)]
mod tests {
    use super::installed_script;
    use std::fs;

    #[test]
    fn installed_script_resolves_manifest_exports() {
        let root = tempfile::tempdir().unwrap();
        let package = root.path().join("node_modules/pkg-a");
        fs::create_dir_all(package.join("dist/esm")).unwrap();
        fs::write(
            package.join("package.json"),
            r#"{"name":"pkg-a","exports":{".":{"import":"./dist/esm/index.mjs","default":"./dist/esm/index.js"}}}"#,
        )
        .unwrap();
        fs::write(package.join("dist/esm/index.mjs"), "export const x = 1;\n").unwrap();
        fs::create_dir_all(root.path().join("src")).unwrap();
        fs::write(
            root.path().join("src/preview.tsx"),
            "import { x } from 'pkg-a';\n",
        )
        .unwrap();
        let canonical_root = root.path().canonicalize().unwrap();
        assert_eq!(
            installed_script(&canonical_root, "src/preview.tsx", "pkg-a"),
            Some("node_modules/pkg-a/dist/esm/index.mjs".to_owned())
        );
    }
}
