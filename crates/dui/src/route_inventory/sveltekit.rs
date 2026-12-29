//! Reads the route table that a SvelteKit build leaves behind.

use super::navigation::normalize;
use super::probe::{Observation, execution_failed};
use super::writer::{Screen, Writer, route_name};
use crate::declared_shell::normalize_lexical;
use crate::stacks::RouteInventorySpec;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{fs, io};

pub(super) struct Table {
    /// The build file that holds the routes.
    evidence: String,
    from_server: bool,
    has_full: bool,
    contract: Value,
    spec: &'static RouteInventorySpec,
}

/// Copies a build folder. The worker may read nothing outside of it, so a link is left out.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy(&source, &target)?;
        } else if kind.is_file() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Copies the build evidence into the artifact folder and says what the worker shall read.
pub(super) fn prepare(
    app: &Path,
    artifact: &Path,
    spec: &'static RouteInventorySpec,
) -> Result<(Value, Table), String> {
    let server = app.join(&spec.server_manifest);
    let client = format!("{}/{}", spec.client_root, spec.client_entry);
    let from_server = server.exists();
    if !from_server && !app.join(&client).exists() {
        return Err(format!(
            "framework route inventory requires a completed project build: neither {} nor {client} exists",
            spec.server_manifest
        ));
    }
    let target = artifact.join("target");
    fs::create_dir_all(&target).map_err(|error| error.to_string())?;
    let mut full = None;
    let (evidence, module) = if from_server {
        let module = name(&spec.server_manifest);
        fs::copy(&server, target.join(module)).map_err(|error| error.to_string())?;
        // A static deployment can remove every page from the serving manifest. Take only the
        // companion of the same build, and run it in the worker alone.
        let real = |path: &str| -> Option<PathBuf> {
            let place = app.canonicalize().ok()?.join(path);
            (place.canonicalize().ok()? == place && place.is_file()).then_some(place)
        };
        let companion = Some(&spec.full_manifest).filter(|path| !path.is_empty());
        if real(&spec.server_manifest).is_some()
            && let Some(path) = companion.and_then(|path| real(path))
        {
            let module = name(&spec.full_manifest);
            fs::copy(path, target.join(module)).map_err(|error| error.to_string())?;
            full = Some(format!("./target/{module}"));
        }
        (spec.server_manifest.clone(), module)
    } else {
        copy(&app.join(&spec.client_root), &target).map_err(|error| error.to_string())?;
        (client, spec.client_entry.as_str())
    };
    let contracts: Value =
        serde_json::from_str(include_str!("../../../../rules/server-render.json"))
            .map_err(|error| error.to_string())?;
    let input =
        json!({"target":format!("./target/{module}"),"full":full,"setup":[],"redirectKey":null});
    let table = Table {
        evidence,
        from_server,
        has_full: full.is_some(),
        contract: contracts[&spec.server_contract_key].clone(),
        spec,
    };
    Ok((input, table))
}

#[derive(Clone, Deserialize)]
struct Page {
    id: String,
    leaf: Option<Value>,
    layouts: Option<Value>,
    matcher: Option<Map<String, Value>>,
}
#[derive(Default, Deserialize, PartialEq)]
struct Client {
    start: Option<String>,
    app: Option<String>,
}
impl Client {
    fn is_named(&self) -> bool {
        [&self.start, &self.app]
            .iter()
            .all(|name| name.as_ref().is_some_and(|name| !name.is_empty()))
    }
}
#[derive(Deserialize)]
struct Manifest {
    client: Client,
    routes: Option<Vec<Page>>,
}
#[derive(Deserialize)]
struct Observed {
    manifest: Option<Manifest>,
    prerendered: Option<Vec<String>>,
    full: Option<Manifest>,
    dictionary: Option<Vec<(String, Value)>>,
}

/// The address of a route. A group in round brackets is not a part of it.
fn address(id: &str) -> String {
    let is_group = |part: &&str| part.len() > 1 && part.starts_with('(') && part.ends_with(')');
    let parts = id.split('/').filter(|part| !is_group(part));
    normalize(&parts.collect::<Vec<_>>().join("/"))
}

/// Pages that only the complete table has, because the build already rendered them.
#[derive(Default)]
struct Supplement {
    added: Vec<String>,
    unresolved: Vec<String>,
    reason: Option<&'static str>,
}

/// The public route set and the complete table must independently name a single static page.
/// Never invent the value of a parameter or let a second page replace an existing server route.
fn supplement(
    rows: &mut Vec<Page>,
    paths: Vec<String>,
    pages: Result<Vec<Page>, &'static str>,
) -> Supplement {
    let mut found = Supplement {
        reason: pages.as_ref().err().copied(),
        ..Supplement::default()
    };
    let mut existing: BTreeSet<_> = rows.iter().map(|row| address(&row.id)).collect();
    let mut candidates: BTreeMap<String, Vec<Page>> = BTreeMap::new();
    for page in pages.unwrap_or_default() {
        if page.id.starts_with('/') && !page.id.contains("//") {
            candidates.entry(address(&page.id)).or_default().push(page);
        }
    }
    let mut seen = BTreeSet::new();
    for route in paths {
        let path = normalize(&route);
        if !seen.insert(route.clone()) || existing.contains(&path) {
            continue;
        }
        let plain = route.starts_with('/')
            && !route.contains("//")
            && !route.contains(['?', '#', '*', ':', '<', '>', '[', ']', '\\'])
            && !route.split('/').any(|part| part == "." || part == "..");
        match candidates.get(&path).map(Vec::as_slice) {
            Some([page]) if plain && page.leaf.as_ref().is_some_and(Value::is_u64) => {
                rows.push(page.clone());
                existing.insert(path.clone());
                found.added.push(path);
            }
            _ => found.unresolved.push(route),
        }
    }
    found
}

impl Observed {
    fn rows(self, table: &Table) -> Result<(Vec<Page>, Option<Supplement>), String> {
        if !table.from_server {
            let entries = self
                .dictionary
                .ok_or("generated client route dictionary is unavailable")?;
            let page = |(id, entry): (String, Value)| Page {
                id,
                leaf: entry.get(0).cloned(),
                layouts: entry.get(1).cloned(),
                matcher: None,
            };
            let rows: Vec<_> = entries.into_iter().map(page).collect();
            if rows.is_empty() {
                return Err(
                    "framework-generated route table in the copied evidence has no pages".into(),
                );
            }
            return Ok((rows, None));
        }
        let absent = "generated server manifest has no route table";
        let serving = self.manifest.ok_or(absent)?;
        let mut rows = serving.routes.ok_or(absent)?;
        let extra = self.prerendered.map(|paths| {
            let pages = match self.full {
                None => Err("complete build manifest unavailable"),
                Some(full) => full
                    .routes
                    .filter(|_| serving.client.is_named() && serving.client == full.client)
                    .ok_or("complete manifest lacks matching client entries"),
            };
            supplement(&mut rows, paths, pages)
        });
        Ok((rows, extra))
    }
}

/// The page or layout behind a number of the route table.
fn component_of(app: &Path, number: &Value, folders: &[String]) -> Option<String> {
    static EXPORT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"export\s*\{\s*default\s+as\s+component\s*\}\s*from\s*["']([^"']+\.svelte)["']"#,
        )
        .expect("component export")
    });
    let number = number.as_i64()?;
    folders.iter().find_map(|folder| {
        let folder = app.join(folder);
        let text = fs::read(folder.join(format!("{number}.js"))).ok()?;
        let text = String::from_utf8_lossy(&text).into_owned();
        let source = normalize_lexical(&folder.join(&EXPORT.captures(&text)?[1]));
        let source = source.strip_prefix(normalize_lexical(app)).ok()?;
        let path = source.to_string_lossy().replace('\\', "/");
        app.join(&path).exists().then_some(path)
    })
}

impl Table {
    pub fn finish(&self, app: &Path, seen: &Observation) -> Result<Value, String> {
        let observed: Observed = seen.result()?;
        let (rows, extra) = observed.rows(self).map_err(execution_failed)?;
        const UNPROVED: &str = "no unique prerendered page";
        if rows.is_empty() {
            let reason = extra.map(|extra| format!(": {}", extra.reason.unwrap_or(UNPROVED)));
            return Err(format!(
                "framework-generated route table in {} has no pages{}",
                self.evidence,
                reason.unwrap_or_default()
            ));
        }
        let mut writer = Writer::new(app);
        for route in extra.iter().flat_map(|extra| &extra.unresolved) {
            let reason = extra.as_ref().and_then(|extra| extra.reason);
            let reason = reason.unwrap_or("no unique prerendered page in the full route table");
            writer.diagnostic(
                "unresolved-route",
                format!("{route}: {reason}"),
                Value::Null,
            );
        }
        const NO_SOURCE: &str = "generated route node does not identify a readable page component";
        let mut matchers = Map::new();
        let mut missing = Vec::new();
        for row in &rows {
            let path = address(&row.id);
            if let Some(matcher) = &row.matcher {
                let mut matcher = matcher.clone();
                matcher.insert("page".into(), json!(path));
                matchers.insert(path.clone(), Value::Object(matcher));
            }
            let source_of = |number| component_of(app, number, &self.spec.node_dirs);
            let leaf = row.leaf.as_ref().and_then(source_of);
            let leaf = leaf.and_then(|file| {
                let reason = "Svelte component expansion is not implemented; this is route inventory evidence";
                writer.component(&file, None, reason)
            });
            let component = leaf.unwrap_or_else(|| {
                missing.push(format!("{}: {NO_SOURCE}", row.id));
                writer.unresolved_component(&path, &self.spec.fallback_page_path, NO_SOURCE)
            });
            let mut layouts = Vec::new();
            for number in row.layouts.iter().filter_map(Value::as_array).flatten() {
                let reason =
                    "Svelte layout expansion is not implemented; this is route inventory evidence";
                let layout =
                    source_of(number).and_then(|file| writer.component(&file, None, reason));
                if let Some((id, _)) = layout
                    && id != component.0
                    && !layouts.contains(&id)
                {
                    layouts.push(id);
                }
            }
            writer.screen(Screen {
                route: &path,
                template: path.contains(['[', ':', '*']),
                component,
                layouts,
                name: route_name(&path),
            });
        }
        for message in missing {
            writer.diagnostic("unresolved-route", message, Value::Null);
        }
        let mut discovery = json!({
            "kind": "framework-route-inventory",
            "evidence": self.evidence,
            "execution": "confined-browserless-worker",
            "serverContract": self.contract,
            "routeMatchers": matchers,
            "declared": writer.screens.len(),
            "unresolved": writer.unresolved,
            "limitations": [
                "Route inventory comes from the framework-generated build manifest executed in dui's confined browserless worker. Component templates are represented as unresolved placeholders until a Svelte language adapter exists.",
                "Dynamic route parameters are route templates; no parameter values are invented.",
                "Only statically provable internal literal links are resolved into navigation edges; dynamic, parameterized, relative, and script-only navigation declarations remain explicitly unresolved.",
            ],
        });
        if let Some(extra) = extra {
            let evidence = self.has_full.then_some(&self.spec.full_manifest);
            discovery["prerendered"] =
                json!({"added":extra.added,"unresolved":extra.unresolved,"evidence":evidence});
            if let Some(reason) = extra.reason {
                discovery["prerendered"]["reason"] = json!(reason);
            }
        }
        if let Some(execution) = &seen.execution {
            discovery["confinedExecution"] = execution.clone();
        }
        Ok(writer.finish("dui-route-inventory-sveltekit", discovery))
    }
}
