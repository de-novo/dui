//! Watches the sources and publishes each change to the session.

use super::{
    super::execution::ExecutionModel,
    diff::{diff_graph, diff_model, patch_has_changes},
    executed_routes::ExecutedRoutes,
    extraction::{ChangedSources, SourceExtractor, projected_model, projected_state},
    now_millis,
    pace::{Pace, Turn},
    screen_map::ScreenMap,
    source_scan::{
        SourceScan, dependency_structure_changed, generated_output, scan_changed, scan_sources,
        settle_changes, source_edit,
    },
    state::{HotState, Inner, publish_state, state_discovery, state_edges, state_nodes},
    timing::{Stopwatch, hot_wall_ms, log_hot_timing},
    type_overlay::TypeOverlay,
};
use crate::{document_ancestry::carry_forward_document_ancestry, tsx_map::SourceProjection};
use dui_core::source_model::SourceModel;
use dui_lang_typescript::{LoadStats, ParseCache, WatchedEntries};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    thread,
    time::{Duration, Instant},
};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(10);
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(super) fn watch_source_root(project: &Path) -> PathBuf {
    dui_lang_typescript::source_workspace(project).unwrap_or_else(|| project.to_owned())
}

/// What a session watches, and the archive that it starts with.
pub(super) struct Sources {
    pub(super) project: PathBuf,
    pub(super) entries: Vec<PathBuf>,
    pub(super) archive_model: Arc<SourceModel>,
    pub(super) astro_state: Option<Value>,
    pub(super) may_execute: bool,
}

pub(super) fn watch_loop(inner: Arc<Inner>, sources: Sources) {
    let mut watcher = Watcher::new(inner, sources);
    watcher.publish_first();
    watcher.follow_map();
    watcher.tell_pictures();
    loop {
        watcher.wait();
        if let Some(edit) = watcher.next_edit() {
            // A structural edit may introduce a page. Let one background
            // load give way during analysis, before its address is known.
            let waiting = if edit.structure_changed {
                watcher.inner.pictures()
            } else {
                Vec::new()
            };
            for pictures in &waiting {
                pictures.checking_routes(true);
            }
            watcher.publish_edit(&edit);
            watcher.follow_map();
            watcher.tell_pictures();
            // A rejected analysis keeps the map. It also releases the slot.
            for pictures in waiting {
                pictures.checking_routes(false);
            }
        }
        watcher.follow_router();
    }
}

struct Watcher {
    inner: Arc<Inner>,
    extractor: SourceExtractor,
    types: TypeOverlay,
    /// The screens that only the router of the project knows.
    routes: Option<ExecutedRoutes>,
    /// The files as they were when the last edit was noticed.
    scan: SourceScan,
    /// The saves after it, whose analysis stands back for the pictures of a running server.
    pace: Pace,
    source_edit_ns: u128,
    /// The model the clients have.
    previous: Arc<SourceModel>,
}

/// What there is to say about the routes of `model`: by the router that ran, or else what its
/// sources leave out.
fn routes_note(routes: Option<&ExecutedRoutes>, model: &SourceModel) -> Option<Value> {
    match routes {
        Some(routes) => routes.note().cloned(),
        None => crate::astro_map::settings_note(&model.diagnostics),
    }
}

/// A settled set of changed files.
struct Edit {
    changed: Vec<String>,
    structure_changed: bool,
    /// The edit can change what the app draws even when the source model stays the same.
    runtime_changed: bool,
    scan_timing: Value,
}

impl Watcher {
    fn new(inner: Arc<Inner>, sources: Sources) -> Self {
        let Sources {
            project,
            entries,
            archive_model,
            astro_state,
            may_execute,
        } = sources;
        let source_root = watch_source_root(&project);
        let cache = ParseCache::for_source_root(&source_root, &project);
        let scan = scan_sources(&source_root);
        let discovery = state_discovery(&inner);
        let types = TypeOverlay::start(&project);
        let routes = ExecutedRoutes::start(
            &archive_model,
            &discovery,
            (&project, &source_root),
            &entries,
            may_execute,
        );
        // The routes of the archive are shown before the sources were read for the first time.
        if let Ok(mut state) = inner.state.lock() {
            state.routes = routes_note(routes.as_ref(), &archive_model);
        }
        Self {
            inner,
            extractor: SourceExtractor {
                project,
                source_root,
                entries,
                discovery,
                cache,
                watched: WatchedEntries::default(),
                astro_state,
            },
            types,
            routes,
            scan,
            pace: Pace::default(),
            source_edit_ns: 0,
            previous: archive_model,
        }
    }

    /// Publishes the sources as they are now. The archive may predate the watcher, so this is
    /// a patch relative to that immutable baseline.
    fn publish_first(&mut self) {
        let everything = ChangedSources {
            paths: &[],
            structure_changed: true,
        };
        let extraction = Stopwatch::start();
        let (model, stats) = match self.extract(everything) {
            Ok(extracted) => extracted,
            Err(reason) => return self.mark_stale(reason),
        };
        log_hot_timing(json!({
            "kind":"hot-first",
            "extractionMs":extraction.elapsed_ms(),
            "parsedFiles":stats.parsed.len(),
            "reusedFiles":stats.reused.len(),
        }));
        if model == self.previous {
            return publish_state(&self.inner, |state| {
                mark_ready(state);
                if state.revision == 0 && state.model.source() != self.previous.as_ref() {
                    state.model = ExecutionModel::new(Arc::clone(&self.previous));
                }
            });
        }
        self.inner.executions.cancel_stale();
        let (patch, model_changed) = diff_model(&self.previous, &model, 0, &[], &stats.parsed);
        let (projection, graph_patch) = self.project(&model);
        self.publish_model(
            model,
            model_changed.then_some(patch),
            projection,
            graph_patch,
        );
    }

    fn wait(&self) {
        if !self.inner.pictures().is_empty() {
            return self.wait_beside_pictures();
        }
        let active = self.inner.client_active_until_ms.load(Ordering::Relaxed) >= now_millis();
        thread::sleep(if active {
            ACTIVE_POLL_INTERVAL
        } else {
            IDLE_POLL_INTERVAL
        });
    }

    /// Whoever needs the sources does not wait for the next look.
    fn wait_beside_pictures(&self) {
        let until = Instant::now() + self.pace.pause(Instant::now());
        while Instant::now() < until && !self.inner.sources_needed.load(Ordering::SeqCst) {
            thread::sleep(IDLE_POLL_INTERVAL);
        }
    }

    fn next_edit(&mut self) -> Option<Edit> {
        let source_root = self.extractor.source_root.clone();
        let timer = Stopwatch::start();
        let first = scan_sources(&source_root);
        let is_needed = self.inner.sources_needed.swap(false, Ordering::SeqCst);
        if first == self.scan {
            self.forget_saves();
            return None;
        }
        if !is_needed && self.stands_back(&first) {
            return None;
        }
        self.inner.executions.cancel_stale();
        let since = Instant::now();
        let sample = || {
            thread::sleep(ACTIVE_POLL_INTERVAL * 2);
            scan_sources(&source_root)
        };
        let next = settle_changes(&self.scan, first, || since.elapsed(), sample);
        // Also cancel work queued while the editor was still saving.
        self.inner.executions.cancel_stale();
        if next == self.scan {
            self.forget_saves();
            return None;
        }
        self.pace.end();
        let scan_timing = json!({
            "scanMs":timer.elapsed_ms(),
            "scanStartWallMs":timer.wall_ms,
            "scanEndWallMs":hot_wall_ms(),
        });
        let changed = scan_changed(&self.scan, &next);
        let edited = source_edit(&changed, &next);
        if let Some(time) = edited {
            self.source_edit_ns = self.source_edit_ns.max(time);
        }
        let runtime_changed = edited.is_some()
            || changed
                .iter()
                .any(|p| generated_output(p) || p.ends_with(".html") || p.ends_with(".htm"));
        let structure_changed = dependency_structure_changed(&self.scan, &next, &changed);
        self.scan = next;
        Some(Edit {
            changed,
            structure_changed,
            runtime_changed,
            scan_timing,
        })
    }

    /// Whether the files `scan` are analysed later, after the pictures of a running server. Until
    /// then it is said that the model is older than they are.
    fn stands_back(&mut self, scan: &SourceScan) -> bool {
        let pictures = self.inner.pictures();
        if pictures.is_empty() {
            return false;
        }
        let are_at_work = pictures.iter().any(|pictures| pictures.are_at_work());
        let now = Instant::now();
        match self.pace.turn(&self.scan, scan, are_at_work, now) {
            Turn::Analyse => false,
            Turn::Wait => true,
            Turn::Saved => {
                let files: BTreeSet<String> = scan_changed(&self.scan, scan).into_iter().collect();
                for pictures in pictures {
                    pictures.hear_of_saves(&files);
                }
                self.mark_stale("saved-sources-not-analysed-yet".to_owned());
                publish_state(&self.inner, |state| state.saved = files);
                true
            }
        }
    }

    /// The files are again what the model was made of.
    fn forget_saves(&mut self) {
        if self.pace.end() {
            publish_state(&self.inner, mark_ready);
            self.tell_pictures();
        }
    }

    /// The model is what the sources say, unless they could not be read.
    fn tell_pictures(&self) {
        if !self.is_ready() {
            return;
        }
        let map = self.map();
        for pictures in self.inner.pictures() {
            pictures.take_sources(&self.previous, map.as_deref());
        }
    }

    fn is_ready(&self) -> bool {
        let state = self.inner.state.lock();
        state.is_ok_and(|state| state.watch_status == "ready")
    }

    fn map(&self) -> Option<Arc<ScreenMap>> {
        self.inner.state.lock().ok()?.map.clone()
    }

    /// Takes in which screens the published model has.
    fn follow_map(&self) {
        if !self.is_ready() {
            return;
        }
        let SourceExtractor {
            entries, discovery, ..
        } = &self.extractor;
        let projection = projected_model(&self.previous, entries, discovery);
        let now = ScreenMap::new(projection, &self.previous.diagnostics);
        let next = match self.map() {
            Some(before) => before.follow(now),
            None => Some(now),
        };
        if let (Some(next), Ok(mut state)) = (next, self.inner.state.lock()) {
            state.map = Some(Arc::new(next));
        }
    }

    fn publish_edit(&mut self, edit: &Edit) {
        let changed = ChangedSources {
            paths: &edit.changed,
            structure_changed: edit.structure_changed,
        };
        if let Some(routes) = &mut self.routes {
            routes.hear(&edit.changed, Instant::now());
        }
        self.types.warm(&self.extractor.source_root, changed);
        let extraction = Stopwatch::start();
        let (model, stats) = match self.extract(changed) {
            Ok(extracted) => extracted,
            Err(reason) => return self.mark_stale(reason),
        };
        let extraction_ms = extraction.elapsed_ms();
        let extraction_end_wall = hot_wall_ms();
        let diff = Stopwatch::start();
        let (patch, model_changed) =
            diff_model(&self.previous, &model, 0, &edit.changed, &stats.parsed);
        let diff_ms = diff.elapsed_ms();
        if !model_changed {
            if edit.runtime_changed {
                self.publish_rebuild();
            } else {
                self.mark_ready_again();
            }
            return;
        }
        let projecting = Stopwatch::start();
        let (projection, graph_patch) = self.project(&model);
        let projection_ms = projecting.elapsed_ms();
        let publishing = Stopwatch::start();
        self.publish_model(model, Some(patch), projection, graph_patch);
        let publish_ms = publishing.elapsed_ms();
        log_hot_timing(json!({
            "kind":"hot-edit",
            "scanStartWallMs":edit.scan_timing["scanStartWallMs"],
            "scanEndWallMs":edit.scan_timing["scanEndWallMs"],
            "scanMs":edit.scan_timing["scanMs"],
            "extractionStartWallMs":extraction.wall_ms,
            "extractionEndWallMs":extraction_end_wall,
            "extractionMs":extraction_ms,
            "diffMs":diff_ms,
            "projectionMs":projection_ms,
            "publishMs":publish_ms,
            "publishWallMs":hot_wall_ms(),
            "changedFiles":edit.changed,
            "parsedFiles":stats.parsed,
            "reusedFiles":stats.reused.len(),
        }));
    }

    /// Publishes the routes of a router run that ended, and whether they may be old. Sources
    /// that cannot be read now have no model to put them in. Without a router it says what the
    /// routes of the sources leave out.
    fn follow_router(&mut self) {
        if !self.is_ready() {
            return;
        }
        let is_busy = self.inner.executions.is_busy()
            || (self.inner.pictures().iter()).any(|pictures| pictures.are_at_work());
        let now = Instant::now();
        let news = self
            .routes
            .as_mut()
            .and_then(|routes| routes.follow(is_busy, now));
        if let Some(mut model) = news {
            carry_forward_document_ancestry(self.previous.as_ref(), &mut model);
            if model != *self.previous {
                self.publish_routes(model);
            }
        }
        let note = routes_note(self.routes.as_ref(), &self.previous);
        let note = note.as_ref();
        let known = self.inner.state.lock().map(|state| state.routes.clone());
        if known.is_ok_and(|known| known.as_ref() != note) {
            publish_state(&self.inner, |state| {
                state.status_revision += 1;
                state.routes = note.cloned();
            });
        }
        // Also without news: pictures can begin before the first note was there to read.
        for pictures in self.inner.pictures() {
            pictures.take_routes_note(note);
        }
    }

    fn publish_routes(&mut self, model: SourceModel) {
        self.inner.executions.cancel_stale();
        let (patch, has_changed) = diff_model(&self.previous, &model, 0, &[], &[]);
        let (projection, graph_patch) = self.project(&model);
        let patch = has_changed.then_some(patch);
        self.publish_model(Arc::new(model), patch, projection, graph_patch);
        self.follow_map();
        self.tell_pictures();
    }

    fn extract(
        &mut self,
        changed: ChangedSources,
    ) -> Result<(Arc<SourceModel>, LoadStats), String> {
        let (model, stats) =
            self.extractor
                .extract(self.previous.as_ref(), changed, self.types.oracle())?;
        let mut model = self
            .types
            .apply(&self.extractor.source_root, model, changed);
        if let Some(routes) = &mut self.routes {
            routes.complete(&mut model);
        }
        carry_forward_document_ancestry(self.previous.as_ref(), &mut model);
        Ok((Arc::new(model), stats))
    }

    /// The new map and what changed in it since the published one.
    fn project(&self, model: &SourceModel) -> (SourceProjection, Value) {
        let inner = &self.inner;
        let SourceExtractor {
            entries, discovery, ..
        } = &self.extractor;
        let projection = projected_state(inner, &self.previous, model, entries, discovery);
        let graph_patch = diff_graph(
            &state_nodes(inner),
            &state_edges(inner),
            &state_discovery(inner),
            &projection.nodes,
            &projection.edges,
            &projection.discovery,
        );
        (projection, graph_patch)
    }

    fn publish_model(
        &mut self,
        model: Arc<SourceModel>,
        patch: Option<Value>,
        projection: SourceProjection,
        graph_patch: Value,
    ) {
        publish_state(&self.inner, |state| {
            state.source_edit_ns = self.source_edit_ns;
            state.revision += 1;
            mark_ready(state);
            state.model = ExecutionModel::new(Arc::clone(&model));
            state.nodes = projection.nodes;
            state.edges = projection.edges;
            state.discovery = projection.discovery;
            // Publish a change to the source settings with the map that explains it.
            // A router that ran owns its own note.
            if self.routes.is_none() && self.extractor.astro_state.is_some() {
                let note = routes_note(None, &model);
                if state.routes != note {
                    state.routes = note;
                    state.status_revision += 1;
                }
            }
            // Entity patches cannot replace extractor metadata when a source-only
            // map becomes a built model. Send a snapshot for that transition.
            state.patch = patch
                .filter(|_| self.previous.extractor == model.extractor)
                .map(|mut patch| {
                    patch["baseRevision"] = json!(state.revision - 1);
                    patch
                });
            state.graph_patch = patch_has_changes(&graph_patch).then_some(graph_patch);
        });
        self.previous = model;
    }

    /// A rebuild can change only the executed tree. Sends a fresh revision even if the static
    /// projection is byte-identical.
    fn publish_rebuild(&self) {
        publish_state(&self.inner, |state| {
            state.source_edit_ns = self.source_edit_ns;
            state.revision += 1;
            mark_ready(state);
            state.patch = None;
            state.graph_patch = None;
        });
    }

    /// The model is what it was, and is not older than the sources any more.
    fn mark_ready_again(&self) {
        if !self.is_ready() {
            publish_state(&self.inner, mark_ready);
        }
    }

    fn mark_stale(&self, reason: String) {
        publish_state(&self.inner, |state| {
            state.status_revision += 1;
            state.watch_status = "stale";
            state.reason = Some(reason);
        });
    }
}

fn mark_ready(state: &mut HotState) {
    state.status_revision += 1;
    state.watch_status = "ready";
    state.reason = None;
    state.saved.clear();
}
