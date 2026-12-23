//! Watches the sources and publishes each change to the session.

use super::{
    super::execution::ExecutionModel,
    diff::{diff_graph, diff_model, patch_has_changes},
    extraction::{ChangedSources, SourceExtractor, projected_state},
    now_millis,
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
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    thread,
    time::Duration,
};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(10);
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(super) fn watch_source_root(project: &Path) -> PathBuf {
    dui_lang_typescript::source_workspace(project).unwrap_or_else(|| project.to_owned())
}

pub(super) fn watch_loop(
    inner: Arc<Inner>,
    project: PathBuf,
    entries: Vec<PathBuf>,
    archive_model: Arc<SourceModel>,
    astro_state: Option<Value>,
) {
    let mut watcher = Watcher::new(inner, project, entries, archive_model, astro_state);
    watcher.publish_first();
    loop {
        watcher.wait();
        if let Some(edit) = watcher.next_edit() {
            watcher.publish_edit(&edit);
        }
    }
}

struct Watcher {
    inner: Arc<Inner>,
    extractor: SourceExtractor,
    types: TypeOverlay,
    /// The files as they were when the last edit was noticed.
    scan: SourceScan,
    source_edit_ns: u128,
    /// The model the clients have.
    previous: Arc<SourceModel>,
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
    fn new(
        inner: Arc<Inner>,
        project: PathBuf,
        entries: Vec<PathBuf>,
        archive_model: Arc<SourceModel>,
        astro_state: Option<Value>,
    ) -> Self {
        let source_root = watch_source_root(&project);
        let cache = ParseCache::for_source_root(&source_root, &project);
        let scan = scan_sources(&source_root);
        let discovery = state_discovery(&inner);
        let types = TypeOverlay::start(&project);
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
            scan,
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
        let (model, stats) = match self.extract(everything) {
            Ok(extracted) => extracted,
            Err(reason) => return self.mark_stale(reason),
        };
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
        let active = self.inner.client_active_until_ms.load(Ordering::Relaxed) >= now_millis();
        thread::sleep(if active {
            ACTIVE_POLL_INTERVAL
        } else {
            IDLE_POLL_INTERVAL
        });
    }

    fn next_edit(&mut self) -> Option<Edit> {
        let source_root = &self.extractor.source_root;
        let timer = Stopwatch::start();
        let first = scan_sources(source_root);
        if first == self.scan {
            return None;
        }
        self.inner.executions.cancel_stale();
        let next = settle_changes(&self.scan, first, || {
            thread::sleep(ACTIVE_POLL_INTERVAL * 2);
            scan_sources(source_root)
        });
        // Also cancel work queued while the editor was still saving.
        self.inner.executions.cancel_stale();
        if next == self.scan {
            return None;
        }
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

    fn publish_edit(&mut self, edit: &Edit) {
        let changed = ChangedSources {
            paths: &edit.changed,
            structure_changed: edit.structure_changed,
        };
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
        carry_forward_document_ancestry(self.previous.as_ref(), &mut model);
        Ok((Arc::new(model), stats))
    }

    /// The new map and what changed in it since the published one.
    fn project(&self, model: &SourceModel) -> (SourceProjection, Value) {
        let inner = &self.inner;
        let SourceExtractor {
            entries, discovery, ..
        } = &self.extractor;
        let projection = projected_state(inner, model, entries, discovery);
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
            state.patch = patch.map(|mut patch| {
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
}
