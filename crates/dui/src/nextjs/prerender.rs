//! A prerendered page is evidence for one whole path, never a list of
//! independently interchangeable parameter values. No project code runs here.
use super::build_output::{NEXT_EXECUTION_MAX_FILE_BYTES, route_shell_name};
use dui_core::{nextjs::NextAppRoute, route_state::RouteState};
use serde::{Deserialize, Deserializer, de};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_MANIFEST_BYTES: u64 = 8 * 1024 * 1024;
// Discovery retains route metadata. Shell bytes have their own per-file
// and aggregate archive limits. Bound the number of planned screens too.
const MAX_WITNESSES: usize = 4096;

// Serializing into a JSON Value first would silently choose the last entry
// for a duplicate route. Preserve a single owner or reject the manifest.
#[derive(Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
struct UniqueRoutes<T>(#[serde(deserialize_with = "unique_routes")] BTreeMap<String, T>);

fn unique_routes<'de, D, T>(deserializer: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Routes<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Routes<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a unique route map")
        }
        fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut routes = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if routes.insert(key, value).is_some() {
                    return Err(de::Error::custom("duplicate route"));
                }
            }
            Ok(routes)
        }
    }
    deserializer.deserialize_map(Routes(std::marker::PhantomData))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u32,
    routes: UniqueRoutes<Page>,
    #[serde(default)]
    not_found_routes: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    src_route: Option<String>,
    route_type: Option<String>,
    response: Option<String>,
    initial_status: Option<u16>,
    html_size: Option<u64>,
}

fn local_file(app: &Path, relative: &str) -> Result<Option<(PathBuf, u64)>, String> {
    let mut path = app.to_path_buf();
    for component in Path::new(relative).components() {
        let Component::Normal(name) = component else {
            return Err("invalid build path".into());
        };
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_symlink() => return Err("symlink in Next.js build path".into()),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("unreadable Next.js build path".into()),
        }
    }
    let meta = fs::symlink_metadata(&path).map_err(|_| "missing Next.js build file")?;
    Ok(meta.is_file().then_some((path, meta.len())))
}

fn manifest<T: de::DeserializeOwned>(app: &Path, file: &str) -> Result<Option<T>, String> {
    let Some((path, len)) = local_file(app, file)? else {
        return Ok(None);
    };
    if len > MAX_MANIFEST_BYTES {
        return Err(format!("{file} exceeds {MAX_MANIFEST_BYTES} bytes"));
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut data))
        .map_err(|_| format!("cannot read {file}"))?;
    if data.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(format!("{file} exceeds {MAX_MANIFEST_BYTES} bytes"));
    }
    serde_json::from_slice(&data)
        .map(Some)
        .map_err(|_| format!("invalid or ambiguous {file}"))
}

fn segment(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
}

// Recover the exact public source spelling. Groups remain in the internal
// page name, so a stale build from another group cannot satisfy this check.
fn public_pattern(template: &str) -> Option<String> {
    let mut pattern = String::new();
    let mut parameters = BTreeSet::new();
    for part in template.strip_prefix('/')?.split('/') {
        pattern.push('/');
        if let Some(name) = part.strip_prefix(':') {
            if !segment(name) || !parameters.insert(name) {
                return None;
            }
            pattern.push_str(&format!("[{name}]"));
        } else if segment(part) {
            pattern.push_str(part);
        } else {
            return None;
        }
    }
    (!parameters.is_empty()).then_some(pattern)
}

pub(super) fn witnesses(app: &Path, routes: &[NextAppRoute]) -> Result<Vec<RouteState>, String> {
    bounded_witnesses(app, routes, MAX_WITNESSES, MAX_MANIFEST_BYTES)
}

fn bounded_witnesses(
    app: &Path,
    routes: &[NextAppRoute],
    max_witnesses: usize,
    metadata_limit: u64,
) -> Result<Vec<RouteState>, String> {
    if !routes.iter().any(|route| route.is_dynamic) {
        return Ok(Vec::new());
    }
    let Some(paths) = manifest::<UniqueRoutes<String>>(app, ".next/app-path-routes-manifest.json")?
    else {
        return Ok(Vec::new());
    };
    let Some(prerender) = manifest::<Manifest>(app, ".next/prerender-manifest.json")? else {
        return Ok(Vec::new());
    };
    if prerender.version != 4 {
        return Err("unsupported Next.js prerender manifest version".into());
    }

    let mut owners = BTreeMap::new();
    for (internal, public) in paths.0 {
        owners
            .entry(public)
            .and_modify(|owner| *owner = None)
            .or_insert(Some(internal));
    }
    let mut templates = BTreeMap::new();
    for route in routes.iter().filter(|r| r.is_dynamic) {
        let Some(pattern) = public_pattern(&route.path) else {
            continue;
        };
        let Some(Some(internal)) = owners.get(&pattern) else {
            continue;
        };
        let Some((stem, _)) = route.file.rsplit_once('.') else {
            continue;
        };
        if internal.starts_with('/')
            && internal.ends_with("/page")
            && stem
                .strip_suffix(internal)
                .is_some_and(|root| root == "app" || root.ends_with("/app"))
        {
            templates
                .entry(pattern)
                .and_modify(|t| *t = None)
                .or_insert(Some(&route.path));
        }
    }

    let mut result = BTreeSet::new();
    let mut metadata_bytes = 0_u64;
    for (path, page) in prerender.routes.0 {
        let Some(Some(template)) = page.src_route.as_ref().and_then(|s| templates.get(s)) else {
            continue;
        };
        let Some(state) = RouteState::bind(template, &path) else {
            continue;
        };
        if owners.contains_key(&path)
            || prerender.not_found_routes.contains(&path)
            || page.route_type.as_deref().is_some_and(|v| v != "page")
            || page.response.as_deref().is_some_and(|v| v != "complete")
            || page.initial_status.is_some_and(|v| v != 200)
        {
            continue;
        }
        let shell = format!(".next/server/app/{}", route_shell_name(&path));
        let Some((_, size)) = local_file(app, &shell)? else {
            continue;
        };
        if size == 0
            || size > NEXT_EXECUTION_MAX_FILE_BYTES
            || page.html_size.is_some_and(|v| v != size)
        {
            continue;
        }
        // A short manifest entry can repeat a long template with many
        // bindings. Charge the expanded representation before retaining it.
        metadata_bytes += serde_json::to_vec(&state)
            .map_err(|_| "cannot encode Next.js route evidence")?
            .len() as u64;
        if metadata_bytes > metadata_limit {
            return Err(format!(
                "Next.js route evidence exceeds {metadata_limit} bytes"
            ));
        }
        result.insert(state);
        if result.len() > max_witnesses {
            return Err(format!(
                "Next.js prerendered paths exceed the {max_witnesses} witness limit"
            ));
        }
    }
    Ok(result.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::nextjs::build_next_route;
    use serde_json::{Value, json};

    const PATTERN: &str = "/[locale]/products/[id]";
    const PAGE: &str = "/(shop)/[locale]/products/[id]/page";

    fn fixture() -> (tempfile::TempDir, [NextAppRoute; 1]) {
        let root = tempfile::tempdir().expect("tempdir");
        let mut route = build_next_route("src/app/(shop)/[locale]/products/[id]/page.tsx", "")
            .expect("dynamic page");
        route.file = format!("packages/store/{}", route.file);
        fs::create_dir(root.path().join(".next")).expect("build directory");
        put(root.path(), "app-path-routes", json!({(PAGE):PATTERN}));
        (root, [route])
    }

    fn put(root: &Path, name: &str, value: Value) {
        fs::write(
            root.join(format!(".next/{name}-manifest.json")),
            value.to_string(),
        )
        .expect("manifest");
    }

    fn html(root: &Path, path: &str) {
        let file = root.join(".next/server/app").join(route_shell_name(path));
        fs::create_dir_all(file.parent().expect("shell directory")).expect("directory");
        fs::write(file, "<main/>").expect("shell");
    }

    #[test]
    fn preserves_pairs_and_requires_a_matching_complete_page() {
        let (dir, routes) = fixture();
        let root = dir.path();
        assert!(witnesses(root, &routes).expect("no manifest").is_empty());
        let mut cases = json!({
            "/ko/products/rice":{"srcRoute":PATTERN,"routeType":"page","response":"complete","htmlSize":7},
            "/en/products/tea":{"srcRoute":PATTERN,"initialStatus":200},
            "/ko/products/tea":{"srcRoute":PATTERN,"initialStatus":404},
            "/en/products/rice":{"srcRoute":PATTERN,"response":"partial"},
            "/en/products/old":{"srcRoute":PATTERN,"htmlSize":20},
            "/en/products/api":{"srcRoute":PATTERN,"routeType":"route"},
            "/en/products/bad":{"srcRoute":"/[other]/products/[id]"},
            "/en/products/gone":{"srcRoute":PATTERN},
            "/en/services/tea":{"srcRoute":PATTERN}
        });
        for path in cases.as_object().expect("routes").keys() {
            html(root, path);
        }
        cases["/de/products/apple"] = json!({"srcRoute":PATTERN});
        put(
            root,
            "prerender",
            json!({"version":4, "routes":cases,"notFoundRoutes":["/en/products/gone"]}),
        );
        assert_eq!(
            witnesses(root, &routes).expect("pairs"),
            vec![
                RouteState::bind(&routes[0].path, "/en/products/tea").expect("tea"),
                RouteState::bind(&routes[0].path, "/ko/products/rice").expect("rice"),
            ]
        );
        let other = "/(other)/[locale]/products/[id]/page";
        for paths in [
            json!({(other):PATTERN}),
            json!({(other):PATTERN,(PAGE):PATTERN}),
        ] {
            put(root, "app-path-routes", paths);
            assert!(
                witnesses(root, &routes)
                    .expect("ambiguous or wrong owner")
                    .is_empty()
            );
        }
    }

    #[test]
    fn rejects_unsafe_paths_catchalls_and_duplicate_parameters() {
        for path in [
            "/../products/tea",
            "//products/tea",
            "/ko/products/.",
            "/ko/products/%2F",
            "/ko/products/a/b",
            "/ko/products/a?x",
            "/ko/products/a#x",
            "/ko/products/a\\b",
        ] {
            assert!(RouteState::bind("/:locale/products/:id", path).is_none());
        }
        assert_eq!(public_pattern("/:locale/:locale"), None);
        assert_eq!(public_pattern("/shop/*slug"), None);
    }

    #[test]
    fn duplicate_keys_and_overflow_cannot_publish_a_subset() {
        let (dir, routes) = fixture();
        let root = dir.path();
        fs::write(
            root.join(".next/prerender-manifest.json"),
            r#"{"version":4,"routes":{"/en/products/a":{},"/en/products/a":{}}}"#,
        )
        .expect("duplicate");
        assert!(witnesses(root, &routes).is_err());
        let mut pages = json!({});
        for i in 0..3 {
            let path = format!("/en/products/{i}");
            html(root, &path);
            pages[path] = json!({"srcRoute": PATTERN});
        }
        put(root, "prerender", json!({"version":4,"routes":pages}));
        let all = witnesses(root, &routes).expect("three complete paths");
        assert_eq!(all.len(), 3);
        let bytes = all
            .iter()
            .map(|row| serde_json::to_vec(row).expect("route").len() as u64)
            .sum::<u64>();
        assert_eq!(
            bounded_witnesses(root, &routes, 3, bytes).expect("exact fit"),
            all
        );
        assert!(
            bounded_witnesses(root, &routes, 2, bytes)
                .expect_err("too many paths")
                .contains("witness limit")
        );
        assert!(
            bounded_witnesses(root, &routes, 3, bytes - 1)
                .expect_err("too much metadata")
                .contains("bytes")
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_shell_directory_is_not_a_build_witness() {
        let (dir, routes) = fixture();
        let root = dir.path();
        put(
            root,
            "prerender",
            json!({"version":4,"routes":{"/en/products/a":{"srcRoute":PATTERN}}}),
        );
        let outside = tempfile::tempdir().expect("external directory");
        html(outside.path(), "/en/products/a");
        std::os::unix::fs::symlink(
            outside.path().join(".next/server"),
            root.join(".next/server"),
        )
        .expect("link");
        assert!(witnesses(root, &routes).is_err());
    }
}
