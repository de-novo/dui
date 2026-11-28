//! Source watching and incremental source-model updates for the embedded viewer. This module
//! never writes to the immutable run archive and never starts an app host, browser or emulator.
//! A changed local font is re-read once and kept in this session so the viewer can serve the
//! new content hash; bytes already in the archive stay where they are.
use crate::tsx_map;
use dui_core::source_model::{FontSource, Node, SourceModel};
use dui_lang_typescript::{ParseCache, extract_entries_watched, extract_incremental_watched};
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
}

struct HotState {
    revision: u64,
    status_revision: u64,
    watch_status: &'static str,
    reason: Option<String>,
    model: Arc<SourceModel>,
    nodes: Vec<Value>,
    edges: Vec<Value>,
    discovery: Value,
    patch: Option<Value>,
    graph_patch: Option<Value>,
    /// Local font bytes whose content hash is not in the immutable archive.
    fonts: BTreeMap<String, Arc<[u8]>>,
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

fn scan_sources(root: &Path) -> BTreeMap<String, (u64, u128)> {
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
            if matches!(
                name.as_ref(),
                ".git" | "node_modules" | "target" | ".next" | ".dui"
            ) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                pending.push(path);
                continue;
            }
            let watched_extension = matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some(
                    "ts" | "tsx"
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
            if let Ok(relative) = path.strip_prefix(root) {
                if let Some(path) = relative.to_str() {
                    out.insert(
                        path.replace(std::path::MAIN_SEPARATOR, "/"),
                        (meta.len(), modified),
                    );
                }
            }
        }
    }
    out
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
                revision: 0,
                status_revision: 0,
                watch_status: "starting",
                reason: None,
                model: Arc::clone(&archive_model),
                nodes: archive_nodes,
                edges: archive_edges,
                discovery: archive_discovery,
                patch: None,
                graph_patch: None,
                fonts: BTreeMap::new(),
            }),
            changed: Condvar::new(),
            client_active_until_ms: AtomicU64::new(0),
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
    ) -> Value {
        let Ok(mut guard) = self.inner.state.lock() else {
            return json!({"status":"error","reason":"watch-state-poisoned"});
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
                    return json!({"status":"error","reason":"watch-state-poisoned"});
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
        if since.is_none() || stale_client {
            body["kind"] = json!("snapshot");
            if let Ok(model) = serde_json::to_value(guard.model.as_ref()) {
                body["model"] = model;
            }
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
        body
    }

    /// Bytes for a content-addressed font that the immutable archive does not contain.
    pub(crate) fn font_asset(&self, name: &str) -> Option<Arc<[u8]>> {
        self.inner
            .state
            .lock()
            .ok()?
            .fonts
            .get(name)
            .map(Arc::clone)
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

fn projected_state(
    inner: &Inner,
    model: &SourceModel,
    entries: &[PathBuf],
) -> tsx_map::SourceProjection {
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

fn extract_current(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    previous: &mut dui_lang_typescript::WatchedEntries,
    changed: &[String],
    dependency_structure_changed: bool,
    compose_next_routes: bool,
    astro_state: &mut Option<Value>,
) -> Result<(SourceModel, dui_lang_typescript::LoadStats), String> {
    if let Some(baseline) = astro_state.as_ref() {
        let extracted = crate::astro_map::extract(project, Some(baseline))
            .map_err(|(_, error)| error.to_string())?;
        *astro_state = Some(extracted.source_state);
        let stats = dui_lang_typescript::LoadStats {
            parsed: extracted
                .model
                .files
                .iter()
                .map(|file| file.path.clone())
                .collect(),
            reused: Vec::new(),
        };
        return Ok((extracted.model, stats));
    }
    let model = if let Some(entry) = html_entry(entries) {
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
    let (extracted, stats) = if let [entry] = entries {
        extract_incremental_watched(project, entry, cache, dependency_structure_changed)?
    } else {
        extract_entries_watched(
            project,
            entries,
            cache,
            dependency_structure_changed,
            previous,
            changed,
        )?
    };
    if !compose_next_routes {
        return Ok((extracted, stats));
    }
    let routes = crate::nextjs::discover_app_routes(project);
    if routes.is_empty() {
        Ok((extracted, stats))
    } else {
        crate::nextjs::attach_route_model(project, extracted, &routes).map(|model| (model, stats))
    }
}

struct HotFontPublish {
    stored: Vec<(String, Arc<[u8]>)>,
    reason: Option<String>,
}

fn font_asset_names(model: &SourceModel) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let Some(document) = &model.document_style else {
        return names;
    };
    for face in &document.font_faces {
        for source in &face.sources {
            let name = match source {
                FontSource::Asset { asset, .. } => Some(asset.as_str()),
                FontSource::External {
                    asset: Some(asset), ..
                } => Some(asset.as_str()),
                FontSource::External { asset: None, .. } => None,
            };
            if let Some(name) = name {
                names.insert(name.to_owned());
            }
        }
    }
    names
}

fn strip_unpublished_fonts(model: &mut SourceModel, failed: &BTreeSet<String>) {
    let Some(document) = model.document_style.as_mut() else {
        return;
    };
    for face in &mut document.font_faces {
        face.sources.retain(|source| match source {
            FontSource::Asset { asset, .. } => !failed.contains(asset),
            _ => true,
        });
    }
    document.font_faces.retain(|face| !face.sources.is_empty());
}

/// Read only local font assets whose content hash is not already in the archive or this
/// session. A text edit whose font names are unchanged reads nothing. A failed re-check
/// removes that hash from the model so the card does not request a missing URL.
fn materialize_changed_fonts(
    project: &Path,
    archived: &BTreeSet<String>,
    already: &BTreeSet<String>,
    model: &mut SourceModel,
) -> HotFontPublish {
    let mut wanted: BTreeMap<String, (String, String, u64)> = BTreeMap::new();
    if let Some(document) = &model.document_style {
        for face in &document.font_faces {
            for source in &face.sources {
                let FontSource::Asset {
                    path,
                    asset,
                    sha256,
                    bytes,
                    ..
                } = source
                else {
                    continue;
                };
                if archived.contains(asset) || already.contains(asset) {
                    continue;
                }
                wanted
                    .entry(asset.clone())
                    .or_insert_with(|| (path.clone(), sha256.clone(), *bytes));
            }
        }
    }
    if wanted.is_empty() {
        return HotFontPublish {
            stored: Vec::new(),
            reason: None,
        };
    }
    let mut stored = Vec::new();
    let mut failed = BTreeSet::new();
    let mut reason = None;
    for (asset, (path, sha256, bytes)) in wanted {
        match tsx_map::read_verified_local_font(project, &path, &asset, &sha256, bytes) {
            Ok(data) => stored.push((asset, Arc::<[u8]>::from(data))),
            Err(error) => {
                if reason.is_none() {
                    reason = Some(error);
                }
                failed.insert(asset);
            }
        }
    }
    if !failed.is_empty() {
        strip_unpublished_fonts(model, &failed);
    }
    HotFontPublish { stored, reason }
}

fn take_hot_fonts(
    inner: &Inner,
    project: &Path,
    archived: &BTreeSet<String>,
    model: &mut SourceModel,
) -> HotFontPublish {
    let already = inner
        .state
        .lock()
        .map(|state| state.fonts.keys().cloned().collect())
        .unwrap_or_default();
    materialize_changed_fonts(project, archived, &already, model)
}

fn store_hot_fonts(state: &mut HotState, publish: &HotFontPublish) {
    for (name, bytes) in &publish.stored {
        state
            .fonts
            .entry(name.clone())
            .or_insert_with(|| Arc::clone(bytes));
    }
    state.reason.clone_from(&publish.reason);
}

/// A document-style change has no entity in the incremental patch. Drop the patch so the
/// client replaces the model and sees the new font hash. Other publishes keep today's patch.
fn retained_hot_patch(
    existing: Option<Value>,
    next: Value,
    model_changed: bool,
    style_changed: bool,
) -> Option<Value> {
    if style_changed {
        None
    } else if model_changed {
        Some(next)
    } else {
        existing
    }
}

fn watch_loop(
    inner: Arc<Inner>,
    project: PathBuf,
    entries: Vec<PathBuf>,
    archive_model: Arc<SourceModel>,
    mut astro_state: Option<Value>,
) {
    let mut cache = ParseCache::default();
    let mut roots = dui_lang_typescript::WatchedEntries::default();
    let mut scan = scan_sources(&project);
    // A Next project can also archive an explicit component entry. Reuse its original
    // mapping mode so hot edits keep that component screen and its invalidation signal.
    let compose_next_routes = state_discovery(&inner)["sourceModel"]["kind"] == "next-app-router";
    let archived_fonts = font_asset_names(&archive_model);
    let mut previous = archive_model;
    loop {
        match extract_current(
            &project,
            &entries,
            &mut cache,
            &mut roots,
            &[],
            true,
            compose_next_routes,
            &mut astro_state,
        ) {
            Ok((mut model, stats)) => {
                let fonts = take_hot_fonts(&inner, &project, &archived_fonts, &mut model);
                let style_changed = previous.document_style != model.document_style;
                let model = Arc::new(model);
                let changed_scan = Vec::new();
                if model != previous {
                    let (patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed_scan, &stats.parsed);
                    let projection = projected_state(&inner, &model, &entries);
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
                        state.model = Arc::clone(&model);
                        state.nodes = nodes;
                        state.edges = edges;
                        state.discovery = discovery;
                        let mut patch = patch;
                        patch["baseRevision"] = json!(state.revision - 1);
                        state.patch = retained_hot_patch(
                            state.patch.clone(),
                            patch,
                            model_changed,
                            style_changed,
                        );
                        if patch_has_changes(&graph_patch) {
                            state.graph_patch = Some(graph_patch);
                        } else {
                            state.graph_patch = None;
                        }
                        store_hot_fonts(state, &fonts);
                    });
                    previous = model;
                } else if fonts.reason.is_some() {
                    publish_state(&inner, |state| {
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        store_hot_fonts(state, &fonts);
                    });
                } else {
                    publish_state(&inner, |state| {
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        state.reason = None;
                        // The archive may predate the watcher. The first extraction still publishes
                        // the current source as a patch relative to that immutable baseline.
                        if state.revision == 0 && state.model.as_ref() != previous.as_ref() {
                            state.model = Arc::clone(&previous);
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
            let next = scan_sources(&project);
            let scan_ms = scan_started.elapsed().as_secs_f64() * 1000.0;
            let scan_end_wall = hot_wall_ms();
            if next == scan {
                continue;
            }
            let changed = scan_changed(&scan, &next);
            let structure_changed = dependency_structure_changed(&scan, &next, &changed);
            scan = next;
            let extraction_started = Instant::now();
            let extraction_start_wall = hot_wall_ms();
            match extract_current(
                &project,
                &entries,
                &mut cache,
                &mut roots,
                &changed,
                structure_changed,
                compose_next_routes,
                &mut astro_state,
            ) {
                Ok((mut model, stats)) => {
                    let fonts = take_hot_fonts(&inner, &project, &archived_fonts, &mut model);
                    let style_changed = previous.document_style != model.document_style;
                    let model = Arc::new(model);
                    let extraction_ms = extraction_started.elapsed().as_secs_f64() * 1000.0;
                    let extraction_end_wall = hot_wall_ms();
                    let diff_started = Instant::now();
                    let (patch, model_changed) =
                        diff_model(&previous, &model, 0, &changed, &stats.parsed);
                    let diff_ms = diff_started.elapsed().as_secs_f64() * 1000.0;
                    if model == previous && fonts.reason.is_none() && fonts.stored.is_empty() {
                        continue;
                    }
                    if model == previous {
                        publish_state(&inner, |state| {
                            state.status_revision += 1;
                            state.watch_status = "ready";
                            store_hot_fonts(state, &fonts);
                        });
                        continue;
                    }
                    let projection_started = Instant::now();
                    let projection = projected_state(&inner, &model, &entries);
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
                        state.revision += 1;
                        state.status_revision += 1;
                        state.watch_status = "ready";
                        state.model = Arc::clone(&model);
                        state.nodes = projection.nodes;
                        state.edges = projection.edges;
                        state.discovery = projection.discovery;
                        let mut patch = patch;
                        patch["baseRevision"] = json!(state.revision - 1);
                        state.patch = retained_hot_patch(
                            state.patch.clone(),
                            patch,
                            model_changed,
                            style_changed,
                        );
                        state.graph_patch = patch_has_changes(&graph_patch).then_some(graph_patch);
                        store_hot_fonts(state, &fonts);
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
            let (model, _) = extract_current(
                project,
                std::slice::from_ref(&entry),
                &mut cache,
                &mut roots,
                &[String::from("Panel.tsx")],
                true,
                false,
                &mut None,
            )
            .expect("extract");
            assert_eq!(model.screens.len(), 1);
            assert_eq!(model.screens[0].id, "Panel.tsx#Panel");
        }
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
            item_schemas: vec![],
            tokens: vec![],
            edges: vec![],
            diagnostics: vec![],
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
            location: location("src/app.tsx"),
        });
        new.components[1].root = Node::Placeholder(Placeholder {
            id: "src/child.tsx#Child@0".into(),
            reason: "after child".into(),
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

    fn digest(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(bytes))
    }

    fn font_bytes(fill: u8) -> Vec<u8> {
        let mut bytes = b"wOF2".to_vec();
        bytes.extend(std::iter::repeat(fill).take(32));
        bytes
    }

    fn font_model(path: &str, bytes: &[u8]) -> SourceModel {
        use dui_core::source_model::{DocumentStyle, FontFace, FontSource, Origin};
        let sha256 = digest(bytes);
        let mut model = model(vec![], vec![]);
        model.document_style = Some(DocumentStyle {
            font_faces: vec![FontFace {
                id: format!("{path}#face"),
                family: "Fixture".into(),
                style: Some("normal".into()),
                weight: Some("400".into()),
                stretch: None,
                display: None,
                unicode_range: None,
                stylesheet: Some("style.css".into()),
                stylesheet_sha256: None,
                sources: vec![FontSource::Asset {
                    path: path.into(),
                    asset: format!("asset-{sha256}.woff2"),
                    sha256,
                    bytes: bytes.len() as u64,
                    format: Some("woff2".into()),
                    license: None,
                }],
                origin: Origin::Syntax,
                location: location(path),
            }],
            ..DocumentStyle::default()
        });
        model
    }

    #[test]
    fn an_archived_font_is_not_reread_on_a_text_edit() {
        let project = tempfile::tempdir().expect("project");
        let archive = project.path().join("run-archive");
        std::fs::create_dir(&archive).expect("archive");
        let frozen = archive.join("kept.woff2");
        std::fs::write(&frozen, b"wOF2frozen-stays").expect("frozen");
        let mut model = font_model("mark.woff2", &font_bytes(1));
        let archived = font_asset_names(&model);
        let publish =
            materialize_changed_fonts(project.path(), &archived, &BTreeSet::new(), &mut model);
        assert!(publish.stored.is_empty());
        assert!(publish.reason.is_none());
        assert_eq!(model.document_style.expect("style").font_faces.len(), 1);
        assert_eq!(std::fs::read(&frozen).expect("frozen"), b"wOF2frozen-stays");
    }

    #[test]
    fn a_changed_font_hash_is_materialized_without_rewriting_archive_bytes() {
        let project = tempfile::tempdir().expect("project");
        let old = font_bytes(2);
        let new = font_bytes(3);
        std::fs::write(project.path().join("old.woff2"), &old).expect("old");
        std::fs::write(project.path().join("mark.woff2"), &new).expect("new");
        let archived = font_asset_names(&font_model("old.woff2", &old));
        let archive = project.path().join("run-archive");
        std::fs::create_dir(&archive).expect("archive");
        let frozen_name = archived.iter().next().expect("old asset").clone();
        let frozen = archive.join(&frozen_name);
        std::fs::write(&frozen, &old).expect("frozen");
        let mut model = font_model("mark.woff2", &new);
        let publish =
            materialize_changed_fonts(project.path(), &archived, &BTreeSet::new(), &mut model);
        assert!(publish.reason.is_none());
        assert_eq!(publish.stored.len(), 1);
        assert_eq!(&publish.stored[0].1[..], &new[..]);
        assert_eq!(std::fs::read(&frozen).expect("frozen"), old);
        assert!(!archive.join(&publish.stored[0].0).exists());
        let session = session_with_font(&publish.stored[0].0, &publish.stored[0].1);
        assert_eq!(
            session.font_asset(&publish.stored[0].0).unwrap().as_ref(),
            &new[..]
        );
        assert!(session.font_asset(&frozen_name).is_none());
    }

    #[test]
    fn a_failed_font_hash_is_omitted_until_a_valid_retry() {
        let project = tempfile::tempdir().expect("project");
        std::fs::write(project.path().join("mark.woff2"), b"wOF2stale").expect("stale");
        let bytes = font_bytes(4);
        let mut model = font_model("mark.woff2", &bytes);
        let first = materialize_changed_fonts(
            project.path(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &mut model,
        );
        assert!(first.stored.is_empty());
        assert!(first.reason.is_some());
        assert!(model.document_style.expect("style").font_faces.is_empty());

        std::fs::write(project.path().join("mark.woff2"), &bytes).expect("valid");
        let mut retry = font_model("mark.woff2", &bytes);
        let second = materialize_changed_fonts(
            project.path(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &mut retry,
        );
        assert!(second.reason.is_none());
        assert_eq!(second.stored.len(), 1);
        assert_eq!(&second.stored[0].1[..], &bytes[..]);
        assert_eq!(retry.document_style.expect("style").font_faces.len(), 1);
    }

    #[test]
    fn a_font_style_change_drops_the_incremental_entity_patch() {
        let existing = Some(json!({"baseRevision": 1}));
        let next = json!({"files":{"upsert":[1],"remove":[]}});
        assert!(retained_hot_patch(existing.clone(), next.clone(), true, true).is_none());
        assert!(retained_hot_patch(existing.clone(), next.clone(), false, true).is_none());
        assert_eq!(
            retained_hot_patch(existing.clone(), next.clone(), true, false).expect("patch")["files"]
                ["upsert"],
            json!([1])
        );
        assert_eq!(
            retained_hot_patch(existing, next, false, false).expect("existing")["baseRevision"],
            json!(1)
        );
    }

    fn session_with_font(name: &str, bytes: &[u8]) -> HotSession {
        use std::sync::{Arc, Condvar, Mutex, atomic::AtomicU64};
        let mut fonts = BTreeMap::new();
        fonts.insert(name.to_owned(), Arc::<[u8]>::from(bytes));
        HotSession {
            inner: Arc::new(Inner {
                state: Mutex::new(HotState {
                    revision: 1,
                    status_revision: 1,
                    watch_status: "ready",
                    reason: None,
                    model: Arc::new(model(vec![], vec![])),
                    nodes: vec![],
                    edges: vec![],
                    discovery: Value::Null,
                    patch: None,
                    graph_patch: None,
                    fonts,
                }),
                changed: Condvar::new(),
                client_active_until_ms: AtomicU64::new(0),
            }),
        }
    }
}
