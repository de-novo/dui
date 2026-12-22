//! Owns the built files an execution read and whether they stayed the same.

use super::hashing::file_sha256;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn dependency_file_path(artifact_root: &Path, value: &str) -> Option<String> {
    let path = PathBuf::from(value);
    let path = if path.is_absolute() && path.exists() {
        path
    } else {
        artifact_root.join(value.trim_start_matches('/'))
    };
    path.canonicalize()
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

pub(super) fn collect_execution_dependency_files(
    value: &Value,
    out: &mut std::collections::BTreeSet<String>,
) {
    match value {
        Value::Object(object) => {
            for (key, child) in object {
                if key == "file"
                    && let Some(path) = child.as_str()
                {
                    out.insert(path.to_owned());
                }
                collect_execution_dependency_files(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_execution_dependency_files(child, out);
            }
        }
        _ => {}
    }
}

pub(super) fn hash_execution_dependencies(
    artifact_root: &Path,
    paths: &std::collections::BTreeSet<String>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let mut out = std::collections::BTreeMap::new();
    for value in paths {
        let path = dependency_file_path(artifact_root, value)?;
        let digest = file_sha256(Path::new(&path))?;
        out.insert(path, digest);
    }
    Some(out)
}

fn dependency_time(path: &str) -> Option<u128> {
    Some(
        fs::metadata(path)
            .ok()?
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    )
}

// Only a file consumed by this execution can clear the live edit fence.
// This rejects a known-old build. Timestamps cannot prove build provenance.
pub(super) fn build_after_edit<'a>(
    edit: u128,
    mut paths: impl Iterator<Item = &'a String>,
) -> bool {
    edit == 0
        || paths.any(|path| {
            matches!(
                Path::new(path).extension().and_then(|ext| ext.to_str()),
                Some("js" | "mjs" | "cjs" | "html" | "htm" | "css")
            ) && dependency_time(path).is_some_and(|time| time > edit)
        })
}

pub(super) fn stable_dependencies(
    before: &std::collections::BTreeMap<String, String>,
    after: &std::collections::BTreeMap<String, String>,
    start_ns: u128,
) -> bool {
    before
        .iter()
        .all(|(path, sha)| after.get(path) == Some(sha))
        && after.keys().all(|path| {
            before.contains_key(path) || dependency_time(path).is_some_and(|time| time < start_ns)
        })
}

#[cfg(test)]
mod tests {
    use super::{
        build_after_edit, dependency_time, hash_execution_dependencies, stable_dependencies,
    };
    use std::{collections::BTreeSet, fs};

    #[test]
    fn dependency_checks_reject_stale_changed_and_newly_written_chunks() {
        let dir = tempfile::tempdir().expect("dir");
        let script = dir.path().join("entry.js");
        fs::write(&script, "old").expect("script");
        let mut paths = BTreeSet::from(["entry.js".to_string()]);
        let before = hash_execution_dependencies(dir.path(), &paths).expect("hash");
        let time = dependency_time(before.keys().next().expect("entry")).expect("mtime");
        assert!(!build_after_edit(time, before.keys()));
        assert!(build_after_edit(time - 1, before.keys()));
        assert!(stable_dependencies(&before, &before, time));
        fs::write(dir.path().join("lazy.js"), "chunk").expect("chunk");
        paths.insert("lazy.js".to_string());
        let lazy = hash_execution_dependencies(dir.path(), &paths).expect("lazy");
        assert!(!stable_dependencies(&before, &lazy, 0));
        assert!(stable_dependencies(&before, &lazy, u128::MAX));
        fs::write(&script, "new").expect("rewrite");
        let changed = hash_execution_dependencies(dir.path(), &paths).expect("changed");
        assert!(!stable_dependencies(&before, &changed, u128::MAX));
        fs::remove_file(script).expect("remove");
        assert!(hash_execution_dependencies(dir.path(), &paths).is_none());
    }
}
