//! Finds the selected Next.js app, its App Router routes and the layouts that wrap each page.

use dui_core::nextjs::{NextAppRoute, build_next_route};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

// Source identifiers stay workspace-relative, while routes are relative to the selected app.
pub(super) fn app_root(project: &Path) -> Result<PathBuf, String> {
    let root = project.canonicalize().map_err(|e| e.to_string())?;
    let path = root.join("dui.json");
    if !path.is_file() {
        return Ok(root);
    }
    let config: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let Some(field) = config.get("appRoot") else {
        return Ok(root);
    };
    let relative = Path::new(
        field
            .as_str()
            .ok_or("appRoot must be a relative directory")?,
    );
    if relative.components().any(|c| {
        !matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return Err("appRoot must be inside the mapped workspace".into());
    }
    let selected = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !selected.starts_with(&root) || !selected.is_dir() {
        return Err("appRoot must be a directory inside the mapped workspace".into());
    }
    Ok(selected)
}

fn layout_file_in_dir(project: &Path, dir: &str) -> Option<String> {
    for ext in dui_core::nextjs::APP_ROUTER_EXTENSIONS {
        let candidate = format!("{dir}/layout.{ext}");
        let path = project.join(&candidate);
        if path.is_file() && !path.is_symlink() {
            return Some(candidate);
        }
    }
    None
}

pub(super) fn layout_chain(project: &Path, page_file: &str, app: &Path) -> Vec<String> {
    let Some(root) = project.canonicalize().ok() else {
        return Vec::new();
    };
    let Some(selected) = app.canonicalize().ok() else {
        return Vec::new();
    };
    let Some(prefix) = selected.strip_prefix(&root).ok() else {
        return Vec::new();
    };
    let Some(relative) = Path::new(page_file)
        .strip_prefix(prefix)
        .ok()
        .and_then(Path::to_str)
    else {
        return Vec::new();
    };
    let (base, rest) = if let Some(rest) = relative.strip_prefix("src/app/") {
        ("src/app", rest)
    } else if let Some(rest) = relative.strip_prefix("app/") {
        ("app", rest)
    } else {
        return Vec::new();
    };
    let base = prefix.join(base).to_string_lossy().replace('\\', "/");
    let mut dirs = vec![base.to_owned()];
    let mut current = base.to_owned();
    let segments: Vec<&str> = rest.split('/').collect();
    for segment in &segments[..segments.len().saturating_sub(1)] {
        current.push('/');
        current.push_str(segment);
        dirs.push(current.clone());
    }
    dirs.into_iter()
        .filter_map(|dir| layout_file_in_dir(project, &dir))
        .collect()
}

pub(super) fn route_entries_for_app(
    project: &Path,
    app: &Path,
    routes: &[NextAppRoute],
) -> (Vec<PathBuf>, BTreeMap<String, Vec<String>>) {
    let mut entries = BTreeSet::new();
    let mut chains = BTreeMap::new();
    for route in routes {
        let file_name = Path::new(&route.file)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !dui_core::nextjs::is_app_router_page_file(file_name) || chains.contains_key(&route.file)
        {
            continue;
        }
        let layouts = layout_chain(project, &route.file, app);
        for file in layouts.iter().chain(std::iter::once(&route.file)) {
            entries.insert(file.clone());
        }
        chains.insert(route.file.clone(), layouts);
    }
    // Put root layouts first so document style and theme evidence are extracted before page-only modules.
    let mut entries: Vec<String> = entries.into_iter().collect();
    entries.sort_by(|a, b| {
        let depth = |path: &String| path.matches('/').count();
        depth(a).cmp(&depth(b)).then(a.cmp(b))
    });
    (entries.into_iter().map(PathBuf::from).collect(), chains)
}

pub(super) fn route_entries(
    project: &Path,
    routes: &[NextAppRoute],
) -> (Vec<PathBuf>, BTreeMap<String, Vec<String>>) {
    let Ok(app) = app_root(project) else {
        return (Vec::new(), BTreeMap::new());
    };
    route_entries_for_app(project, &app, routes)
}

pub(crate) fn discover_app_routes(project: &Path) -> Vec<NextAppRoute> {
    app_root(project).map_or_else(|_| Vec::new(), |app| discover_in_app(project, &app))
}

pub(crate) struct LayoutAppDiscovery {
    pub app_dir: PathBuf,
    pub routes: Vec<NextAppRoute>,
    pub entries: Vec<PathBuf>,
}

pub(crate) fn discover_for_layout_entry(
    project_dir: &Path,
    source_root: &Path,
    member_entry: &str,
) -> Option<LayoutAppDiscovery> {
    let (app_subpath, router_subpath) =
        dui_core::nextjs::parse_app_router_root_layout(member_entry)?;
    let app_dir = if app_subpath.is_empty() {
        project_dir.to_path_buf()
    } else {
        project_dir.join(&app_subpath)
    };
    let router_dir = project_dir.join(&router_subpath);
    let routes = discover_in_router_dir(source_root, &app_dir, &router_dir);
    if routes.is_empty() {
        return None;
    }
    let (entries, _) = route_entries_for_app(source_root, &app_dir, &routes);
    if entries.is_empty() {
        return None;
    }
    Some(LayoutAppDiscovery {
        app_dir,
        routes,
        entries,
    })
}

pub(crate) fn discover_root_layout_entry(project: &Path) -> Option<PathBuf> {
    let root = project.canonicalize().ok()?;
    for router_dir_name in ["app", "src/app"] {
        let router_dir = root.join(router_dir_name);
        if !router_dir.is_dir() {
            continue;
        }
        let Ok(canonical_router) = router_dir.canonicalize() else {
            continue;
        };
        if !canonical_router.starts_with(&root) {
            continue;
        }
        let Some(layout_rel) = layout_file_in_dir(&root, router_dir_name) else {
            continue;
        };
        let routes = discover_in_router_dir(&root, &root, &router_dir);
        if !routes.is_empty() {
            return Some(PathBuf::from(layout_rel));
        }
    }
    None
}

fn discover_in_router_dir(source_root: &Path, app: &Path, router_dir: &Path) -> Vec<NextAppRoute> {
    let Ok(project_root) = source_root.canonicalize() else {
        return Vec::new();
    };
    let Ok(selected) = app.canonicalize() else {
        return Vec::new();
    };
    if !selected.starts_with(&project_root) || !router_dir.is_dir() {
        return Vec::new();
    }
    // Nested symlinks are skipped below. This initial directory is enqueued
    // first, so a link that resolves outside the selection must not be walked.
    let Ok(canonical) = router_dir.canonicalize() else {
        return Vec::new();
    };
    if !canonical.starts_with(&selected) {
        return Vec::new();
    }
    let mut routes = Vec::new();
    let mut stack = vec![router_dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = fs::read_dir(&cur) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for path in children {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file()
                && let Ok(rel) = path.strip_prefix(&selected)
            {
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                if let Ok(source) = fs::read_to_string(&path)
                    && let Some(mut route) = build_next_route(&rel_str, &source)
                    && let Ok(workspace_file) = path.strip_prefix(&project_root)
                {
                    route.file = workspace_file.to_string_lossy().replace('\\', "/");
                    routes.push(route);
                }
            }
        }
    }
    routes.sort_by(|a, b| a.path.cmp(&b.path).then(a.file.cmp(&b.file)));
    routes
}

pub(super) fn discover_in_app(project: &Path, app: &Path) -> Vec<NextAppRoute> {
    let Ok(selected) = app.canonicalize() else {
        return Vec::new();
    };
    let mut routes = Vec::new();
    for candidate in ["app", "src/app"] {
        let dir = selected.join(candidate);
        routes.extend(discover_in_router_dir(project, &selected, &dir));
    }
    routes.sort_by(|a, b| a.path.cmp(&b.path).then(a.file.cmp(&b.file)));
    routes
}

#[cfg(test)]
mod tests {
    use super::discover_app_routes;
    use std::fs;

    #[test]
    fn initial_router_symlink_outside_the_selection_is_not_a_route() {
        let tmp = tempfile::tempdir().expect("workspace");
        let outside = tempfile::tempdir().expect("outside");
        let root = tmp.path();
        let app = root.join("products/library");
        fs::create_dir_all(app.join("app/tickets")).expect("tickets");
        fs::write(
            app.join("app/tickets/page.tsx"),
            "export default function Tickets() { return <main>Tickets</main> }",
        )
        .expect("tickets page");
        fs::create_dir_all(outside.path().join("orders")).expect("outside orders");
        fs::write(
            outside.path().join("orders/page.tsx"),
            "export default function Outside() { return <main>OUTSIDE-ROUTE</main> }",
        )
        .expect("outside page");
        fs::create_dir_all(app.join("src")).expect("src");
        std::os::unix::fs::symlink(outside.path(), app.join("src/app")).expect("escape link");
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(
            routes
                .iter()
                .map(|route| route.path.as_str())
                .collect::<Vec<_>>(),
            ["/tickets"]
        );
        assert_eq!(routes[0].file, "products/library/app/tickets/page.tsx");
    }

    #[test]
    fn initial_router_symlink_inside_the_selection_keeps_the_route() {
        let tmp = tempfile::tempdir().expect("workspace");
        let root = tmp.path();
        let app = root.join("products/library");
        fs::create_dir_all(app.join("real/orders")).expect("real orders");
        fs::write(
            app.join("real/orders/page.tsx"),
            "export default function Orders() { return <main>INSIDE</main> }",
        )
        .expect("inside page");
        fs::create_dir_all(app.join("src")).expect("src");
        std::os::unix::fs::symlink("../real", app.join("src/app")).expect("inside link");
        fs::write(root.join("dui.json"), r#"{"appRoot":"products/library"}"#).expect("profile");
        let routes = discover_app_routes(root);
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].path, "/orders");
        assert_eq!(routes[0].file, "products/library/src/app/orders/page.tsx");
    }
}
