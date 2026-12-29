//! Resolved URLs from the type blocks that the official routers generate, for example
//! `export interface FileRoutesByTo { '/sign-in': … }` or React Router's `pages: { … }`.
//! No file name or route group convention is reimplemented here.
use super::{Route, read_text, relative};
use regex::Regex;
use std::path::Path;

/// Whether an official registry lists the routes.
pub(super) fn read(
    root: &Path,
    app: &Path,
    files: &[String],
    routes: &mut Vec<Route>,
) -> Result<bool, String> {
    let tree = files
        .iter()
        .filter(|file| {
            let name = Path::new(file).file_name();
            name.is_some_and(|name| name == "routeTree.gen.ts" || name == "routeTree.gen.tsx")
        })
        .map(|file| (app.join(file), r"(?-u:\b)interface\s+FileRoutesByTo\s*\{"));
    let register = app.join(".react-router/types/+register.ts");
    let pages = register
        .is_file()
        .then_some((register, r"(?-u:\b)pages\s*:\s*\{"));
    let mut registered = false;
    for (path, anchor) in tree.chain(pages) {
        let source = relative(root, &path);
        for pattern in keys(&read_text(&path)?, anchor)? {
            registered = true;
            routes.push(Route {
                pattern,
                source: source.clone(),
            });
        }
    }
    Ok(registered)
}

fn keys(source: &str, anchor: &str) -> Result<Vec<String>, String> {
    let anchor = Regex::new(anchor).map_err(|e| e.to_string())?;
    let key = Regex::new(r#"^\s*(?:'(/[^'"]*)'|"(/[^'"]*)")\s*:"#).map_err(|e| e.to_string())?;
    let Some(open) = anchor.find(source) else {
        return Ok(Vec::new());
    };
    let body = &source[open.end()..];
    let mut depth = 1_usize;
    let end = body.char_indices().find_map(|(at, ch)| {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(at)
    });
    let Some(end) = end else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    let mut level = 0_usize;
    for line in body[..end].split('\n') {
        if level == 0
            && let Some(hit) = key.captures(line)
            && let Some(path) = hit.get(1).or_else(|| hit.get(2))
        {
            found.push(path.as_str().to_owned());
        }
        for ch in line.chars() {
            match ch {
                '{' => level += 1,
                '}' => level = level.saturating_sub(1),
                _ => {}
            }
        }
    }
    Ok(found)
}
