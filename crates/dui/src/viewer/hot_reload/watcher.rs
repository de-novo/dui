//! Watches the sources and publishes each change to the session.

use super::{
    super::execution::ExecutionModel,
    diff::{diff_graph, diff_model, patch_has_changes},
    extraction::{extract_current, projected_state},
    now_millis,
    source_scan::{
        dependency_structure_changed, generated_output, scan_changed, scan_sources, settle_changes,
        source_edit,
    },
    state::{Inner, publish_state, state_discovery, state_edges, state_nodes},
    timing::{hot_wall_ms, log_hot_timing},
    type_overlay::{apply_hot_semantic_overlay, semantic_changed_paths},
};
use crate::tsx_map;
use dui_core::source_model::SourceModel;
use dui_lang_typescript::ParseCache;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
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

pub(super) fn watch_loop(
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
