//! Join Webref's per-specification directories to an independent WPT manifest.
//! Indexing never downloads or executes a test. A separate, explicit replay
//! consumes only reviewed files and their exact manifest routes.
use super::{
    Map, Set, digest,
    records::{Inventory, text},
};
use crate::Result;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

mod replay;

pub(super) fn run(sources: &[Source], root: &Path, output: &Path) -> Result<Value> {
    replay::run(sources, root, output, replay::Realm::Window)
}

pub(super) fn run_worker(sources: &[Source], root: &Path, output: &Path) -> Result<Value> {
    replay::run(sources, root, output, replay::Realm::Worker)
}

#[cfg(test)]
mod tests;

const PIN: &str =
    include_str!("../../../../scripts/platforms/reference/web-platform-tests.v1.json");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Source {
    kind: String,
    source: String,
    git_blob: String,
    specs: Set<String>,
    excluded_by: Set<String>,
    // Each position identifies the corresponding tuple after the Git blob.
    // Do not count comparison references as independent test items.
    urls: Vec<String>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    files: usize,
    items: usize,
    linked_files: usize,
    linked_items: usize,
}

impl Counts {
    fn include(&mut self, source: &Source) {
        self.files += 1;
        self.items += source.urls.len();
        if !source.specs.is_empty() && !source.urls.is_empty() {
            self.linked_files += 1;
            self.linked_items += source.urls.len();
        }
    }
}

#[derive(Default)]
struct Scope {
    include: Map<String, Set<String>>,
    exclude: Map<String, Set<String>>,
    external: Map<String, Set<String>>,
    missing: Set<String>,
    references: usize,
    exclusions: usize,
    specs: usize,
}

fn component(value: &str) -> bool {
    !matches!(value, "" | "." | "..") && !value.contains(['/', '\0', '\n', '\r'])
}

fn paths(
    tests: &Value,
    field: &str,
    spec: &str,
    table: &mut Map<String, Set<String>>,
) -> Result<usize> {
    let entries = tests[field]
        .as_array()
        .ok_or_else(|| format!("invalid {field} for {spec}"))?;
    for value in entries {
        let path = value.as_str().ok_or("expected test directory")?;
        if !path.split('/').all(component) {
            return Err(format!("invalid test directory {path:?} for {spec}").into());
        }
        table.entry(path.into()).or_default().insert(spec.into());
    }
    Ok(entries.len())
}

impl Scope {
    fn new(index: &Inventory, repository: &str) -> Result<Self> {
        let mut scope = Self::default();
        for (id, row) in &index.rows {
            if row.kind != "spec" {
                continue;
            }
            let tests = &row.details["tests"];
            if tests.is_null() {
                scope.missing.insert(id.clone());
            } else if text(tests, "repository")? != repository {
                scope
                    .external
                    .entry(text(tests, "repository")?.to_owned())
                    .or_default()
                    .insert(id.clone());
            } else {
                let n = paths(tests, "testPaths", id, &mut scope.include)?;
                if n == 0 {
                    scope.missing.insert(id.clone());
                    continue;
                }
                scope.specs += 1;
                scope.references += n;
                if tests.get("excludePaths").is_some() {
                    scope.exclusions += paths(tests, "excludePaths", id, &mut scope.exclude)?;
                }
            }
        }
        Ok(scope)
    }
}

#[derive(Default)]
struct Index {
    sources: Vec<Source>,
    seen: Set<String>,
    tested: Set<String>,
    by_kind: Map<String, Counts>,
    by_root: Map<String, Counts>,
    totals: Counts,
    links: Set<String>,
}

impl Index {
    fn walk(&mut self, scope: &Scope, kind: &str, path: &str, branch: &Value) -> Result {
        if let Some(children) = branch.as_object() {
            for (segment, child) in children {
                if !component(segment) {
                    return Err(format!("invalid WPT path component {segment:?}").into());
                }
                let next = if path.is_empty() {
                    segment.clone()
                } else {
                    format!("{path}/{segment}")
                };
                self.walk(scope, kind, &next, child)?;
            }
            return Ok(());
        }
        let (blob, tuples) = branch
            .as_array()
            .and_then(|v| v.split_first())
            .ok_or("invalid WPT source")?;
        let blob = blob.as_str().ok_or("expected WPT Git object ID")?;
        if path.is_empty()
            || blob.len() != 40
            || !blob.bytes().all(|b| b.is_ascii_hexdigit())
            || tuples.is_empty()
        {
            return Err(format!("invalid WPT source at {kind}/{path}").into());
        }
        let urls = item_urls(kind, path, tuples)?;
        let mut specs = Set::new();
        let mut excluded = Set::new();
        // Match whole directories only. Preserve repeated includes in the input
        // count, but give each source a single edge to each applicable spec.
        for (end, _) in path.match_indices('/') {
            let dir = &path[..end];
            if let Some(owners) = scope.include.get(dir) {
                self.seen.insert(dir.to_owned());
                if !urls.is_empty() {
                    self.tested.insert(dir.to_owned());
                }
                specs.extend(owners.iter().cloned());
            }
            if let Some(owners) = scope.exclude.get(dir) {
                excluded.extend(owners.iter().cloned());
            }
        }
        excluded.retain(|id| specs.remove(id));
        for spec in &specs {
            for url in &urls {
                self.links
                    .insert(format!("{spec}\0{kind}\0{path}\0{url}\n"));
            }
        }
        let source = Source {
            kind: kind.into(),
            source: path.into(),
            git_blob: blob.into(),
            specs,
            excluded_by: excluded,
            urls,
        };
        let root = path.split_once('/').map_or("", |(dir, _)| dir);
        self.by_kind
            .entry(kind.to_owned())
            .or_default()
            .include(&source);
        self.by_root
            .entry(root.to_owned())
            .or_default()
            .include(&source);
        self.totals.include(&source);
        self.sources.push(source);
        Ok(())
    }
}

fn item_urls(kind: &str, path: &str, tuples: &[Value]) -> Result<Vec<String>> {
    if kind == "support" {
        if !matches!(tuples,[Value::Array(empty)] if empty.is_empty()) {
            return Err(format!("invalid WPT support file {path}").into());
        }
        return Ok(vec![]);
    }
    tuples
        .iter()
        .map(|tuple| {
            let fields = tuple.as_array().ok_or("invalid WPT test item")?;
            let reference = matches!(kind, "reftest" | "print-reftest");
            if fields.len() != if reference { 3 } else { 2 }
                || !fields.last().is_some_and(Value::is_object)
                || (reference && !fields[1].is_array())
            {
                return Err(format!("invalid WPT {kind} item for {path}").into());
            }
            match &fields[0] {
                Value::Null => Ok(format!("/{path}")),
                Value::String(url) if !url.is_empty() && !url.contains(['\0', '\n', '\r']) => {
                    Ok(format!("/{url}"))
                }
                Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Array(_)
                | Value::Object(_) => Err(format!("invalid WPT URL for {path}").into()),
            }
        })
        .collect()
}

pub(super) fn index(inventory: &Inventory, bytes: &[u8]) -> Result<(Vec<Source>, Value)> {
    let pin: Value = serde_json::from_str(PIN)?;
    if pin["version"] != 1 || pin["sha256"] != digest(bytes) {
        return Err("unexpected WPT manifest digest".into());
    }
    let manifest: Value = serde_json::from_slice(bytes)?;
    reconcile(inventory, &manifest, &pin)
}

fn reconcile(inventory: &Inventory, manifest: &Value, pin: &Value) -> Result<(Vec<Source>, Value)> {
    if manifest["version"] != pin["manifest"] || manifest["url_base"] != "/" {
        return Err("unsupported WPT manifest edition or base".into());
    }
    let scope = Scope::new(inventory, text(pin, "repository")?)?;
    let items = manifest["items"]
        .as_object()
        .filter(|o| !o.is_empty())
        .ok_or("missing WPT items")?;
    let mut index = Index::default();
    for (kind, tree) in items {
        if !matches!(
            kind.as_str(),
            "aamtest"
                | "crashtest"
                | "manual"
                | "print-reftest"
                | "reftest"
                | "support"
                | "test262"
                | "testharness"
                | "visual"
                | "wdspec"
        ) {
            return Err(format!("unrecognized WPT item type {kind}").into());
        }
        index.walk(&scope, kind, "", tree)?;
    }
    let mut hash = Sha256::new();
    for link in &index.links {
        hash.update(link.as_bytes());
    }
    let missing: Vec<_> = scope
        .include
        .keys()
        .filter(|path| !index.seen.contains(*path))
        .collect();
    let support_only: Vec<_> = index.seen.difference(&index.tested).collect();
    let summary = json!({
        "input":pin,"totals":index.totals, "byKind":index.by_kind, "byTopLevelDirectory":index.by_root,
        "unlinkedItems":index.totals.items-index.totals.linked_items,
        "associations":index.links.len(),"associationsSha256":format!("{:x}",hash.finalize()),
        "webrefSpecs":scope.specs,"specsWithoutPaths":scope.missing,"otherRepositories":scope.external,
        "pathReferences":scope.references,"distinctPaths":scope.include.len(),
        "exclusionReferences":scope.exclusions,"distinctExclusions":scope.exclude.len(),
        "missingPaths":missing,"supportOnlyPaths":support_only,
        "executed":0,"supportDenominator":null,"qualification":"blocked"
    });
    Ok((index.sources, summary))
}
