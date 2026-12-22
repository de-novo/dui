//! Reads the manifests and prerendered documents of a Next.js production build.

use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};

pub(super) const NEXT_EXECUTION_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

fn read_json_object(path: &Path) -> Option<serde_json::Map<String, Value>> {
    serde_json::from_slice::<Value>(&fs::read(path).ok()?)
        .ok()?
        .as_object()
        .cloned()
}

pub(super) fn server_route_entries(app: &Path) -> BTreeMap<String, String> {
    let Some(routes) = read_json_object(&app.join(".next/app-path-routes-manifest.json")) else {
        return BTreeMap::new();
    };
    let Some(entries) = read_json_object(&app.join(".next/server/app-paths-manifest.json")) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (internal, route) in routes {
        let Some(route) = route.as_str() else {
            continue;
        };
        let Some(entry) = entries.get(&internal).and_then(Value::as_str) else {
            continue;
        };
        out.insert(route.to_owned(), format!(".next/server/{entry}"));
    }
    out
}

pub(super) fn official_route_matchers(app: &Path) -> BTreeMap<String, Value> {
    let Some(manifest) = read_json_object(&app.join(".next/routes-manifest.json")) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for key in ["staticRoutes", "dynamicRoutes"] {
        let Some(routes) = manifest.get(key).and_then(Value::as_array) else {
            continue;
        };
        for route in routes {
            let Some(page) = route.get("page").and_then(Value::as_str) else {
                continue;
            };
            if route.get("regex").and_then(Value::as_str).is_some() {
                out.insert(page.to_owned(), route.clone());
            }
        }
    }
    out
}

pub(super) fn route_shell_name(route: &str) -> String {
    let trimmed = route.trim_matches('/');
    if trimmed.is_empty() {
        "index.html".to_owned()
    } else {
        format!("{trimmed}.html")
    }
}
