//! Source watching and incremental source-model updates for the embedded viewer. This module
//! never writes to the immutable run archive and never starts an app host, browser or emulator.
use super::execution::{ExecutionModel, ExecutionService};
use crate::tsx_map;
use dui_core::source_model::{Node, SourceModel};
use dui_lang_typescript::{
    ParseCache, extract_entries_watched_with_oracle_and_defaults,
    extract_incremental_watched_with_oracle_and_defaults,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(10);
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const CLIENT_ACTIVITY_GRACE: Duration = Duration::from_secs(2);
const LONG_POLL: Duration = Duration::from_secs(8);

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

#[derive(Clone)]
pub(crate) struct HotSession {
    inner: Arc<Inner>,
}

struct Inner {
    state: Mutex<HotState>,
    changed: Condvar,
    client_active_until_ms: AtomicU64,
    executions: ExecutionService,
}

// Keep the immutable snapshot alive through serialization without converting
// the model to a second, untyped JSON tree under the watcher lock.
pub(crate) struct HotResponse {
    fields: Value,
    model: Option<Arc<ExecutionModel>>,
}

impl serde::Serialize for HotResponse {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Wire<'a> {
            #[serde(flatten)]
            fields: &'a Value,
            #[serde(skip_serializing_if = "Option::is_none")]
            model: Option<&'a SourceModel>,
        }
        Wire {
            fields: &self.fields,
            model: self.model.as_ref().map(|model| model.source()),
        }
        .serialize(serializer)
    }
}

struct HotState {
    source_edit_ns: u128,
    revision: u64,
    status_revision: u64,
    watch_status: &'static str,
    reason: Option<String>,
    model: Arc<ExecutionModel>,
    nodes: Vec<Value>,
    edges: Vec<Value>,
    discovery: Value,
    patch: Option<Value>,
    graph_patch: Option<Value>,
}

fn json_key(value: &Value, field: &str) -> String {
    value[field].as_str().unwrap_or_default().to_owned()
}

fn keyed(values: &[Value], field: &str) -> BTreeMap<String, Value> {
    values
        .iter()
        .map(|value| (json_key(value, field), value.clone()))
        .collect()
}

fn diff_keyed(old: &[Value], new: &[Value], field: &str) -> Value {
    let old = keyed(old, field);
    let new = keyed(new, field);
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (key, value) in &new {
        if old.get(key) != Some(value) {
            upsert.push(value.clone());
        }
    }
    for key in old.keys() {
        if !new.contains_key(key) {
            remove.push(key.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn edge_key(value: &Value) -> String {
    value["modelEdge"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{}->{}",
                value["source"].as_str().unwrap_or_default(),
                value["target"].as_str().unwrap_or_default()
            )
        })
}

fn diff_graph(
    old_nodes: &[Value],
    old_edges: &[Value],
    old_discovery: &Value,
    new_nodes: &[Value],
    new_edges: &[Value],
    new_discovery: &Value,
) -> Value {
    let nodes = diff_keyed(old_nodes, new_nodes, "id");
    let old_edges: BTreeMap<String, Value> = old_edges
        .iter()
        .map(|edge| (edge_key(edge), edge.clone()))
        .collect();
    let new_edges: BTreeMap<String, Value> = new_edges
        .iter()
        .map(|edge| (edge_key(edge), edge.clone()))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (key, value) in &new_edges {
        if old_edges.get(key) != Some(value) {
            let mut value = value.clone();
            value["key"] = json!(key);
            upsert.push(value);
        }
    }
    for key in old_edges.keys() {
        if !new_edges.contains_key(key) {
            remove.push(key.clone());
        }
    }
    let mut patch = json!({"screens":nodes,"links":{"upsert":upsert,"remove":remove}});
    if old_discovery != new_discovery {
        patch["screenDiscovery"] = new_discovery.clone();
    }
    patch
}

fn diff_entities<T: serde::Serialize + PartialEq>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> &str,
) -> Value {
    let old: BTreeMap<String, &T> = old
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let new: BTreeMap<String, &T> = new
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (id, value) in &new {
        if old.get(id).copied() != Some(*value)
            && let Ok(value) = serde_json::to_value(*value)
        {
            upsert.push(value);
        }
    }
    for id in old.keys() {
        if !new.contains_key(id) {
            remove.push(id.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn diff_entities_except<T: serde::Serialize + PartialEq>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> &str,
    assume_unchanged: &BTreeSet<String>,
) -> Value {
    let old: BTreeMap<String, &T> = old
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let new: BTreeMap<String, &T> = new
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (id, value) in &new {
        let unchanged = assume_unchanged.contains(id) && old.contains_key(id);
        if !unchanged
            && old.get(id).copied() != Some(*value)
            && let Ok(value) = serde_json::to_value(*value)
        {
            upsert.push(value);
        }
    }
    for id in old.keys() {
        if !new.contains_key(id) {
            remove.push(id.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn dependency_graph(model: &SourceModel) -> BTreeMap<String, Vec<String>> {
    model
        .files
        .iter()
        .map(|file| (file.path.clone(), file.imports.clone()))
        .collect()
}

fn reverse_closure(
    old: &BTreeMap<String, Vec<String>>,
    new: &BTreeMap<String, Vec<String>>,
    changed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for graph in [old, new] {
        for (file, imports) in graph {
            for import in imports {
                dependents
                    .entry(import.clone())
                    .or_default()
                    .insert(file.clone());
            }
        }
    }
    let mut affected = BTreeSet::new();
    let mut pending: Vec<String> = changed.iter().cloned().collect();
    while let Some(file) = pending.pop() {
        if !affected.insert(file.clone()) {
            continue;
        }
        if let Some(next) = dependents.get(&file) {
            pending.extend(next.iter().cloned());
        }
    }
    affected
}

fn collect_component(model: &SourceModel, start: &str, seen: &mut BTreeSet<String>) {
    if !seen.insert(start.to_owned()) {
        return;
    }
    let Some(component) = model.component(start) else {
        return;
    };
    let mut stack = vec![&component.root];
    while let Some(node) = stack.pop() {
        if let Node::Instance(instance) = node {
            collect_component(model, &instance.component, seen);
        }
        stack.extend(node.children());
    }
}

fn affected_metadata(
    old: &SourceModel,
    new: &SourceModel,
    scan_changed: &[String],
) -> (BTreeSet<String>, Vec<String>, Vec<String>, Vec<String>) {
    let old_graph = dependency_graph(old);
    let new_graph = dependency_graph(new);
    let mut changed: BTreeSet<String> = scan_changed.iter().cloned().collect();
    let old_files: BTreeMap<_, _> = old.files.iter().map(|f| (&f.path, f)).collect();
    let new_files: BTreeMap<_, _> = new.files.iter().map(|f| (&f.path, f)).collect();
    for (path, file) in &new_files {
        if old_files.get(path) != Some(file) {
            changed.insert((*path).clone());
        }
    }
    for path in old_files.keys() {
        if !new_files.contains_key(path) {
            changed.insert((*path).clone());
        }
    }
    let style_global = changed.iter().any(|path| path.ends_with(".css"));
    let mut affected_files = reverse_closure(&old_graph, &new_graph, &changed);
    if style_global {
        // Theme extraction and the ordinary stylesheet cascade are global in schema v1.
        // Any CSS edit therefore invalidates every card rather than hiding a stale style.
        affected_files.extend(new.files.iter().map(|file| file.path.clone()));
    }
    let mut affected_components: BTreeSet<String> = new
        .components
        .iter()
        .filter(|component| affected_files.contains(&component.location.file))
        .map(|component| component.id.clone())
        .collect();
    if style_global {
        affected_components.extend(new.components.iter().map(|component| component.id.clone()));
    }
    let mut affected_screens = BTreeSet::new();
    for screen in &new.screens {
        let mut components = BTreeSet::new();
        collect_component(new, &screen.component, &mut components);
        if components.iter().any(|id| affected_components.contains(id)) {
            affected_screens.insert(screen.id.clone());
        }
    }
    (
        changed,
        affected_files.into_iter().collect(),
        affected_components.into_iter().collect(),
        affected_screens.into_iter().collect(),
    )
}

fn diff_model(
    old: &SourceModel,
    new: &SourceModel,
    base_revision: u64,
    scan_changed: &[String],
    parsed_files: &[String],
) -> (Value, bool) {
    let (changed_files, affected_files, affected_components, affected_screens) =
        affected_metadata(old, new, scan_changed);
    let files = diff_entities(&old.files, &new.files, |file| &file.path);
    let screens = diff_entities(&old.screens, &new.screens, |screen| &screen.id);
    let unchanged_components = new
        .components
        .iter()
        .filter(|component| !affected_components.contains(&component.id))
        .map(|component| component.id.clone())
        .collect();
    let components = diff_entities_except(
        &old.components,
        &new.components,
        |component| &component.id,
        &unchanged_components,
    );
    let item_schemas = diff_entities(&old.item_schemas, &new.item_schemas, |schema| &schema.id);
    let tokens = diff_entities(&old.tokens, &new.tokens, |token| &token.id);
    let edges = diff_entities(&old.edges, &new.edges, |edge| &edge.id);
    let mut patch = json!({
        "baseRevision":base_revision,
        "files":files,
        "screens":screens,
        "components":components,
        "itemSchemas":item_schemas,
        "tokens":tokens,
        "edges":edges,
        "changedFiles":changed_files,
        "parsedFiles":parsed_files,
        "affectedFiles":affected_files,
        "affectedComponents":affected_components,
        "affectedScreens":affected_screens,
    });
    if old.diagnostics != new.diagnostics {
        patch["diagnostics"] = json!(new.diagnostics);
    }
    let changed = [
        "files",
        "screens",
        "components",
        "itemSchemas",
        "tokens",
        "edges",
    ]
    .iter()
    .any(|name| {
        !patch[name]["upsert"].as_array().is_none_or(Vec::is_empty)
            || !patch[name]["remove"].as_array().is_none_or(Vec::is_empty)
    }) || patch.get("diagnostics").is_some();
    (patch, changed)
}

fn patch_has_changes(patch: &Value) -> bool {
    patch["screens"]["upsert"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
        || patch["screens"]["remove"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch["links"]["upsert"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch["links"]["remove"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch.get("screenDiscovery").is_some()
}

type SourceScan = BTreeMap<String, (u64, u128)>;

// In-place saves can truncate a file before writing it. A build can also
// replace a related set of outputs. Diff against the last published scan
// only after a quiet sample, without starving a continuously busy project.
fn settle_changes(
    published: &SourceScan,
    mut current: SourceScan,
    mut sample: impl FnMut() -> SourceScan,
) -> SourceScan {
    // A quiet zero-length sample can still be the gap between truncate and
    // write. Allow four extra 20 ms samples only for that transition. Share
    // the budget across the batch so intentional empty saves still publish.
    let mut grace = 4;
    let mut changes = 0;
    while changes < 3 {
        let next = sample();
        if next != current {
            current = next;
            changes += 1;
        } else if grace > 0
            && current.iter().any(|(path, (len, _))| {
                *len == 0 && published.get(path).is_some_and(|(old, _)| *old > 0)
            })
        {
            grace -= 1;
        } else {
            break;
        }
    }
    current
}

fn scan_sources(root: &Path) -> SourceScan {
    let mut out = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if matches!(name.as_ref(), ".git" | "node_modules" | "target" | ".dui") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if dir.ends_with(".next")
                    && matches!(name.as_ref(), "cache" | "dev" | "diagnostics" | "types")
                {
                    continue;
                }
                pending.push(path);
                continue;
            }
            let watched_extension = matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some(
                    "ts" | "tsx"
                        | "js"
                        | "jsx"
                        | "mjs"
                        | "cjs"
                        | "json"
                        | "astro"
                        | "md"
                        | "mdx"
                        | "vue"
                        | "css"
                        | "html"
                        | "htm"
                        | "woff"
                        | "woff2"
                        | "ttf"
                        | "otf"
                        | "png"
                        | "jpg"
                        | "jpeg"
                        | "gif"
                        | "webp"
                        | "avif"
                        | "svg"
                )
            );
            if !kind.is_file() || !(watched_extension || resolution_config(&path)) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |time| time.as_nanos());
            if let Ok(relative) = path.strip_prefix(root)
                && let Some(path) = relative.to_str()
            {
                out.insert(
                    path.replace(std::path::MAIN_SEPARATOR, "/"),
                    (meta.len(), modified),
                );
            }
        }
    }
    out
}

fn generated_output(path: &str) -> bool {
    path.split('/')
        .any(|part| matches!(part, ".next" | "build" | "dist" | "out"))
}

fn source_edit(changed: &[String], scan: &BTreeMap<String, (u64, u128)>) -> Option<u128> {
    changed
        .iter()
        .filter(|path| {
            !generated_output(path)
                && matches!(
                    Path::new(path).extension().and_then(|ext| ext.to_str()),
                    Some(
                        "ts" | "tsx"
                            | "jsx"
                            | "astro"
                            | "mdx"
                            | "vue"
                            | "css"
                            | "js"
                            | "mjs"
                            | "cjs"
                    )
                )
        })
        .map(|path| {
            scan.get(path).map(|(_, time)| *time).unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(u128::MAX, |time| time.as_nanos())
            })
        })
        .max()
}

fn resolution_config(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some("tsconfig.json" | "jsconfig.json" | "package.json")
    )
}

fn dependency_structure_changed(
    before: &BTreeMap<String, (u64, u128)>,
    after: &BTreeMap<String, (u64, u128)>,
    changed: &[String],
) -> bool {
    changed.iter().any(|path| {
        before.contains_key(path) != after.contains_key(path) || resolution_config(Path::new(path))
    })
}

fn scan_changed(
    before: &BTreeMap<String, (u64, u128)>,
    after: &BTreeMap<String, (u64, u128)>,
) -> Vec<String> {
    before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn hot_timing_enabled() -> bool {
    std::env::var_os("DUI_HOT_TIMING").is_some()
}

fn hot_wall_ms() -> u128 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis())
}

fn log_hot_timing(value: Value) {
    if hot_timing_enabled() {
        eprintln!("{value}");
    }
}

impl HotSession {
    pub(crate) fn start(
        project: PathBuf,
        entries: Vec<PathBuf>,
        archive_model: SourceModel,
        archive_nodes: Vec<Value>,
        archive_edges: Vec<Value>,
        archive_discovery: Value,
        astro_state: Option<Value>,
    ) -> Self {
        let archive_model = Arc::new(archive_model);
        let inner = Arc::new(Inner {
            state: Mutex::new(HotState {
                source_edit_ns: 0,
                revision: 0,
                status_revision: 0,
                watch_status: "starting",
                reason: None,
                model: ExecutionModel::new(Arc::clone(&archive_model)),
                nodes: archive_nodes,
                edges: archive_edges,
                discovery: archive_discovery,
                patch: None,
                graph_patch: None,
            }),
            changed: Condvar::new(),
            client_active_until_ms: AtomicU64::new(0),
            executions: ExecutionService::new(),
        });
        let thread_inner = Arc::clone(&inner);
        thread::spawn(move || {
            watch_loop(thread_inner, project, entries, archive_model, astro_state);
        });
        Self { inner }
    }

    pub(crate) fn response(
        &self,
        since: Option<u64>,
        status_since: Option<u64>,
        wait: bool,
    ) -> HotResponse {
        let Ok(mut guard) = self.inner.state.lock() else {
            return HotResponse {
                fields: json!({"status":"error","reason":"watch-state-poisoned"}),
                model: None,
            };
        };
        self.inner.client_active_until_ms.store(
            now_millis() + CLIENT_ACTIVITY_GRACE.as_millis() as u64,
            Ordering::Relaxed,
        );
        if wait {
            let deadline = Instant::now() + LONG_POLL;
            loop {
                let unchanged_revision = since.is_some_and(|revision| guard.revision == revision);
                let unchanged_status =
                    status_since.is_none_or(|revision| guard.status_revision == revision);
                if !unchanged_revision || !unchanged_status {
                    break;
                }
                let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let Ok((next, timeout)) = self.inner.changed.wait_timeout(guard, remaining) else {
                    return HotResponse {
                        fields: json!({"status":"error","reason":"watch-state-poisoned"}),
                        model: None,
                    };
                };
                guard = next;
                if timeout.timed_out() {
                    break;
                }
            }
        }
        let revision = guard.revision;
        let status_revision = guard.status_revision;
        let mut body = json!({
            "status":"ok",
            "revision":revision,
            "statusRevision":status_revision,
            "watch":{"status":guard.watch_status,"reason":guard.reason},
        });
        let stale_client = since.is_some_and(|since| {
            revision != since
                && guard
                    .patch
                    .as_ref()
                    .and_then(|patch| patch["baseRevision"].as_u64())
                    != Some(since)
        });
        let snapshot = since.is_none() || stale_client;
        if snapshot {
            body["kind"] = json!("snapshot");
            body["graph"] = json!({
                "nodes":guard.nodes,
                "edges":guard.edges,
                "screenDiscovery":guard.discovery,
            });
        } else if revision != since.unwrap_or(revision) {
            body["kind"] = json!("patch");
        } else {
            body["kind"] = json!("unchanged");
        }
        if let Some(patch) = &guard.patch {
            body["patch"] = patch.clone();
        }
        if let Some(patch) = &guard.graph_patch {
            body["graphPatch"] = patch.clone();
        }
        HotResponse {
            fields: body,
            model: snapshot.then(|| Arc::clone(&guard.model)),
        }
    }

    pub(crate) fn execution_service(&self) -> ExecutionService {
        self.inner.executions.clone()
    }

    pub(crate) fn execution_snapshot(&self) -> Option<(u64, Arc<ExecutionModel>, u128)> {
        self.inner.state.lock().ok().map(|state| {
            (
                state.revision,
                Arc::clone(&state.model),
                state.source_edit_ns,
            )
        })
    }
}

fn state_nodes(inner: &Inner) -> Vec<Value> {
    inner
        .state
        .lock()
        .map(|state| state.nodes.clone())
        .unwrap_or_default()
}

fn state_edges(inner: &Inner) -> Vec<Value> {
    inner
        .state
        .lock()
        .map(|state| state.edges.clone())
        .unwrap_or_default()
}

fn state_discovery(inner: &Inner) -> Value {
    inner
        .state
        .lock()
        .map(|state| state.discovery.clone())
        .unwrap_or(Value::Null)
}

fn publish_state(inner: &Inner, update: impl FnOnce(&mut HotState)) {
    if let Ok(mut guard) = inner.state.lock() {
        update(&mut guard);
        inner.changed.notify_all();
    }
}

fn html_entry(entries: &[PathBuf]) -> Option<&Path> {
    match entries {
        [entry]
            if matches!(
                entry.extension().and_then(|e| e.to_str()),
                Some("html" | "htm")
            ) =>
        {
            Some(entry)
        }
        _ => None,
    }
}

fn html_directory<'a>(
    model: &SourceModel,
    discovery: &'a Value,
) -> Result<Option<crate::html_map::HtmlDirectory<'a>>, String> {
    if model.extractor.name != "dui-lang-html" || discovery["kind"] != "html-source" {
        return Ok(None);
    }
    let scope = match discovery.get("htmlDirectoryScope") {
        None => dui_lang_html::DirectoryScope::Recursive,
        Some(value) if value == "direct" => dui_lang_html::DirectoryScope::Direct,
        Some(_) => return Err("unknown HTML directory scope".into()),
    };
    match discovery.get("htmlDirectory") {
        Some(Value::String(path)) => Ok(Some(crate::html_map::HtmlDirectory { path, scope })),
        None if scope == dui_lang_html::DirectoryScope::Recursive => Ok(None),
        _ => Err("missing HTML directory for reload".into()),
    }
}

fn projected_state(
    inner: &Inner,
    model: &SourceModel,
    entries: &[PathBuf],
    discovery: &Value,
) -> tsx_map::SourceProjection {
    if let Ok(Some(directory)) = html_directory(model, discovery) {
        return crate::html_map::project_directory(model, directory);
    }
    if html_entry(entries).is_some() && model.extractor.name != "dui-astro-static" {
        return crate::html_map::project_model(model);
    }
    let mut projection = tsx_map::project_model(model);
    (projection.nodes, projection.edges) =
        crate::nextjs::merge_projected_graph(&state_nodes(inner), &state_edges(inner), model);
    if model.extractor.name == "dui-astro-static" {
        projection.discovery = state_discovery(inner);
    }
    projection
}

#[allow(clippy::too_many_arguments)]
fn extract_current<'a>(
    project: &Path,
    source_root: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    previous: &mut dui_lang_typescript::WatchedEntries,
    changed: &[String],
    dependency_structure_changed: bool,
    discovery: &Value,
    astro_state: &mut Option<Value>,
    previous_model: &SourceModel,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<(SourceModel, dui_lang_typescript::LoadStats), String> {
    if let Some(baseline) = astro_state.as_ref() {
        // The first pass has not diffed the tree, so an empty list must hash sources.
        // A later pass names every path whose mtime or length changed.
        let listed = (!changed.is_empty()).then_some(changed);
        let hot = crate::astro_map::extract_hot(project, baseline, previous_model, listed)?;
        *astro_state = Some(hot.source_state);
        return Ok((
            hot.model,
            dui_lang_typescript::LoadStats {
                parsed: hot.parsed,
                reused: hot.reused,
            },
        ));
    }
    let model = if let Some(directory) = html_directory(previous_model, discovery)? {
        Some(
            dui_lang_html::extract_directory_with_scope(
                project,
                Path::new(directory.path),
                directory.scope,
            )?
            .model,
        )
    } else if let Some(entry) = html_entry(entries) {
        Some(dui_lang_html::extract(project, entry)?)
    } else if crate::vue::is_vue_project(project) {
        Some(
            crate::vue::extract_source_model(project).map_err(|(_, error)| {
                error["reason"]
                    .as_str()
                    .or_else(|| error["message"].as_str())
                    .unwrap_or("Vue source extraction failed")
                    .to_owned()
            })?,
        )
    } else {
        None
    };
    if let Some(model) = model {
        let parsed = model.files.iter().map(|file| file.path.clone()).collect();
        return Ok((
            model,
            dui_lang_typescript::LoadStats {
                parsed,
                reused: Vec::new(),
            },
        ));
    }
    let changed_paths = semantic_changed_paths(source_root, changed);
    let (extracted, stats, default_exports) = if let [entry] = entries {
        extract_incremental_watched_with_oracle_and_defaults(
            source_root,
            entry,
            cache,
            dependency_structure_changed,
            oracle,
            &changed_paths,
            dependency_structure_changed,
        )?
    } else {
        extract_entries_watched_with_oracle_and_defaults(
            source_root,
            entries,
            cache,
            dependency_structure_changed,
            previous,
            changed,
            oracle,
            &changed_paths,
            dependency_structure_changed,
        )?
    };
    if discovery["sourceModel"]["kind"] != "next-app-router" {
        return Ok((extracted, stats));
    }
    let routes = crate::nextjs::model_routes(project)?;
    if routes.is_empty() {
        Ok((extracted, stats))
    } else {
        crate::nextjs::attach_route_model(project, extracted, &routes, &default_exports)
            .map(|model| (model, stats))
    }
}

fn normalized_scan_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_owned()
}

fn semantic_query_file(project: &Path, query: &Value) -> String {
    let file = query
        .get("file")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let path = Path::new(file);
    path.strip_prefix(project)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or(file)
        .replace('\\', "/")
}

fn semantic_affected_files(model: &SourceModel, changed: &[String]) -> BTreeSet<String> {
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in &model.files {
        for import in &file.imports {
            dependents
                .entry(normalized_scan_path(import))
                .or_default()
                .push(file.path.clone());
        }
    }
    let mut affected = changed
        .iter()
        .map(|path| normalized_scan_path(path))
        .collect::<BTreeSet<_>>();
    let mut pending = affected.iter().cloned().collect::<Vec<_>>();
    while let Some(path) = pending.pop() {
        for dependent in dependents.get(&path).cloned().unwrap_or_default() {
            if affected.insert(dependent.clone()) {
                pending.push(dependent);
            }
        }
    }
    affected
}

fn semantic_changed_paths(source_root: &Path, changed: &[String]) -> Vec<PathBuf> {
    changed.iter().map(|path| source_root.join(path)).collect()
}

fn apply_hot_semantic_overlay(
    source_root: &Path,
    mut model: SourceModel,
    service: &mut Option<Box<dyn dui_ports::TypeOracleSession>>,
    rows: &mut BTreeMap<String, Value>,
    changed: &[String],
    invalidate_all: bool,
) -> SourceModel {
    if service.is_none() {
        rows.clear();
        return model;
    }
    let queries = tsx_map::semantic_queries(&model, source_root);
    let valid = queries
        .iter()
        .filter_map(|query| query.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect::<BTreeSet<_>>();
    rows.retain(|id, _| valid.contains(id));
    if queries.is_empty() {
        return model;
    }
    let selected = if invalidate_all || rows.is_empty() {
        queries.clone()
    } else {
        let affected = semantic_affected_files(&model, changed);
        queries
            .iter()
            .filter(|query| affected.contains(&semantic_query_file(source_root, query)))
            .cloned()
            .collect::<Vec<_>>()
    };
    if !selected.is_empty() {
        let changed_paths = semantic_changed_paths(source_root, changed);
        let oracle = match service.as_mut() {
            Some(service) => {
                tsx_map::query_semantic_service(service, &selected, &changed_paths, invalidate_all)
            }
            None => Ok(None),
        };
        match oracle {
            Ok(Some(oracle)) => {
                if let Some(input_types) = oracle.get("inputTypes").and_then(Value::as_array) {
                    for row in input_types {
                        if let Some(id) = row.get("id").and_then(Value::as_str) {
                            rows.insert(id.to_owned(), row.clone());
                        }
                    }
                }
            }
            Ok(None) => {
                rows.clear();
                let _ = service.take();
                return model;
            }
            Err(reason) => {
                model.diagnostics.push(dui_core::source_model::Diagnostic {
                    code: "compiler-overlay-unavailable".into(),
                    message: if reason.trim().is_empty() {
                        "compiler semantic overlay failed".into()
                    } else {
                        reason
                    },
                    location: None,
                });
                rows.clear();
                let _ = service.take();
                return model;
            }
        }
    }
    let oracle = json!({
        "status":"ok",
        "inputTypes":rows.values().cloned().collect::<Vec<_>>(),
    });
    dui_lang_typescript::semantic_overlay::apply_semantic_overlay(&mut model, &oracle);
    model
}

fn watch_source_root(project: &Path) -> PathBuf {
    dui_lang_typescript::source_workspace(project).unwrap_or_else(|| project.to_owned())
}

fn watch_loop(
    inner: Arc<Inner>,
    project: PathBuf,
    entries: Vec<PathBuf>,
    archive_model: Arc<SourceModel>,
    mut astro_state: Option<Value>,
) {
    let source_root = watch_source_root(&project);
    let mut cache = ParseCache::for_source_root(&source_root, &project);
    let mut roots = dui_lang_typescript::WatchedEntries::default();
    let mut scan = scan_sources(&source_root);
    let mut source_edit_ns = 0;
    // A Next project can also archive an explicit component entry. Reuse its original
    // mapping mode so hot edits keep that component screen and its invalidation signal.
    let discovery = state_discovery(&inner);
    let mut semantic_service = tsx_map::start_semantic_service(&project);
    let mut semantic_rows = BTreeMap::new();
    let mut previous = archive_model;
    {
        match extract_current(
            &project,
            &source_root,
            &entries,
            &mut cache,
            &mut roots,
            &[],
            true,
            &discovery,
            &mut astro_state,
            previous.as_ref(),
            semantic_service.as_deref_mut(),
        ) {
            Ok((model, stats)) => {
                let mut model = apply_hot_semantic_overlay(
                    &source_root,
                    model,
                    &mut semantic_service,
                    &mut semantic_rows,
                    &[],
                    true,
                );
                crate::document_ancestry::carry_forward_document_ancestry(
                    previous.as_ref(),
                    &mut model,
                );
                let model = Arc::new(model);
                let changed_scan = Vec::new();
                if model != previous {
                    inner.executions.cancel_stale();
                    let (patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed_scan, &stats.parsed);
                    let projection = projected_state(&inner, &model, &entries, &discovery);
                    let (graph_patch, nodes, edges, discovery) = {
                        (
                            diff_graph(
                                &state_nodes(&inner),
                                &state_edges(&inner),
                                &state_discovery(&inner),
                                &projection.nodes,
                                &projection.edges,
                                &projection.discovery,
                            ),
                            projection.nodes,
                            projection.edges,
                            projection.discovery,
                        )
                    };
                    publish_state(&inner, |state| {
                        state.revision += 1;
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        state.reason = None;
                        state.model = ExecutionModel::new(Arc::clone(&model));
                        state.nodes = nodes;
                        state.edges = edges;
                        state.discovery = discovery;
                        if model_changed {
                            let mut patch = patch;
                            patch["baseRevision"] = json!(state.revision - 1);
                            state.patch = Some(patch);
                        }
                        if patch_has_changes(&graph_patch) {
                            state.graph_patch = Some(graph_patch);
                        } else {
                            state.graph_patch = None;
                        }
                    });
                    previous = model;
                } else {
                    publish_state(&inner, |state| {
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        state.reason = None;
                        // The archive may predate the watcher. The first extraction still publishes
                        // the current source as a patch relative to that immutable baseline.
                        if state.revision == 0 && state.model.source() != previous.as_ref() {
                            state.model = ExecutionModel::new(Arc::clone(&previous));
                        }
                    });
                }
            }
            Err(reason) => publish_state(&inner, |state| {
                state.status_revision += 1;
                state.watch_status = "stale";
                state.reason = Some(reason);
            }),
        }
        loop {
            let active = inner.client_active_until_ms.load(Ordering::Relaxed) >= now_millis();
            thread::sleep(if active {
                ACTIVE_POLL_INTERVAL
            } else {
                IDLE_POLL_INTERVAL
            });
            let scan_started = Instant::now();
            let scan_start_wall = hot_wall_ms();
            let first = scan_sources(&source_root);
            if first == scan {
                continue;
            }
            inner.executions.cancel_stale();
            let next = settle_changes(&scan, first, || {
                thread::sleep(ACTIVE_POLL_INTERVAL * 2);
                scan_sources(&source_root)
            });
            // Also cancel work queued while the editor was still saving.
            inner.executions.cancel_stale();
            if next == scan {
                continue;
            }
            let scan_ms = scan_started.elapsed().as_secs_f64() * 1000.0;
            let scan_end_wall = hot_wall_ms();
            let changed = scan_changed(&scan, &next);
            let edit = source_edit(&changed, &next);
            if let Some(time) = edit {
                source_edit_ns = source_edit_ns.max(time);
            }
            let runtime_changed = edit.is_some()
                || changed
                    .iter()
                    .any(|p| generated_output(p) || p.ends_with(".html") || p.ends_with(".htm"));
            let structure_changed = dependency_structure_changed(&scan, &next, &changed);
            scan = next;
            let changed_paths = semantic_changed_paths(&source_root, &changed);
            if let Some(service) = semantic_service.as_mut()
                && service
                    .warm_types(&changed_paths, structure_changed)
                    .is_err()
            {
                let _ = semantic_service.take();
                semantic_rows.clear();
            }
            let extraction_started = Instant::now();
            let extraction_start_wall = hot_wall_ms();
            match extract_current(
                &project,
                &source_root,
                &entries,
                &mut cache,
                &mut roots,
                &changed,
                structure_changed,
                &discovery,
                &mut astro_state,
                previous.as_ref(),
                semantic_service.as_deref_mut(),
            ) {
                Ok((model, stats)) => {
                    let mut model = apply_hot_semantic_overlay(
                        &source_root,
                        model,
                        &mut semantic_service,
                        &mut semantic_rows,
                        &changed,
                        structure_changed,
                    );
                    crate::document_ancestry::carry_forward_document_ancestry(
                        previous.as_ref(),
                        &mut model,
                    );
                    let model = Arc::new(model);
                    let extraction_ms = extraction_started.elapsed().as_secs_f64() * 1000.0;
                    let extraction_end_wall = hot_wall_ms();
                    let diff_started = Instant::now();
                    let (patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed, &stats.parsed);
                    let diff_ms = diff_started.elapsed().as_secs_f64() * 1000.0;
                    if !model_changed {
                        // A rebuild can change only the executed tree. Send a fresh
                        // revision even if the static projection is byte-identical.
                        if runtime_changed {
                            publish_state(&inner, |state| {
                                state.source_edit_ns = source_edit_ns;
                                state.revision += 1;
                                state.status_revision += 1;
                                state.watch_status = "ready";
                                state.reason = None;
                                state.patch = None;
                                state.graph_patch = None;
                            });
                        }
                        continue;
                    }
                    let projection_started = Instant::now();
                    let projection = projected_state(&inner, &model, &entries, &discovery);
                    let graph_patch = diff_graph(
                        &state_nodes(&inner),
                        &state_edges(&inner),
                        &state_discovery(&inner),
                        &projection.nodes,
                        &projection.edges,
                        &projection.discovery,
                    );
                    let projection_ms = projection_started.elapsed().as_secs_f64() * 1000.0;
                    let publish_started = Instant::now();
                    publish_state(&inner, |state| {
                        state.source_edit_ns = source_edit_ns;
                        state.revision += 1;
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        state.reason = None;
                        state.model = ExecutionModel::new(Arc::clone(&model));
                        state.nodes = projection.nodes;
                        state.edges = projection.edges;
                        state.discovery = projection.discovery;
                        if model_changed {
                            let mut patch = patch;
                            patch["baseRevision"] = json!(state.revision - 1);
                            state.patch = Some(patch);
                        }
                        state.graph_patch = patch_has_changes(&graph_patch).then_some(graph_patch);
                    });
                    let publish_ms = publish_started.elapsed().as_secs_f64() * 1000.0;
                    log_hot_timing(json!({
                        "kind":"hot-edit",
                        "scanStartWallMs":scan_start_wall,
                        "scanEndWallMs":scan_end_wall,
                        "scanMs":scan_ms,
                        "extractionStartWallMs":extraction_start_wall,
                        "extractionEndWallMs":extraction_end_wall,
                        "extractionMs":extraction_ms,
                        "diffMs":diff_ms,
                        "projectionMs":projection_ms,
                        "publishMs":publish_ms,
                        "publishWallMs":hot_wall_ms(),
                        "changedFiles":changed,
                        "parsedFiles":stats.parsed,
                        "reusedFiles":stats.reused.len(),
                    }));
                    previous = model;
                }
                Err(reason) => publish_state(&inner, |state| {
                    state.status_revision += 1;
                    state.watch_status = "stale";
                    state.reason = Some(reason);
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::{
        Component, Extractor, Language, Location, Placeholder, SourceFile,
    };

    #[test]
    fn html_directory_reload_reselects_new_files_without_widening_the_scope() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir(project.join("pages")).expect("folder");
        let write = |file: &str| {
            std::fs::write(
                project.join(file),
                "<html><head><title>X</title></head><body><main>X</main></body></html>",
            )
            .expect("html")
        };
        write("pages/first.html");
        write("outside.html");
        let baseline = dui_lang_html::extract_directory(project, Path::new("pages"))
            .expect("directory")
            .model;
        let discovery = crate::html_map::project_directory(
            &baseline,
            crate::html_map::HtmlDirectory {
                path: "pages",
                scope: dui_lang_html::DirectoryScope::Recursive,
            },
        )
        .discovery;
        write("pages/next.html");
        let (updated, _) = extract_current(
            project,
            project,
            &[PathBuf::from("pages/first.html")],
            &mut ParseCache::default(),
            &mut dui_lang_typescript::WatchedEntries::default(),
            &["pages/next.html".into()],
            true,
            &discovery,
            &mut None,
            &baseline,
            None,
        )
        .expect("reload");
        assert_eq!(updated.screens.len(), 2);
        assert!(
            updated
                .screens
                .iter()
                .all(|s| s.location.file.starts_with("pages/"))
        );
    }

    #[test]
    fn direct_html_reload_keeps_its_scope_after_replacement_and_rejects_unknown_scope() {
        use dui_lang_html::DirectoryScope;
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir_all(project.join("pages/children")).expect("folder");
        let write = |file: &str| {
            std::fs::write(
                project.join(file),
                "<html><head><title>Page</title></head><body>Text</body></html>",
            )
            .expect("html")
        };
        write("pages/first.html");
        let baseline = dui_lang_html::extract_directory_with_scope(
            project,
            Path::new("pages"),
            DirectoryScope::Direct,
        )
        .expect("directory")
        .model;
        let selection = crate::html_map::HtmlDirectory {
            path: "pages",
            scope: DirectoryScope::Direct,
        };
        let mut discovery = crate::html_map::project_directory(&baseline, selection).discovery;
        assert_eq!(discovery["htmlDirectoryScope"], "direct");
        let reload = |discovery: &Value| {
            extract_current(
                project,
                project,
                &[PathBuf::from("pages/first.html")],
                &mut ParseCache::default(),
                &mut dui_lang_typescript::WatchedEntries::default(),
                &["pages/next.html".into()],
                true,
                discovery,
                &mut None,
                &baseline,
                None,
            )
        };
        write("pages/children/child.html");
        write("pages/next.html");
        std::fs::remove_file(project.join("pages/first.html")).expect("delete");
        let (updated, _) = reload(&discovery).expect("reload");
        assert_eq!(updated.screens.len(), 1);
        assert_eq!(updated.screens[0].location.file, "pages/next.html");
        let selected = html_directory(&updated, &discovery)
            .expect("valid")
            .expect("directory");
        let refreshed = crate::html_map::project_directory(&updated, selected);
        assert_eq!(refreshed.discovery["htmlDirectoryScope"], "direct");
        discovery["htmlDirectoryScope"] = json!("unknown");
        assert!(reload(&discovery).is_err());
        discovery["htmlDirectoryScope"] = json!("direct");
        discovery["htmlDirectory"] = Value::Null;
        assert!(reload(&discovery).is_err());
    }

    #[test]
    fn an_explicit_entry_in_a_next_project_keeps_its_screen_after_a_save() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir(project.join("app")).expect("app");
        std::fs::write(
            project.join("app/page.tsx"),
            "export default function Page(){ return <main/> }",
        )
        .expect("page");
        let entry = PathBuf::from("Panel.tsx");
        let mut cache = ParseCache::default();
        let mut roots = dui_lang_typescript::WatchedEntries::default();
        for label in ["before", "after"] {
            std::fs::write(
                project.join(&entry),
                format!("export default function Panel(){{return <p>{label}</p>}}"),
            )
            .expect("entry");
            let baseline = model(vec![], vec![]);
            let (model, _) = extract_current(
                project,
                project,
                std::slice::from_ref(&entry),
                &mut cache,
                &mut roots,
                &[String::from("Panel.tsx")],
                true,
                &Value::Null,
                &mut None,
                &baseline,
                None,
            )
            .expect("extract");
            assert_eq!(model.screens.len(), 1);
            assert_eq!(model.screens[0].id, "Panel.tsx#Panel");
        }
    }

    #[test]
    fn workspace_member_entries_extract_from_the_declared_source_root() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        let project = root.join("apps/web");
        std::fs::create_dir_all(project.join("src")).expect("src");
        std::fs::write(
            root.join("pnpm-workspace.yaml"),
            "packages:
  - 'apps/*'
",
        )
        .expect("workspace");
        std::fs::write(project.join("package.json"), r#"{"name":"web"}"#).expect("manifest");
        std::fs::write(
            project.join("src/main.tsx"),
            "export default function App(){ return <main/> }",
        )
        .expect("entry");
        let source_root = watch_source_root(&project);
        assert_eq!(source_root, root.canonicalize().expect("root"));
        let entry = PathBuf::from("apps/web/src/main.tsx");
        let mut cache = ParseCache::for_source_root(&source_root, &project);
        let mut roots = dui_lang_typescript::WatchedEntries::default();
        let baseline = model(vec![], vec![]);
        let (extracted, _) = extract_current(
            &project,
            &source_root,
            std::slice::from_ref(&entry),
            &mut cache,
            &mut roots,
            &[],
            true,
            &Value::Null,
            &mut None,
            &baseline,
            None,
        )
        .expect("workspace extraction");
        assert!(
            extracted
                .files
                .iter()
                .any(|file| file.path == "apps/web/src/main.tsx")
        );
    }

    fn location(file: &str) -> Location {
        Location {
            file: file.into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        }
    }

    fn source_file(path: &str, sha256: &str, imports: &[&str]) -> SourceFile {
        SourceFile {
            path: path.into(),
            language: if path.ends_with(".css") {
                Language::Css
            } else {
                Language::Typescript
            },
            sha256: sha256.into(),
            imports: imports.iter().map(|import| (*import).to_owned()).collect(),
        }
    }

    fn component(id: &str, file: &str, text: &str) -> Component {
        Component {
            id: id.into(),
            name: id.rsplit('#').next().unwrap_or(id).into(),
            location: location(file),
            slots: vec![],
            root: Node::Placeholder(Placeholder {
                id: format!("{id}@0"),
                reason: text.into(),
                subject: None,
                location: location(file),
            }),
        }
    }

    fn model(files: Vec<SourceFile>, components: Vec<Component>) -> SourceModel {
        SourceModel {
            schema_version: dui_core::source_model::SCHEMA_VERSION,
            extractor: Extractor {
                name: "test".into(),
                version: "0".into(),
            },
            files,
            screens: vec![],
            components,
            document_style: None,
            document_ancestry: Vec::new(),
            built_css_cascade: None,
            motion: vec![],
            animations: vec![],
            item_schemas: vec![],
            session_reads: vec![],
            session_writes: vec![],
            fetch_reads: vec![],
            tokens: vec![],
            edges: vec![],
            redirect_edges: vec![],
            diagnostics: vec![],
            mock_values: vec![],
            viewport_values: vec![],
            environment: None,
            executed_document: None,
            text_selection: None,
        }
    }

    fn upsert_ids(patch: &Value, entity: &str) -> BTreeSet<String> {
        patch[entity]["upsert"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|value| value["id"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn in_place_save_and_build_burst_use_the_complete_change_set() {
        let before = SourceScan::from([("src/page.tsx".into(), (80, 1))]);
        let truncated = SourceScan::from([("src/page.tsx".into(), (0, 2))]);
        let written = SourceScan::from([("src/page.tsx".into(), (91, 3))]);
        let mut built = written.clone();
        built.insert("dist/client.js".into(), (500, 4));
        let mut samples = [written, built.clone(), built.clone()].into_iter();
        let next = settle_changes(&before, truncated, || {
            samples.next().expect("bounded rescan")
        });
        assert_eq!(next, built);
        let changed = scan_changed(&before, &next);
        assert_eq!(changed, ["dist/client.js", "src/page.tsx"]);
        assert_eq!(source_edit(&changed, &next), Some(3));
    }

    #[test]
    fn quiet_files_including_intentional_deletions_settle_on_one_rescan() {
        for scan in [
            SourceScan::new(),
            SourceScan::from([("file.tsx".into(), (0, 10))]),
        ] {
            let mut calls = 0;
            assert_eq!(
                settle_changes(&SourceScan::new(), scan.clone(), || {
                    calls += 1;
                    scan.clone()
                }),
                scan
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn quiet_truncation_waits_for_the_writer_but_publishes_an_empty_save() {
        let file = |len, time| SourceScan::from([("page.tsx".into(), (len, time))]);
        let before = file(80, 1);
        let empty = file(0, 2);
        let written = file(91, 3);
        let mut samples = [
            empty.clone(),
            empty.clone(),
            empty.clone(),
            written.clone(),
            written.clone(),
        ]
        .into_iter();
        assert_eq!(
            settle_changes(&before, empty.clone(), || samples
                .next()
                .expect("bounded samples")),
            written
        );
        assert_eq!(samples.len(), 0);
        let mut calls = 0;
        assert_eq!(
            settle_changes(&before, empty.clone(), || {
                calls += 1;
                empty.clone()
            }),
            empty
        );
        assert_eq!(calls, 5);
    }

    #[test]
    fn ordinary_saves_and_deletions_do_not_wait_for_truncation_grace() {
        let before = SourceScan::from([("page.tsx".into(), (80, 1)), ("empty.ts".into(), (0, 1))]);
        let mut written = before.clone();
        written.insert("page.tsx".into(), (91, 2));
        for next in [written, SourceScan::new()] {
            let mut calls = 0;
            assert_eq!(
                settle_changes(&before, next.clone(), || {
                    calls += 1;
                    next.clone()
                }),
                next
            );
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn continuously_changing_output_cannot_starve_updates() {
        let mut calls = 0;
        let next = settle_changes(&SourceScan::new(), SourceScan::new(), || {
            calls += 1;
            SourceScan::from([("dist/client.js".into(), (10, calls))])
        });
        assert_eq!(calls, 3);
        assert_eq!(next["dist/client.js"], (10, 3));
    }

    #[test]
    fn scan_changed_reports_each_changed_path_once() {
        let before = BTreeMap::from([("src/a.tsx".to_owned(), (10, 20))]);
        let after = BTreeMap::from([("src/a.tsx".to_owned(), (10, 21))]);
        assert_eq!(scan_changed(&before, &after), vec!["src/a.tsx"]);
    }

    #[test]
    fn nested_config_edit_refreshes_import_topology() {
        let temp = tempfile::tempdir().expect("project");
        let folder = temp.path().join("apps").join("office");
        std::fs::create_dir_all(&folder).expect("subproject");
        let path = folder.join("tsconfig.json");
        std::fs::write(&path, "{}").expect("original");
        let before = scan_sources(temp.path());
        std::fs::write(&path, "{\"compilerOptions\":{}}").expect("changed");
        let after = scan_sources(temp.path());
        let changed = scan_changed(&before, &after);
        assert_eq!(changed, ["apps/office/tsconfig.json"]);
        assert!(super::dependency_structure_changed(
            &before, &after, &changed
        ));
    }

    #[test]
    fn response_serializes_the_captured_model_only_for_snapshots() {
        let model = Arc::new(model(vec![], vec![]));
        let fields = json!({"kind":"snapshot","revision":2,"graph":{"nodes":[],"edges":[]}});
        let response = HotResponse {
            fields: fields.clone(),
            model: Some(ExecutionModel::new(Arc::clone(&model))),
        };
        let mut expected = fields;
        expected["model"] = serde_json::to_value(model.as_ref()).expect("model");
        assert_eq!(serde_json::to_value(response).expect("snapshot"), expected);
        for kind in ["patch", "unchanged"] {
            let fields = json!({"kind":kind,"revision":3});
            let response = HotResponse {
                fields: fields.clone(),
                model: None,
            };
            assert_eq!(serde_json::to_value(response).expect("metadata"), fields);
        }
    }

    #[test]
    fn identical_models_produce_an_empty_patch() {
        let model = model(
            vec![source_file("src/a.tsx", "same", &[])],
            vec![component("src/a.tsx#A", "src/a.tsx", "same")],
        );
        let (patch, changed) = diff_model(&model, &model, 0, &[], &[]);
        assert!(!changed);
        for entity in [
            "files",
            "screens",
            "components",
            "itemSchemas",
            "tokens",
            "edges",
        ] {
            assert_eq!(patch[entity]["upsert"], json!([]), "{entity} upsert");
            assert_eq!(patch[entity]["remove"], json!([]), "{entity} remove");
        }
    }

    #[test]
    fn source_edits_and_output_only_rebuilds_are_distinct() {
        let temp = tempfile::tempdir().expect("dir");
        let root = temp.path();
        for path in [
            "src/Page.tsx",
            "dist/main.js",
            ".next/static/chunks/a.mjs",
            ".next/cache/opaque.js",
            "build/chunk.cjs",
        ] {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("parent")).expect("parent");
            fs::write(file, "a").expect("file");
        }
        let before = scan_sources(root);
        assert_eq!(before.len(), 4);
        assert!(!before.contains_key(".next/cache/opaque.js"));
        assert!(source_edit(&["src/Page.tsx".to_owned()], &before).is_some());
        fs::write(root.join("dist/main.js"), "changed").expect("rebuild");
        fs::remove_file(root.join(".next/static/chunks/a.mjs")).expect("remove");
        let after = scan_sources(root);
        let changes = scan_changed(&before, &after);
        assert_eq!(changes.len(), 2);
        assert!(changes.iter().all(|path| generated_output(path)));
        assert_eq!(source_edit(&changes, &after), None);
    }

    #[test]
    fn scan_sources_includes_document_and_font_assets() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        std::fs::create_dir_all(root.join("src/assets")).expect("mkdir");
        std::fs::write(root.join("src/app.tsx"), "export default function App() {}").expect("tsx");
        std::fs::write(root.join("src/assets/font.woff2"), b"wOF2test").expect("font");
        std::fs::write(root.join("index.html"), "<html></html>").expect("html");
        let scan = scan_sources(root);
        assert!(scan.contains_key("src/app.tsx"));
        assert!(scan.contains_key("src/assets/font.woff2"));
        assert!(scan.contains_key("index.html"));
    }

    #[test]
    fn dependency_edits_mark_dependents_without_marking_unrelated_files() {
        let old = model(
            vec![
                source_file("src/app.tsx", "app", &["src/child.tsx"]),
                source_file("src/child.tsx", "child-before", &[]),
                source_file("src/other.tsx", "other", &[]),
            ],
            vec![
                component("src/app.tsx#App", "src/app.tsx", "before app"),
                component("src/child.tsx#Child", "src/child.tsx", "before child"),
                component("src/other.tsx#Other", "src/other.tsx", "same other"),
            ],
        );
        let mut new = old.clone();
        new.files[1].sha256 = "child-after".into();
        new.components[0].root = Node::Placeholder(Placeholder {
            id: "src/app.tsx#App@0".into(),
            reason: "after app".into(),
            subject: None,
            location: location("src/app.tsx"),
        });
        new.components[1].root = Node::Placeholder(Placeholder {
            id: "src/child.tsx#Child@0".into(),
            reason: "after child".into(),
            subject: None,
            location: location("src/child.tsx"),
        });
        let (patch, changed) = diff_model(&old, &new, 0, &["src/child.tsx".into()], &[]);
        assert!(changed);
        assert_eq!(
            patch["affectedFiles"],
            json!(["src/app.tsx", "src/child.tsx"])
        );
        assert_eq!(
            patch["affectedComponents"],
            json!(["src/app.tsx#App", "src/child.tsx#Child"])
        );
        assert_eq!(
            upsert_ids(&patch, "components"),
            BTreeSet::from([
                "src/app.tsx#App".to_owned(),
                "src/child.tsx#Child".to_owned()
            ])
        );
    }
}
