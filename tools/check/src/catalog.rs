//! Enforce one exact version per registry package, including overrides in nested locks.
use crate::Result;
use regex::Regex;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const GROUPS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

fn local(s: &str) -> bool {
    s.starts_with("file:") || s.starts_with('$')
}

fn lock_matches(manifest: &Value, lock: &Value) -> bool {
    let Some(packages) = lock["packages"].as_object() else {
        return false;
    };
    let empty = serde_json::Map::new();
    let root = &lock["packages"][""];
    for group in GROUPS {
        let versions = manifest[group].as_object().unwrap_or(&empty);
        if root[group].as_object().unwrap_or(&empty) != versions {
            return false;
        }
        for (name, v) in versions {
            if !v.as_str().is_some_and(local)
                && lock["packages"][format!("node_modules/{name}")]["version"] != *v
            {
                return false;
            }
        }
    }
    for (key, pkg) in packages {
        let name = key.rsplit("node_modules/").next().unwrap_or(key);
        if let Some(v) = manifest["overrides"][name].as_str()
            && !local(v)
            && pkg["version"] != v
        {
            return false;
        }
    }
    true
}

fn read(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(
        &fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
    )?)
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> Result {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == "node_modules" {
            continue;
        }
        if entry.file_type()?.is_dir() {
            collect(&entry.path(), files)?;
        } else if entry.file_name() == "package.json" {
            files.push(entry.path())
        }
    }
    Ok(())
}

fn check_lock(dir: &Path, manifest: &Value, write: bool, errors: &mut Vec<String>) -> Result {
    let lock = dir.join("package-lock.json");
    if lock.exists() && lock_matches(manifest, &read(&lock)?) {
        return Ok(());
    }
    if !write {
        errors.push(format!("{}: run npm run deps:sync", lock.display()));
        return Ok(());
    }
    let npm = env::var_os("npm_execpath").ok_or("Run npm run deps:sync to update lockfiles")?;
    let status = Command::new(env::var_os("npm_node_execpath").unwrap_or_else(|| "node".into()))
        .arg(npm)
        .args([
            "install",
            "--package-lock-only",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
        ])
        .current_dir(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        })
        .status()?;
    if !status.success() || !lock_matches(manifest, &read(&lock)?) {
        return Err(format!("{}: version mismatch after npm install", lock.display()).into());
    }
    Ok(())
}

pub fn check(write: bool) -> Result {
    let catalog = read(Path::new("dependency-catalog.json"))?;
    let mut unused = BTreeSet::new();
    let exact = Regex::new(r"^[0-9]+\.[0-9]+\.[0-9]+(?:-[a-zA-Z0-9_.-]+)?(?:\+[a-zA-Z0-9_.-]+)?$")?;
    for (name, v) in catalog.as_object().ok_or("expected a dependency catalog")? {
        if !v.as_str().is_some_and(|s| exact.is_match(s)) {
            return Err(
                format!("dependency-catalog.json: expected an exact version for {name}").into(),
            );
        }
        unused.insert(name.as_str());
    }
    let mut files = vec![
        PathBuf::from("package.json"),
        PathBuf::from("site/package.json"),
    ];
    for dir in ["adapters", "apps", "fixtures", "packages"] {
        collect(Path::new(dir), &mut files)?
    }
    files[2..].sort();
    let mut members = BTreeSet::new();
    let mut errors = vec![];
    // A workspace member can sort before its parent manifest.
    for file in &files {
        let dir = file.parent().ok_or("missing manifest directory")?;
        let manifest = read(file)?;
        for pattern in manifest["workspaces"].as_array().into_iter().flatten() {
            let glob = dir
                .join(pattern.as_str().ok_or("expected workspace pattern")?)
                .join("package.json");
            for member in glob::glob(&glob.to_string_lossy())? {
                members.insert(member?);
            }
        }
    }
    for file in &files {
        let dir = file.parent().ok_or("missing manifest directory")?;
        let mut manifest = read(file)?;
        let mut changed = false;
        for group in GROUPS.into_iter().chain(["overrides"]) {
            let Some(versions) = manifest.get_mut(group).and_then(Value::as_object_mut) else {
                continue;
            };
            for (name, v) in versions {
                let current = v.as_str().ok_or("expected version string")?;
                if local(current) {
                    continue;
                }
                let version = catalog[name.as_str()].as_str().ok_or_else(|| {
                    format!("{}: add {name} to dependency-catalog.json", file.display())
                })?;
                unused.remove(name.as_str());
                if current != version {
                    if !write {
                        errors.push(format!(
                            "{}: {group}.{name} is {current}, expected {version}",
                            file.display()
                        ))
                    }
                    *v = version.into();
                    changed = true;
                }
            }
        }
        if changed && write {
            let text = fs::read_to_string(file)?;
            fs::write(file, sync(&text, &manifest)?)?;
        }
        if !members.contains(file) {
            check_lock(dir, &manifest, write, &mut errors)?
        }
    }
    if !unused.is_empty() {
        errors.push(format!(
            "Unused dependency catalog entries: {}",
            unused.into_iter().collect::<Vec<_>>().join(", ")
        ))
    }
    if !errors.is_empty() {
        return Err(errors.join("\n").into());
    }
    println!(
        "Dependency catalog matches {} npm manifests and lockfiles.",
        files.len()
    );
    Ok(())
}

#[test]
fn checks_nested_overrides_but_skips_local_references() {
    use serde_json::json;
    let manifest =
        json!({"dependencies":{"local":"file:here","a":"1.0.0"},"overrides":{"b":"2.0.0"}});
    let mut lock = json!({"packages":{"":{"dependencies":manifest["dependencies"]},"node_modules/a":{"version":"1.0.0"},"node_modules/a/node_modules/b":{"version":"2.0.0"}}});
    assert!(lock_matches(&manifest, &lock));
    lock["packages"]["node_modules/a/node_modules/b"]["version"] = "3.0.0".into();
    assert!(!lock_matches(&manifest, &lock));
}

// Update just version literals. Pretty-printing a Value would reorder the manifest,
// including key order in exports, which affects Node resolution.
fn sync(text: &str, manifest: &Value) -> Result<String> {
    use serde_json::value::RawValue;
    use std::collections::BTreeMap;
    let root: BTreeMap<String, &RawValue> = serde_json::from_str(text)?;
    let mut edits = vec![];
    for group in GROUPS.into_iter().chain(["overrides"]) {
        let Some(raw) = root.get(group) else { continue };
        let deps: BTreeMap<String, &RawValue> = serde_json::from_str(raw.get())?;
        for (key, raw) in deps {
            let new = &manifest[group][&key];
            if serde_json::from_str::<Value>(raw.get())? != *new {
                // Borrowed RawValue spans refer to the input buffer.
                let start = raw.get().as_ptr() as usize - text.as_ptr() as usize;
                edits.push((start, raw.get().len(), new.to_string()));
            }
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = text.to_owned();
    for (start, len, value) in edits {
        out.replace_range(start..start + len, &value);
    }
    Ok(out)
}

#[test]
fn sync_keeps_conditional_export_order() -> Result {
    let text = r#"{"exports":{"node":"1","default":"2"},"dependencies":{"a":"1"}}"#;
    let mut manifest: Value = serde_json::from_str(text)?;
    manifest["dependencies"]["a"] = "3".into();
    assert_eq!(
        sync(text, &manifest)?,
        text.replace(r#""a":"1""#, r#""a":"3""#)
    );
    Ok(())
}
