//! Paths and links inside a site: files, routes and what a link leads to.

use std::path::{Path, PathBuf};

/// Select the conventional static HTML entry, currently only an unambiguous root `index.html`.
pub fn conventional_entry(project: &Path) -> Option<PathBuf> {
    let entry = project.join("index.html");
    entry.is_file().then_some(PathBuf::from("index.html"))
}

pub(super) fn normalize_relative(base_file: &str, target: &str) -> Option<String> {
    let target = target.split(['?', '#']).next()?.trim();
    if target.is_empty()
        || target.starts_with("//")
        || target.starts_with("data:")
        || target.contains("://")
        || target.starts_with("mailto:")
        || target.starts_with("tel:")
    {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if target.starts_with('/') {
        // Static project roots treat a leading slash as the project root.
    } else {
        let mut base: Vec<_> = base_file.split('/').collect();
        base.pop();
        parts = base.into_iter().map(str::to_owned).collect();
    }
    for part in target.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part if !part.contains('\\') => parts.push(part.into()),
            _ => return None,
        }
    }
    if parts.is_empty() || target.ends_with('/') {
        parts.push("index.html".into());
    }
    (!parts.is_empty()).then_some(parts.join("/"))
}

pub(super) fn route_for_file(path: &str) -> String {
    if path == "index.html" {
        "/".into()
    } else if let Some(stripped) = path.strip_suffix("/index.html") {
        format!("/{stripped}/")
    } else {
        format!("/{path}")
    }
}

fn file_for_route(route: &str) -> Option<String> {
    let clean = route.split(['?', '#']).next()?.trim_start_matches('/');
    if clean.is_empty() {
        return Some("index.html".into());
    }
    if clean.ends_with('/') {
        return Some(format!("{clean}index.html"));
    }
    if clean.ends_with(".html") || clean.ends_with(".htm") {
        return Some(clean.into());
    }
    None
}

pub(super) fn safe_project_path(project: &Path, relative: &str) -> Option<PathBuf> {
    if relative.starts_with('/')
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let root = project.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    (path.starts_with(root) && path.is_file()).then_some(path)
}

pub(super) fn project_relative(site_prefix: &str, site_rel: &str) -> String {
    if site_prefix.is_empty() {
        site_rel.to_owned()
    } else {
        format!("{site_prefix}/{site_rel}")
    }
}

pub(super) fn resolve_html_link(
    site_root: &Path,
    base_site_file: &str,
    href: &str,
) -> Option<String> {
    let file = normalize_relative(base_site_file, href)?;
    if file_for_route(&route_for_file(&file)).is_some() {
        return Some(file);
    }
    let last = file.rsplit('/').next().unwrap_or_default();
    if !last.contains('.') {
        for candidate in [
            format!("{file}/index.html"),
            format!("{file}.html"),
            format!("{file}.htm"),
        ] {
            if safe_project_path(site_root, &candidate).is_some() {
                return Some(candidate);
            }
        }
    }
    None
}

pub(super) fn entry_site_relative(
    project: &Path,
    site_root: &Path,
    site_prefix: &str,
    entry: &Path,
) -> Result<String, String> {
    let entry_full = if entry.is_absolute() {
        entry.to_owned()
    } else if site_root.join(entry).is_file() {
        site_root.join(entry)
    } else {
        project.join(entry)
    };
    let entry_full = entry_full.canonicalize().map_err(|e| e.to_string())?;
    if !entry_full.starts_with(site_root) || !entry_full.is_file() {
        return Err(if site_prefix.is_empty() {
            "HTML entry must be inside the project".into()
        } else {
            "HTML entry must be inside the HTML root".into()
        });
    }
    entry_full
        .strip_prefix(site_root)
        .map_err(|e| e.to_string())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}
