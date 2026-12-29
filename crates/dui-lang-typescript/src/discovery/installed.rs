//! Read installed package manifests and the declared npm aliases without
//! executing compiler or project code.
use super::manifest;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const DEPENDENCY_FIELDS: [&str; 3] = ["dependencies", "devDependencies", "optionalDependencies"];

pub(super) fn alias_declarations(roots: &[PathBuf]) -> Vec<Value> {
    // JavaScript compares strings by UTF-16 code units.
    let mut aliases = BTreeMap::<Vec<u16>, Value>::new();
    for root in roots {
        let path = root.join("package.json");
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let Ok(manifest) = manifest::object(&text) else {
            continue;
        };
        for field in DEPENDENCY_FIELDS {
            let Some(raw) = manifest.get(field) else {
                continue;
            };
            let Ok(dependencies) = manifest::object(raw.get()) else {
                continue;
            };
            for (specifier, spec) in dependencies {
                let Ok(spec) = serde_json::from_str::<String>(spec.get()) else {
                    continue;
                };
                if !spec.starts_with("npm:typescript@") {
                    continue;
                }
                aliases
                    .entry(specifier.encode_utf16().collect())
                    .or_insert_with(|| {
                        json!({
                            "kind": "alias",
                            "specifier": specifier,
                            "dependencySpec": spec,
                            "dependencyField": field,
                            "declaringManifest": path,
                        })
                    });
            }
        }
    }
    aliases.into_values().collect()
}

fn safe_name(name: &str) -> bool {
    let expected = if name.starts_with('@') { 2 } else { 1 };
    name.split('/').count() == expected
        && name.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                // A drive prefix can replace the parent of a Windows path.
                && !matches!(part.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
                && !part.chars().any(|c| {
                    matches!(c, '\\' | '\0' | '\u{feff}') || (c.is_whitespace() && c != '\u{85}')
                })
        })
}

pub(super) fn stable(version: &str, major: &str) -> bool {
    let mut parts = version.split('.');
    let numeric = |part: &str| {
        !part.is_empty()
            && (part.len() == 1 || !part.starts_with('0'))
            && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    parts.next() == Some(major)
        && parts.next().is_some_and(numeric)
        && parts.next().is_some_and(numeric)
        && parts.next().is_none()
}

fn reject(mut candidate: Value, reason: String) -> Value {
    candidate["status"] = json!("rejected");
    candidate["reason"] = json!(reason);
    candidate
}

pub(super) fn evaluate(root: &Path, mut candidate: Value) -> Value {
    for field in [
        "directory",
        "packageJson",
        "manifest",
        "name",
        "version",
        "reason",
    ] {
        candidate[field] = Value::Null;
    }
    candidate["stableTypeScript7"] = json!(false);
    candidate["stableTypeScript6"] = json!(false);
    candidate["status"] = json!("missing");

    let specifier = candidate["specifier"].as_str().unwrap_or_default();
    if !safe_name(specifier) {
        let reason = format!(
            "dependency name {} is not a safe npm package name",
            candidate["specifier"]
        );
        return reject(candidate, reason);
    }

    let found = root.ancestors().find_map(|base| {
        let directory = base.join("node_modules").join(specifier);
        let path = directory.join("package.json");
        let bytes = fs::read(&path).ok()?;
        (!bytes.is_empty()).then_some((directory, path, bytes))
    });
    let Some((directory, path, bytes)) = found else {
        candidate["reason"] = json!("no installed package directory found through Node resolution");
        return candidate;
    };
    candidate["directory"] = json!(directory);
    candidate["packageJson"] = json!(path);

    let manifest = match manifest::public(&bytes) {
        Ok(manifest) => manifest,
        Err(error) => {
            return reject(
                candidate,
                format!("installed package manifest cannot be read: SyntaxError: {error}"),
            );
        }
    };
    candidate["manifest"] = manifest.clone();
    let name = manifest["name"].as_str();
    let version = manifest["version"].as_str();
    candidate["name"] = json!(name);
    candidate["version"] = json!(version);

    let six = version.is_some_and(|value| stable(value, "6"));
    if name != Some("typescript") {
        if candidate["kind"] == "direct" && name == Some("@typescript/typescript6") && six {
            candidate["typeScript6CompatibilityWrapper"] = json!(true);
            candidate["stableTypeScript6"] = json!(true);
            candidate["status"] = json!("valid");
            return candidate;
        }
        let reason = format!(
            "installed package declares name {}, not \"typescript\"",
            candidate["name"]
        );
        return reject(candidate, reason);
    }

    let seven = version.is_some_and(|value| stable(value, "7"));
    candidate["stableTypeScript7"] = json!(seven);
    candidate["stableTypeScript6"] = json!(six);
    if !seven {
        let version = version.unwrap_or("unavailable");
        let detail = if version.contains('-') {
            "is a prerelease, not a stable TypeScript 7.x release"
        } else {
            "is not a stable TypeScript 7.x release"
        };
        return reject(
            candidate,
            format!("installed package version {version} {detail}"),
        );
    }
    candidate["status"] = json!("valid");
    candidate
}
