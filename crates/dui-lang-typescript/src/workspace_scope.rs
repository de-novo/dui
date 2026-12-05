//! Identify local package members from the package manager's declared workspace.
//! Unsupported membership patterns never extend the selected source boundary.
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

fn bounded_file(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    (meta.is_file() && meta.len() <= 1024 * 1024).then(|| fs::read_to_string(path).ok())?
}

fn pnpm_patterns(input: &str) -> Option<Vec<String>> {
    let mut found = false;
    let mut in_packages = false;
    let mut out = Vec::new();
    for raw in input.lines() {
        let line = raw.split('#').next()?.trim_end();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            in_packages = line == "packages:";
            if in_packages {
                if found {
                    return None;
                }
                found = true;
            }
            continue;
        }
        if in_packages {
            let value = line.trim_start().strip_prefix("- ")?.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
                .unwrap_or(value);
            out.push(value.to_owned());
        }
    }
    found.then_some(out)
}

fn patterns(dir: &Path) -> Option<Vec<String>> {
    let pnpm = dir.join("pnpm-workspace.yaml");
    let values = if pnpm.exists() {
        pnpm_patterns(&bounded_file(&pnpm)?)?
    } else {
        let manifest: Value =
            serde_json::from_str(&bounded_file(&dir.join("package.json"))?).ok()?;
        let workspaces = manifest.get("workspaces")?;
        workspaces
            .get("packages")
            .unwrap_or(workspaces)
            .as_array()?
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?
    };
    values
        .iter()
        .all(|pattern| {
            pattern.split('/').all(|part| {
                part == "*"
                    || (!part.is_empty()
                        && part != "node_modules"
                        && !part.starts_with('.')
                        && part.bytes().all(|c| {
                            c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'@')
                        }))
            })
        })
        .then_some(values)
}

fn is_declared_member(dir: &Path, member: &Path, patterns: &[String]) -> bool {
    let Ok(parts) = member.strip_prefix(dir) else {
        return false;
    };
    patterns.iter().any(|pattern| {
        let mut parts = parts.iter();
        pattern.split('/').all(|segment| {
            parts.next().is_some_and(|p| {
                let Some(name) = p.to_str() else { return false };
                (segment == "*" && !name.starts_with('.') && name != "node_modules")
                    || name == segment
            })
        }) && parts.next().is_none()
    })
}

/// Model paths use the nearest workspace only when its manifest explicitly includes this package.
pub fn source_workspace(project: &Path) -> Option<PathBuf> {
    let project = project.canonicalize().ok()?;
    bounded_file(&project.join("package.json"))?;
    for dir in project.ancestors() {
        if dir.join("pnpm-workspace.yaml").exists()
            || bounded_file(&dir.join("package.json"))
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .is_some_and(|m| m.get("workspaces").is_some())
        {
            return is_declared_member(dir, &project, &patterns(dir)?).then(|| dir.to_owned());
        }
        if dir.join(".git").exists() || dir.file_name().is_some_and(|p| p == "node_modules") {
            break;
        }
    }
    None
}

pub(super) fn declared_packages(root: &Path) -> BTreeMap<String, Option<PathBuf>> {
    fn collect(root: &Path) -> Option<BTreeMap<String, Option<PathBuf>>> {
        let mut names: BTreeMap<String, Option<PathBuf>> = BTreeMap::new();
        let mut visits = 0usize;
        for pattern in patterns(root)? {
            let mut dirs = vec![root.to_owned()];
            for segment in pattern.split('/') {
                let mut next = Vec::new();
                for parent in dirs {
                    if segment == "*" {
                        let Ok(entries) = fs::read_dir(&parent) else {
                            continue;
                        };
                        for entry in entries {
                            let entry = entry.ok()?;
                            visits += 1;
                            if visits > 8192 {
                                return None;
                            }
                            if entry.file_type().ok()?.is_dir()
                                && !entry.file_name().to_string_lossy().starts_with('.')
                                && entry.file_name() != "node_modules"
                            {
                                next.push(entry.path());
                            }
                        }
                    } else {
                        let child = parent.join(segment);
                        if fs::symlink_metadata(&child).is_ok_and(|m| m.is_dir()) {
                            next.push(child);
                        }
                    }
                }
                dirs = next;
            }
            for dir in dirs {
                let Some(body) = bounded_file(&dir.join("package.json")) else {
                    continue;
                };
                let manifest: Value = serde_json::from_str(&body).ok()?;
                let Some(name) = manifest["name"].as_str() else {
                    continue;
                };
                names
                    .entry(name.to_owned())
                    .and_modify(|found| {
                        if found.as_ref() != Some(&dir) {
                            *found = None;
                        }
                    })
                    .or_insert(Some(dir));
            }
        }
        Some(names)
    }
    collect(root).unwrap_or_default()
}
