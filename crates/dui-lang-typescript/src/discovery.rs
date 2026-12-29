//! Filesystem discovery of the project's official TypeScript compiler.
//!
//! Discovery reads installed manifests without executing package code.
//! The caller remains responsible for loading or invoking the official compiler.

use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io,
    path::{Component, Path, PathBuf},
};

mod installed;
mod manifest;
#[cfg(test)]
mod tests;

use installed::{alias_declarations, evaluate};

/// The version reported by the compiler must also be a stable release.
pub fn supported_cli_version(version: &str) -> bool {
    installed::stable(version, "7") || installed::stable(version, "6")
}

const AMBIGUOUS: &str = "project has multiple official stable TypeScript 7.x compiler candidates; failing closed instead of choosing one";
const REQUIRE_SEVEN: &str = "project requires official stable TypeScript 7.x";
const REQUIRE_COMPATIBLE: &str = "project requires official stable TypeScript 7.x, or a direct official stable TypeScript 6.x compatibility install";

/// Options corresponding to the shared compiler discovery entry point.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiscoveryOptions<'a> {
    pub allow_typescript6: bool,
    /// Ordered declaration roots. An empty slice uses the resolution root.
    pub dependency_roots: &'a [&'a Path],
}

/// Return the discovery driver's JSON result, including candidate diagnostics
/// and provenance. Missing or invalid packages are reported in the result.
pub fn discover_typescript_compiler(
    root: &Path,
    options: DiscoveryOptions<'_>,
) -> io::Result<Value> {
    let root = resolve(root)?;
    let direct = evaluate(
        &root,
        json!({
            "kind": "direct",
            "specifier": "typescript",
            "dependencySpec": null,
            "dependencyField": null,
            "declaringManifest": root.join("package.json"),
        }),
    );
    let mut candidates = vec![direct];
    if candidates[0]["stableTypeScript7"] == true {
        return Ok(finish(candidates, Some(0), None));
    }

    let mut roots = Vec::new();
    let mut seen = BTreeSet::new();
    if options.dependency_roots.is_empty() {
        roots.push(root.clone());
    } else {
        for path in options.dependency_roots {
            let path = resolve(path)?;
            if seen.insert(path.clone()) {
                roots.push(path);
            }
        }
    }
    for declaration in alias_declarations(&roots) {
        candidates.push(evaluate(&root, declaration));
    }

    let valid: Vec<usize> = candidates
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(index, candidate)| (candidate["stableTypeScript7"] == true).then_some(index))
        .collect();

    match valid.as_slice() {
        [index] => Ok(finish(candidates, Some(*index), None)),
        [] if options.allow_typescript6 && candidates[0]["stableTypeScript6"] == true => {
            Ok(finish(candidates, Some(0), None))
        }
        [] => {
            let prefix = if options.allow_typescript6 {
                REQUIRE_COMPATIBLE
            } else {
                REQUIRE_SEVEN
            };
            Ok(finish(candidates, None, Some(("unavailable", prefix))))
        }
        _ => {
            for index in valid {
                candidates[index]["status"] = json!("ambiguous");
            }
            Ok(finish(candidates, None, Some(("ambiguous", AMBIGUOUS))))
        }
    }
}

/// Match path.resolve without dereferencing project or package symlinks.
fn resolve(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut result = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                result.push(component.as_os_str());
            }
        }
    }
    if result.to_str().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "compiler discovery requires UTF-8 paths",
        ));
    }
    Ok(result)
}

fn diagnostic(candidate: &Value) -> Option<String> {
    let status = candidate["status"].as_str()?;
    if status == "selected" {
        return None;
    }
    let directory = candidate["directory"].as_str().unwrap_or("unresolved");
    let label = if candidate["kind"] == "alias" {
        format!(
            "candidate npm alias {} at {directory}",
            candidate["specifier"]
        )
    } else {
        format!("candidate typescript at {directory}")
    };
    let version = candidate["version"].as_str().unwrap_or_default();
    if status == "ambiguous" {
        return Some(format!(
            "{label}: stable TypeScript {version} is one of several valid candidates"
        ));
    }
    if candidate["typeScript6CompatibilityWrapper"] == true {
        return Some(format!(
            "{label}: officially published TypeScript 6 compatibility install {version} is not a stable TypeScript 7.x release"
        ));
    }
    if status == "valid" {
        return None;
    }
    let reason = candidate["reason"].as_str().unwrap_or("rejected");
    Some(format!("{label}: {reason}"))
}

fn provenance(candidate: &Value) -> Value {
    let resolution = if candidate["kind"] == "alias" {
        "npm-alias"
    } else {
        "typescript-package"
    };
    json!({
        "packageDirectory": candidate["directory"],
        "packageManifest": candidate["packageJson"],
        "packageName": candidate["name"],
        "packageVersion": candidate["version"],
        "resolution": resolution,
        "dependencyName": candidate["specifier"],
        "dependencySpec": candidate["dependencySpec"],
        "dependencyField": candidate["dependencyField"],
        "declaringManifest": candidate["declaringManifest"],
    })
}

fn finish(
    mut candidates: Vec<Value>,
    selected: Option<usize>,
    failure: Option<(&str, &str)>,
) -> Value {
    if let Some(index) = selected {
        candidates[index]["status"] = json!("selected");
        candidates[index]["reason"] = Value::Null;
    }
    for candidate in &mut candidates {
        if candidate["directory"].is_string() {
            candidate["provenance"] = provenance(candidate);
        }
    }
    let diagnostics: Vec<String> = candidates.iter().filter_map(diagnostic).collect();
    let (status, reason) = match failure {
        Some((status, prefix)) => {
            let reason = if diagnostics.is_empty() {
                prefix.to_owned()
            } else {
                format!("{prefix}; {}", diagnostics.join("; "))
            };
            (status, Some(reason))
        }
        None => ("selected", None),
    };
    let compiler = selected.map(|index| &candidates[index]);
    let mut result = json!({
        "status": status,
        "compiler": compiler,
        "candidates": candidates,
        "diagnostics": diagnostics,
        "reason": reason,
    });
    if let Some(compiler) = compiler {
        result["compilerProvenance"] = compiler["provenance"].clone();
    }
    result
}

/// Public discovery evidence excludes package manifests and private loader fields.
pub fn evidence(discovery: &Value, include_candidates: bool) -> Value {
    let mut result = json!({
        "status": discovery["status"],
        "reason": discovery["reason"],
        "diagnostics": discovery["diagnostics"],
    });
    if include_candidates {
        result["candidates"] = Value::Array(
            discovery["candidates"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|candidate| {
                    let mut row = json!({});
                    for field in [
                        "kind",
                        "specifier",
                        "dependencySpec",
                        "dependencyField",
                        "directory",
                        "name",
                        "version",
                        "status",
                        "reason",
                    ] {
                        row[field] = candidate[field].clone();
                    }
                    row
                })
                .collect(),
        );
    }
    result
}

/// Minimal inputs for the live Node loader. Prefer the package's stable
/// subpaths and leave absent exports unresolved, including for npm aliases.
pub fn loader(discovery: &Value) -> Value {
    let compiler = &discovery["compiler"];
    if compiler.is_null() {
        return Value::Null;
    }
    let exports = &compiler["manifest"]["exports"];
    let mut api = json!({});
    for part in ["sync", "ast"] {
        let specifier = [part.to_owned(), format!("unstable/{part}")]
            .into_iter()
            .find(|path| exports.get(format!("./{path}")).is_some())
            .map(|path| format!("typescript/{path}"));
        api[part] = json!(specifier);
    }
    json!({"directory":compiler["directory"],"version":compiler["version"],"api":api})
}
