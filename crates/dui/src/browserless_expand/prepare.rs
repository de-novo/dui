//! Owns preparing the executed model of one selected component, from request to proven result.

use super::{
    backend_requests::{MOCKED_ANSWERS, REQUEST_STATES, mocked_answers, offered_states},
    build_evidence::{Evidence, Hashes},
    evidence_values::record_evidence,
    execution_dependencies::hash_execution_dependencies,
    expansion_cache::ExecutedExpansionCacheEntry,
    observed_redirect::{
        ObservedRedirectDecision, ObservedRedirectProof, ObservedRoute,
        attach_observed_redirect_report, prove_observed_redirect, report_observed_gate_states,
    },
    probe_context::{ProbeContext, ProbeFailure},
    request::{ExecutionPreparation, PrepareModelRequest, PreparedExpansion, reown_preparation},
    routes::{normalize_route_path, route_from_url},
    runtime_fonts,
    shown_state::{blank_picture, first_that_draws, note_empty_page, note_unmounted_page},
    time_diagnostics::{forget_late_changes, timing_evidence},
};
use dui_core::source_model::SourceModel;
use first_run::{ExecutedRun, FirstRun, document_files, execute_first};
use layout_bridge::{BridgeStop, LayoutBridge};
use plan::{ExecutionPlan, plan_execution};
use report::write_execution_report_augmented;
pub(crate) use reuse::build_changed;
use reuse::{
    BuildSnapshot, CacheSlot, check_after_discovery, check_before_execution, verify_and_cache,
};
use serde_json::{Map, Value, json};
use session_search::{choose_run, record_session_states};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, sync::Arc};
use stop::Stop;

mod answers;
mod bridge_report;
mod built_document;
mod cache_file;
mod client_entry;
mod first_run;
mod follow;
mod frames;
mod kept;
mod kept_answers;
mod kept_containers;
mod last_layout;
mod layout_bridge;
mod limits;
mod live_replies;
mod measurement_schedule;
mod more_questions;
mod open_layout;
mod opened_before;
mod opening;
mod own_sign_in;
mod plan;
mod report;
mod reuse;
mod round_expansion;
mod route_document;
mod second_run;
mod server_forward;
mod session_search;
mod session_values;
mod shown_opening;
mod stop;
mod worker_settings;

pub use follow::{ServedStep, Unconfirmed};
pub use kept::KeptDocument;
pub(crate) use kept::StaysOpen;
pub(super) use kept_answers::StartingAnswers;
pub(crate) use shown_opening::load_served_model;
pub use shown_opening::served_model;

pub fn prepare_model<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    prepare_page(model, request, &[])
}

/// Prepares one page and the pages inside its frames. `above` holds the addresses of the pages
/// around it.
fn prepare_page<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    above: &[url::Url],
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    let with_frames = |request: &PrepareModelRequest<'_>| {
        let mut preparation = prepare(model, request, None)?;
        frames::open_frames(model, request, &mut preparation, above);
        Ok(preparation)
    };
    first_that_draws(request, with_frames(request)?, with_frames)
}

/// `observed_redirect` is the report of a redirect already followed once. No second one is.
fn prepare<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    observed_redirect: Option<&Value>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    let unexecuted = |failure: Option<String>, evidence: Option<Value>| ExecutionPreparation {
        dependencies: Default::default(),
        cache_reads: Default::default(),
        model: Cow::Borrowed(model),
        evidence,
        failure,
        expanded: None,
        runtime_fonts: Default::default(),
        served: Default::default(),
    };
    if !request.options.enabled {
        return Ok(unexecuted(None, None));
    }
    let mut build = None;
    match prepare_executed(model, request, observed_redirect, &mut build) {
        Ok(preparation) => Ok(preparation),
        Err(Stop::Fallback { reason, evidence }) => {
            let asked = build.map(|build| build.asked()).unwrap_or_default();
            let mut preparation = unexecuted(Some(reason), evidence);
            preparation.served.inputs = asked.inputs;
            preparation.served.changed = asked.changed;
            Ok(preparation)
        }
        Err(Stop::Failure(failure)) => Err(failure),
    }
}

fn prepare_executed<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    observed_redirect: Option<&Value>,
    build: &mut Option<Arc<Evidence>>,
) -> Result<ExecutionPreparation<'a>, Stop> {
    let plan = plan_execution(model, request)?;
    *build = Some(Arc::clone(&plan.context.build));
    let request = &PrepareModelRequest {
        options: &plan.options,
        ..*request
    };
    let start_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    if let Some(entry) =
        CacheSlot::of(&plan.context, &plan, request).and_then(|slot| slot.read_for(request))
    {
        check_before_execution(&entry, &plan)?;
        return cached_preparation(model, request, &plan, entry, observed_redirect);
    }
    let files = document_files(&plan.context);
    let build = BuildSnapshot {
        start_ns,
        before: hash_execution_dependencies(&plan.context.artifact_root, &files),
    };
    let chosen = if let Some(chosen) = opening::reopen(model, request, &plan) {
        chosen
    } else {
        let mut first = kept_answers::first_candidate_run(model, request, &plan);
        if observed_redirect.is_none()
            && let Err(failure) = &mut first
            && let Some(proof) = observed_redirect_proof(model, request, &plan, failure)
        {
            return Ok(prepare_redirect_target(request, &plan, &proof)?);
        }
        let chosen = choose_run(model, request, &plan, first)
            .map_err(|failure| failed_probe(request, failure, observed_redirect))?;
        opening::remember(request, &plan, &chosen);
        chosen
    };
    let shown_state = chosen.state_name(request.state).map(str::to_owned);
    let FirstRun {
        active,
        output,
        model: executed,
        recovered,
    } = chosen.run;
    // Runtime resource input is discovered only by executing once. The cache key used before
    // that execution cannot contain it, so the authoritative key is the final context's key.
    // A hit here still has the exact responses in `workerStateSha256`; a miss is written below.
    let slot = CacheSlot::of(&active, &plan, request);
    if let Some(entry) = slot.as_ref().and_then(|slot| slot.read_for(request)) {
        check_after_discovery(&entry, &plan)?;
        return cached_preparation(model, request, &plan, entry, observed_redirect);
    }
    let mut files = files;
    files.extend(chosen.files);
    let mut run = ExecutedRun::new(output, executed, files);
    let resource_rounds = run
        .output
        .pointer("/metrics/runtimeResourceRounds")
        .cloned();
    let mut layout = None;
    let expanded = match request.expand_options {
        Some(options) => {
            let mut bridge = LayoutBridge::new(model, request, &plan, &active, options, &recovered);
            let expanded = bridge
                .settle(&mut run, &recovered, None)
                .map_err(|stop| stopped_bridge(request, stop, &run.output, observed_redirect))?;
            layout = bridge.take_layout();
            expanded
        }
        None => None,
    };
    forget_late_changes(&run.output, &mut run.model);
    attach_run_facts(&mut run.output, resource_rounds, plan.shell_report.as_ref());
    if let Some(timing) = timing_evidence(&run.output) {
        record_evidence(&mut run.output, "timing", timing);
    }
    if let Some(states) = offered_states(shown_state.as_deref(), &plan.context.state, &run.output) {
        record_evidence(&mut run.output, REQUEST_STATES, states);
    }
    if let Some((expanded, options)) = expanded.as_ref().zip(request.expand_options) {
        note_empty_page(&mut run.output, &expanded.model, options, layout.as_ref());
    }
    record_session_states(&mut run.output, chosen.offered.as_deref());
    let mut answers = mocked_answers(&active.state, &run.output);
    answers.extend(plan.made_up_address());
    if !answers.is_empty() {
        record_evidence(&mut run.output, MOCKED_ANSWERS, json!(answers));
    }
    if let Some(report) = observed_redirect {
        attach_observed_redirect_report(&mut run.output, report);
    }
    report_observed_gate_states(
        &active,
        model,
        request.component,
        request.inputs,
        request.options.language.as_deref(),
        &mut run.output,
    );
    let mut dependencies = verify_and_cache(
        slot.as_ref(),
        &plan,
        &active,
        build,
        &mut run,
        expanded.as_ref(),
    )?;
    write_execution_report_augmented(
        request.options.report_path.as_deref(),
        &run.output,
        observed_redirect,
    )?;
    refuse_blank_picture(&run.output, request)?;
    forget_server_document(&mut dependencies, &plan.context);
    dependencies.extend(plan.context.build.pinned.clone());
    let mut served = crate::served_inputs::ServedFacts::default();
    if plan.context.served && request.options.exploration.is_some() {
        served.inputs = plan.context.build.served_inputs().ok_or_else(|| {
            Stop::fallback("exploration-stale: served resources changed during execution")
        })?;
    }
    Ok(ExecutionPreparation {
        dependencies,
        cache_reads: plan.cache_reads,
        model: Cow::Owned(run.model),
        evidence: run.output.get("metrics").cloned(),
        failure: None,
        expanded: expanded.map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
        runtime_fonts: runtime_fonts::blobs(&run.output),
        served,
    })
}

/// Stops with the reason when `request` is for a picture and the page has none.
fn refuse_blank_picture(output: &Value, request: &PrepareModelRequest<'_>) -> Result<(), Stop> {
    match blank_picture(output, request) {
        Some(reason) => Err(Stop::Fallback {
            reason,
            evidence: output.get("metrics").cloned(),
        }),
        None => Ok(()),
    }
}

fn cached_preparation<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    entry: ExecutedExpansionCacheEntry,
    observed_redirect: Option<&Value>,
) -> Result<ExecutionPreparation<'a>, Stop> {
    let mut dependencies = entry.dependencies;
    dependencies.extend(plan.context.build.pinned.clone());
    write_execution_report_augmented(
        request.options.report_path.as_deref(),
        &entry.execution_output,
        observed_redirect,
    )?;
    refuse_blank_picture(&entry.execution_output, request)?;
    Ok(ExecutionPreparation {
        dependencies,
        cache_reads: plan.cache_reads.clone(),
        model: Cow::Borrowed(model),
        evidence: entry.execution_output.get("metrics").cloned(),
        failure: None,
        expanded: Some(PreparedExpansion::Cached {
            model: entry.expanded_model,
            report: entry.expand_report,
        }),
        runtime_fonts: runtime_fonts::blobs(&entry.execution_output),
        served: Default::default(),
    })
}

/// The redirect that explains `failure`, when execution proves one. A rejected redirect is
/// recorded in the failure instead.
fn observed_redirect_proof(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    failure: &mut ProbeFailure,
) -> Option<Box<ObservedRedirectProof>> {
    let context = &plan.context;
    if !context.default_state
        || context.redirect.is_some()
        || context.forwarded.is_some()
        || plan.state_url
        || !failure.reason.starts_with("execution-route-mismatch:")
    {
        return None;
    }
    let requested_route = route_from_url(&context.base_url)?;
    let route = ObservedRoute {
        context,
        model,
        component: request.component,
        inputs: request.inputs,
        default_state: &plan.selected_state,
        forced_language: request.options.language.as_deref(),
        requested: normalize_route_path(&requested_route),
    };
    match prove_observed_redirect(&route, failure.output.as_ref(), Some(&failure.reason)) {
        ObservedRedirectDecision::Proven(proof) => Some(proof),
        ObservedRedirectDecision::Rejected(report) => {
            if let Some(output) = failure.output.as_mut() {
                attach_observed_redirect_report(output, &report);
            }
            let mut evidence = failure.evidence.take().unwrap_or_else(|| json!({}));
            if let Some(object) = evidence.as_object_mut() {
                object.insert("observedRedirect".into(), report);
            } else {
                evidence = json!({
                    "execution": evidence,
                    "observedRedirect": report,
                });
            }
            failure.evidence = Some(evidence);
            None
        }
    }
}

fn prepare_redirect_target<'a>(
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    proof: &ObservedRedirectProof,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    let mut options = request.options.clone();
    if options.route.is_none() {
        options.route = route_from_url(&plan.context.base_url);
    }
    let mut expand_options = request.expand_options.cloned();
    if let Some(expand_options) = expand_options.as_mut() {
        expand_options.component = proof.target_component.clone();
    }
    let model_sha256 = request.model_sha256.and_then(|_| {
        serde_json::to_vec(&proof.model)
            .ok()
            .map(|bytes| format!("{:x}", Sha256::digest(bytes.as_slice())))
    });
    let target = prepare(
        &proof.model,
        &PrepareModelRequest {
            component: &proof.target_component,
            model_sha256: model_sha256.as_deref(),
            options: &options,
            expand_options: expand_options.as_ref(),
            ..*request
        },
        Some(&proof.report),
    )?;
    Ok(reown_preparation(target))
}

fn failed_probe(
    request: &PrepareModelRequest<'_>,
    mut failure: ProbeFailure,
    observed_redirect: Option<&Value>,
) -> Stop {
    if let Some(output) = failure.output.as_ref()
        && let Err(error) = write_execution_report_augmented(
            request.options.report_path.as_deref(),
            output,
            observed_redirect,
        )
    {
        return Stop::Failure(error);
    }
    note_unmounted_page(&mut failure, request.state);
    Stop::Fallback {
        reason: failure.reason,
        evidence: failure.evidence,
    }
}

fn stopped_bridge(
    request: &PrepareModelRequest<'_>,
    stop: BridgeStop,
    output: &Value,
    observed_redirect: Option<&Value>,
) -> Stop {
    match stop {
        BridgeStop::Probe(failure) => failed_probe(request, failure, observed_redirect),
        BridgeStop::Unproven { reason, evidence } => {
            match write_execution_report_augmented(
                request.options.report_path.as_deref(),
                output,
                observed_redirect,
            ) {
                Ok(()) => Stop::Fallback { reason, evidence },
                Err(error) => Stop::Failure(error),
            }
        }
        BridgeStop::Failure(error) => Stop::Failure(error),
    }
}

/// Keeps facts of the first execution that a later layout round replaced.
fn attach_run_facts(
    output: &mut Value,
    resource_rounds: Option<Value>,
    shell_report: Option<&Value>,
) {
    if let Some(rounds) = resource_rounds
        && let Some(metrics) = metrics_mut(output)
    {
        metrics
            .entry("runtimeResourceRounds".to_owned())
            .or_insert(rounds);
    }
    if let Some(report) = shell_report {
        output["shellDiscovery"] = report.clone();
        if let Some(metrics) = metrics_mut(output) {
            metrics.insert("shellDiscovery".into(), report.clone());
        }
    }
}

fn metrics_mut(output: &mut Value) -> Option<&mut Map<String, Value>> {
    output.get_mut("metrics").and_then(Value::as_object_mut)
}

/// Server HTML is transient. It is validated while alive, but a dependency on a temporary
/// file that disappears before the first poll is never kept.
fn forget_server_document(dependencies: &mut Hashes, context: &ProbeContext) {
    if context.server_html_tempdir.is_some()
        && let Ok(path) = context.html.canonicalize()
        && let Some(path) = path.to_str()
    {
        dependencies.remove(path);
    }
}
