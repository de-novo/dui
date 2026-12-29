//! A generated name binds the component. Only its declared URL names the screen.
use regex::Regex;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::LazyLock,
};

#[derive(Debug, Clone)]
pub(super) struct Route {
    pub name: String,
    pub path: String,
    pub file: Option<String>,
}

fn concrete(path: &str) -> bool {
    !path.starts_with("//")
        && !path.contains(['\\', '?', '#', '[', ':', '*'])
        && !path.split('/').any(|s| matches!(s, "." | ".."))
}

fn expected_file(name: &str) -> Option<String> {
    if name == "/" {
        return Some("src/pages/index.vue".into());
    }
    let parts = name
        .split('/')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if parts
        .iter()
        .any(|s| matches!(*s, "." | "..") || s.contains('\\'))
    {
        return None;
    }
    let index = *parts.last()? != "index" && name.ends_with('/');
    let suffix = if index { "/index" } else { "" };
    Some(format!("src/pages/{}{suffix}.vue", parts.join("/")))
}

static NAMED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)export\s+interface\s+RouteNamedMap\s*\{(.*?)\n\s*\}").expect("route interface")
});
static ROUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"["'](/[^"']*)["']:\s*RouteRecordInfo<\s*["']/[^"']*["'],\s*["'](/[^"']*)["']"#)
        .expect("route record")
});
static FILE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)["']((?:src/)?pages/[^"']+\.vue)["']:\s*\{\s*routes:\s*(.*?)\n\s*views:"#)
        .expect("route file")
});
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"["'](/[^"']*)["']"#).expect("route name"));

pub(super) fn generated(app: &Path) -> std::io::Result<(Option<&'static str>, Vec<Route>)> {
    let Some(file) = [
        "src/types/route-map.d.ts",
        "src/route-map.d.ts",
        "route-map.d.ts",
    ]
    .into_iter()
    .find(|name| app.join(name).exists()) else {
        return Ok((None, vec![]));
    };
    let bytes = fs::read(app.join(file))?;
    let source = String::from_utf8_lossy(&bytes);
    let mut bindings = BTreeMap::<&str, BTreeSet<&str>>::new();
    for (_, [page, names]) in FILE.captures_iter(&source).map(|c| c.extract()) {
        if page.contains('\\') || page.split('/').any(|s| s == "..") {
            continue;
        }
        for (_, [name]) in NAME.captures_iter(names).map(|c| c.extract()) {
            bindings.entry(name).or_default().insert(page);
        }
    }
    let body = NAMED
        .captures(&source)
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    let routes = ROUTE
        .captures_iter(body)
        .map(|c| {
            let (_, [name, path]) = c.extract();
            let expected = expected_file(name);
            let file = match bindings.get(name) {
                None => expected,
                Some(pages) if expected.as_deref().is_some_and(|p| pages.contains(p)) => expected,
                Some(pages) if pages.len() == 1 => pages.first().map(|s| s.to_string()),
                _ => None,
            };
            Route {
                name: name.into(),
                path: path.into(),
                file,
            }
        })
        .collect();
    Ok((Some(file), routes))
}

pub(super) fn screens(routes: &[Route]) -> (BTreeMap<&str, &Route>, Vec<&str>) {
    let mut paths = BTreeMap::<&str, &Route>::new();
    let mut unresolved = Vec::new();
    for route in routes {
        let path = route.path.as_str();
        if unresolved.contains(&path) {
            continue;
        }
        if !concrete(path) {
            unresolved.push(path);
            continue;
        }
        match paths.get(path) {
            None => {
                paths.insert(path, route);
            }
            Some(old) if route.name.strip_suffix('/') == Some(&old.name) => {
                paths.insert(path, route);
            }
            Some(old) if old.name.strip_suffix('/') == Some(&route.name) => {}
            Some(_) => {
                paths.remove(path);
                unresolved.push(path);
            }
        }
    }
    (paths, unresolved)
}

// Replacing the parent with its index preserves the original insertion order.
pub(super) fn ordered<'a>(
    routes: &'a [Route],
    paths: &BTreeMap<&str, &'a Route>,
) -> Vec<&'a Route> {
    let mut seen = BTreeSet::new();
    routes
        .iter()
        .filter(|r| seen.insert(&r.path))
        .filter_map(|r| paths.get(r.path.as_str()).copied())
        .collect()
}
