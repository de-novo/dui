//! Owns when a cached expansion may stand for a new execution, and when a new one is cached.

use super::{
    super::{
        build_evidence::{self, Hashes},
        execution_dependencies::{
            build_after_edit, hash_execution_dependencies, stable_dependencies,
        },
        expansion_cache::{
            ExecutedExpansionCacheEntry, executed_cache_path, execution_cache_key,
            read_executed_cache, write_executed_cache,
        },
        probe_context::ProbeContext,
        request::PrepareModelRequest,
    },
    first_run::ExecutedRun,
    plan::ExecutionPlan,
    stop::Stop,
};
use std::path::PathBuf;

const STALE_BUILD: &str = "execution-input-missing: built artifacts predate the live source edit";
const CHANGED_BUILD: &str =
    "execution-input-missing: runtime file bytes changed or were absent from the build proof";
const CHANGED_MEANWHILE: &str = "execution-input-missing: built artifacts changed during execution";

/// Whether an execution failed only because the build is no longer the one it started with.
pub(crate) fn build_changed(failure: &str) -> bool {
    [CHANGED_BUILD, CHANGED_MEANWHILE].contains(&failure)
}

/// Where the expansion of one exact execution is cached.
pub(super) struct CacheSlot {
    key: serde_json::Value,
    path: PathBuf,
}

impl CacheSlot {
    /// The slot of `context`, or `None` when this request cannot be cached.
    pub(super) fn of(
        context: &ProbeContext,
        plan: &ExecutionPlan,
        request: &PrepareModelRequest<'_>,
    ) -> Option<Self> {
        // What a running server answers next is not known from files.
        // An action needs a live target and a fresh observed prefix. Avoid
        // persisting samples or treating a previous report as another run.
        if context.served
            || context
                .state
                .get(super::super::action_replay::BINDING)
                .is_some()
        {
            return None;
        }
        let (key, key_hash) = execution_cache_key(
            context,
            &plan.context.base_url,
            plan.detect_hash_routing,
            request.model_sha256,
            request.inputs,
            request.state,
            request.expand_options?,
        )?;
        let path = executed_cache_path(&key_hash)?;
        Some(Self { key, path })
    }

    /// The entry of this slot. A request that keeps the model it ran does not take one: an
    /// entry holds only what came out of the model.
    pub(super) fn read_for(
        &self,
        request: &PrepareModelRequest<'_>,
    ) -> Option<ExecutedExpansionCacheEntry> {
        if request.options.keep_model {
            return None;
        }
        read_executed_cache(&self.path, &self.key)
    }
}

/// Whether `entry`, found before anything ran, still describes the build on disk.
pub(super) fn check_before_execution(
    entry: &ExecutedExpansionCacheEntry,
    plan: &ExecutionPlan,
) -> Result<(), Stop> {
    if !build_after_edit(plan.options.source_edit_ns, entry.dependencies.keys())
        || !build_evidence::current(&plan.context.build.pinned)
    {
        return Err(Stop::fallback(STALE_BUILD));
    }
    Ok(())
}

/// Whether `entry`, found after resource discovery, agrees with the bytes the discovery
/// probes just consumed.
pub(super) fn check_after_discovery(
    entry: &ExecutedExpansionCacheEntry,
    plan: &ExecutionPlan,
) -> Result<(), Stop> {
    if !build_after_edit(plan.options.source_edit_ns, entry.dependencies.keys()) {
        return Err(Stop::fallback(STALE_BUILD));
    }
    let Some((observed, _)) = plan.context.build.verified() else {
        return Err(Stop::fallback(CHANGED_BUILD));
    };
    if !observed
        .iter()
        .all(|(path, sha)| entry.dependencies.get(path) == Some(sha))
    {
        return Err(Stop::fallback(CHANGED_BUILD));
    }
    Ok(())
}

/// The built files as they were when the execution started.
pub(super) struct BuildSnapshot {
    pub(super) start_ns: u128,
    pub(super) before: Option<Hashes>,
}

/// Proves the build stayed the same while `run` executed, records the proof in its output and
/// caches the expansion. Returns the files the result depends on.
pub(super) fn verify_and_cache(
    slot: Option<&CacheSlot>,
    plan: &ExecutionPlan,
    active: &ProbeContext,
    snapshot: BuildSnapshot,
    run: &mut ExecutedRun,
    expanded: Option<&dui_expand::ExpandedModel>,
) -> Result<Hashes, Stop> {
    let source_edit_ns = plan.options.source_edit_ns;
    let Some((dependencies, summary)) = plan.context.build.verified() else {
        return Err(Stop::fallback(CHANGED_BUILD));
    };
    run.output["metrics"]["buildEvidence"] = summary;
    if slot.is_none() && source_edit_ns == 0 {
        return Ok(dependencies);
    }
    let after = hash_execution_dependencies(&active.artifact_root, &run.files);
    if source_edit_ns != 0
        && !build_after_edit(source_edit_ns, dependencies.keys())
        && !after
            .as_ref()
            .is_some_and(|files| build_after_edit(source_edit_ns, files.keys()))
    {
        return Err(Stop::fallback(STALE_BUILD));
    }
    let (Some(before), Some(mut after)) = (snapshot.before, after) else {
        return Ok(dependencies);
    };
    if !stable_dependencies(&before, &after, snapshot.start_ns) {
        return Err(Stop::fallback(CHANGED_MEANWHILE));
    }
    if plan.context.server_html_tempdir.is_none()
        && let (Some(slot), Some(expanded)) = (slot, expanded)
    {
        if dependencies
            .iter()
            .any(|(path, sha)| after.get(path).is_some_and(|other| other != sha))
        {
            return Err(Stop::fallback(CHANGED_BUILD));
        }
        after.extend(dependencies.clone());
        write_executed_cache(&slot.path, &slot.key, expanded, &run.output, &after);
    }
    Ok(dependencies)
}
