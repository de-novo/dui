//! Owns repeating an execution until its routing, session and remote resources are answered.

use super::{
    document_proof::execution_completed_without_fatal_error,
    pending_requests::{
        annotate_unproven_pending_requests, context_with_response_mocks,
        derived_response_mocks_for, response_mocks_absent_from_state,
    },
    probe::execute_probe,
    probe_context::{ProbeContext, ProbeFailure},
    routes::{hash_route_url, observed_routing_mode_from_output, route_from_url},
    session_material::with_needed_session,
    session_retry::{lacks_a_session, session_retry},
    tree_validation::MOUNT_UNPROVEN,
};
use dui_core::source_model::SourceModel;
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};

pub(super) fn context_with_hash_route(context: &ProbeContext) -> Option<ProbeContext> {
    if context.static_document || context.base_url.contains("#/") {
        return None;
    }
    let base_url = hash_route_url(&context.base_url)?;
    let mut next = context.clone();
    next.base_url = base_url;
    Some(next)
}

/// The same route behind the hash, when the run with `output` showed that the application keeps its
/// routes there.
pub(super) fn hash_retry_context(context: &ProbeContext, output: &Value) -> Option<ProbeContext> {
    (observed_routing_mode_from_output(output) == Some("hash"))
        .then(|| context_with_hash_route(context))
        .flatten()
}

/// Whether the page asked for the fragment of its address and never for the path, so that it cannot
/// tell its routes apart at their plain addresses.
fn reads_only_the_fragment(output: &Value) -> bool {
    let routing = &output["routing"];
    routing["addressReads"]["hash"] == true
        && routing["addressReads"]["pathname"] == false
        && routing["pathHistoryCalls"] == 0
}

/// The run of the same route behind the hash, when the page drawn at the plain address is only what
/// the application starts with. The run has to prove the screen there and to end in another page.
fn instead_of_start_page(
    context: &ProbeContext,
    output: &Value,
    run: impl Fn(&ProbeContext) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure>,
) -> Option<(ProbeContext, Value, SourceModel)> {
    if route_from_url(&context.base_url).as_deref() == Some("/") || !reads_only_the_fragment(output)
    {
        return None;
    }
    let proven = run(&context_with_hash_route(context)?).ok()?;
    (proven.1["tree"] != output["tree"]).then_some(proven)
}

/// Whether the document could not load its own entry script. A relative address of the script does not
/// lead there from a deeper route, so on a server too the document opens only at its own address.
fn entry_script_missing(failure: &ProbeFailure) -> bool {
    failure
        .output
        .as_ref()
        .is_some_and(|output| output["moduleError"]["missingModule"] == "entry")
}

fn observe_boot_routing_mode(context: &ProbeContext) -> Option<String> {
    if context.served {
        return None;
    }
    // This fallback runs only after a route module failure. A site-wide
    // answer keyed by HTML cannot identify the current JS, viewport,
    // resource replies or session, even when the shell is byte-identical.
    let job = BrowserlessExecutionJob {
        artifact_root: context.artifact_root.clone(),
        html: context.html.clone(),
        module: context.module.clone(),
        project_root: Some(context.project_root.clone()),
        base_url: "https://dui.local/".to_owned(),
        width: context.width,
        height: context.height,
        state: context.state.clone(),
        bootstrap_js: context.bootstrap_js.clone(),
        measurement_feedback: None,
        probe_global: None,
        document_scripts: context.static_document,
        shell_classic_scripts: context.shell_classic_scripts,
        served: false,
        served_address: None,
        time_zone: context.time_zone.clone(),
        fixed_now: context.fixed_now,
        timeout: context.timeout,
        wall_backstop: None,
        memory_cap_bytes: context.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: context.opened_with.clone(),
        cancellation: context.cancellation.clone(),
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let execution = dui_ports::Renderer::execute_browserless(&mut renderer, &job).ok()?;
    let boot_failed = execution
        .output
        .get("moduleError")
        .is_some_and(|value| !value.is_null())
        || !execution_completed_without_fatal_error(&execution.output);
    if boot_failed {
        return None;
    }
    Some(
        observed_routing_mode_from_output(&execution.output)
            .unwrap_or("unresolved")
            .to_owned(),
    )
}

const RUNTIME_RESOURCE_MAX_ROUNDS: usize = 3;

/// `context` with what was read for it.
pub(super) fn context_with_runtime_resource_intake(
    context: &ProbeContext,
    intake: crate::remote_resources::RemoteDocumentResources,
) -> ProbeContext {
    let mut next = context.clone();
    if !intake.worker.is_empty() || !intake.font_worker.is_empty() {
        let environment = next.state["environment"]
            .as_object_mut()
            .expect("worker environment");
        if !intake.worker.is_empty() {
            let remote = environment
                .entry("remoteResources")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker remote resources object");
            for (url, entry) in intake.worker {
                remote.insert(url, entry);
            }
        }
        if !intake.font_worker.is_empty() {
            let remote = environment
                .entry("remoteFontResources")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker remote font resources object");
            for (url, entry) in intake.font_worker {
                remote.insert(url, entry);
            }
        }
    }
    if !intake.records.is_empty() {
        let mut records = next.remote_records.to_vec();
        records.extend(intake.records);
        crate::remote_resources::sort_remote_records(&mut records);
        next.remote_records = records.into();
    }
    if !intake.unavailable.is_empty() {
        let mut unavailable = next.remote_unavailable.to_vec();
        unavailable.extend(intake.unavailable);
        unavailable.sort();
        unavailable.dedup();
        next.remote_unavailable = unavailable.into();
    }
    next
}

fn count_network_entries(output: &Value, status: &str, remote_only: bool) -> usize {
    output
        .pointer(&format!("/network/{status}"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| {
            !remote_only || entry.get("source").and_then(Value::as_str) == Some("remote-resource")
        })
        .count()
}

fn runtime_round_evidence(output: &Value, round: usize, automatic_hash: bool) -> Value {
    json!({
        "round": round + 1,
        "automaticHashRoute": automatic_hash,
        "observedRoutingMode": observed_routing_mode_from_output(output),
        "cpuMs": output.pointer("/metrics/cpuMs").cloned().unwrap_or(Value::Null),
        "pendingRequestCount": count_network_entries(output, "pending", false),
        "answeredRemoteResourceCount": count_network_entries(output, "answered", true),
        "failedRemoteResourceCount": count_network_entries(output, "failed", true),
    })
}

fn attach_runtime_round_evidence(output: &mut Value, rounds: &[Value]) {
    let metrics = output
        .get_mut("metrics")
        .and_then(Value::as_object_mut)
        .expect("browserless execution metrics object");
    metrics.insert(
        "runtimeResourceRounds".into(),
        Value::Array(rounds.to_vec()),
    );
}

/// How often a page that draws nothing gets the proven answers of the requests it waits for. One
/// answer can lead to the next request.
const UNANSWERED_START_ROUNDS: usize = 2;

/// Executes `context` until everything that the page asks for is answered as far as it can be.
pub(super) fn execute_context_with_runtime_resources(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    input_provenance: &str,
    detect_hash_routing: bool,
    mut recover: impl FnMut(&mut ProbeFailure) -> Option<(Value, SourceModel)>,
) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure> {
    let mut run = |context: &ProbeContext| {
        execute_resource_rounds(
            context,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
            &mut recover,
        )
    };
    let first = match run(context) {
        Ok(proven) => return Ok(proven),
        Err(failure) => failure,
    };
    let mut next = context_with_proven_answers(context, model, &first);
    for _ in 0..UNANSWERED_START_ROUNDS {
        let Some(active) = next else {
            break;
        };
        match run(&active) {
            Ok(proven) => return Ok(proven),
            Err(failure) => next = context_with_proven_answers(&active, model, &failure),
        }
    }
    // Why the page as it was asked for shows nothing.
    Err(first)
}

/// `context` with the answers whose shape the source proves, for a run that drew nothing while
/// their requests waited.
fn context_with_proven_answers(
    context: &ProbeContext,
    model: &SourceModel,
    failure: &ProbeFailure,
) -> Option<ProbeContext> {
    if !failure.reason.starts_with(MOUNT_UNPROVEN)
        || super::action_replay::exploring(&context.state)
        || !context.state["environment"]["requests"].is_null()
    {
        return None;
    }
    let output = failure.output.as_ref()?;
    let (proven, _) =
        derived_response_mocks_for(model, &context.project_root, &context.base_url, output);
    let mocks = response_mocks_absent_from_state(context, &proven);
    (!mocks.is_empty()).then(|| context_with_response_mocks(context, &mocks))
}

fn execute_resource_rounds(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    input_provenance: &str,
    detect_hash_routing: bool,
    mut recover: impl FnMut(&mut ProbeFailure) -> Option<(Value, SourceModel)>,
) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure> {
    let mut active = context.clone();
    let mut rounds = Vec::new();
    for round in 0..RUNTIME_RESOURCE_MAX_ROUNDS {
        let attempt = execute_context_with_session_recovery(
            &active,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
        )
        .or_else(|mut failure| {
            if let Some(failure_output) = failure.output.as_mut() {
                let (_, unproven) = derived_response_mocks_for(
                    model,
                    &active.project_root,
                    &active.base_url,
                    failure_output,
                );
                annotate_unproven_pending_requests(failure_output, &active.base_url, &unproven);
            }
            if round == 0
                && context.static_document
                && !failure.module_error
                && let Some((output, converted)) = recover(&mut failure)
            {
                return Ok((active.clone(), output, converted));
            }
            Err(failure)
        });
        let (returned, mut output, mut converted) = attempt?;
        active = returned;
        let automatic_hash = detect_hash_routing
            && active.base_url != context.base_url
            && hash_route_url(&context.base_url).as_ref() == Some(&active.base_url);
        rounds.push(runtime_round_evidence(&output, round, automatic_hash));
        // Action paths use only the build and the selected answers. Never pass
        // an address produced by typing to the shell's remote resource intake.
        if super::action_replay::exploring(&active.state) {
            attach_runtime_round_evidence(&mut output, &rounds);
            return Ok((active, output, converted));
        }
        // Server data is always a mocked state: every pending request this output leaves
        // behind is evaluated, answered with the proven mock in a following round when its
        // shape is proven, and otherwise labelled response-shape-unproven with its detail.
        // A state that decides about every request itself leaves nothing to answer.
        let (mock_resources, unproven) = if active.state["environment"]["requests"].is_null() {
            derived_response_mocks_for(model, &active.project_root, &active.base_url, &output)
        } else {
            Default::default()
        };
        annotate_unproven_pending_requests(&mut output, &active.base_url, &unproven);
        if round + 1 == RUNTIME_RESOURCE_MAX_ROUNDS || active.state.get("_duiAssetPrefix").is_some()
        {
            attach_runtime_round_evidence(&mut output, &rounds);
            return Ok((active, output, converted));
        }
        let new_mocks = response_mocks_absent_from_state(&active, &mock_resources);
        let intake = crate::remote_resources::read_runtime_resources(
            &output,
            active.served,
            &active.base_url,
            &active.state,
            active.remote_records.as_ref(),
            active.initial_remote_records.as_ref(),
        );
        if intake.worker.is_empty() && intake.font_worker.is_empty() && new_mocks.is_empty() {
            if !intake.records.is_empty() || !intake.unavailable.is_empty() {
                active = context_with_runtime_resource_intake(&active, intake);
                if let Some(document) = converted.executed_document.as_mut() {
                    document.remote_resources = crate::remote_resources::records_read_by_execution(
                        active.remote_records.as_ref(),
                        &output,
                        active.initial_remote_records.as_ref(),
                    );
                }
            }
            attach_runtime_round_evidence(&mut output, &rounds);
            return Ok((active, output, converted));
        }
        if !new_mocks.is_empty() {
            active = context_with_response_mocks(&active, &new_mocks);
        }
        active = context_with_runtime_resource_intake(&active, intake);
        // A missing response can send a path router to a temporary hash
        // destination. Re-probe the original request with the new inputs.
        // Only this round's router can select hash mode for these inputs.
        if automatic_hash {
            active.base_url.clone_from(&context.base_url);
        }
    }
    unreachable!("runtime resource round loop always returns")
}

fn execute_context_with_session_recovery(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    inputs: Option<&Value>,
    input_provenance: &str,
    detect_hash_routing: bool,
) -> Result<(ProbeContext, Value, SourceModel), ProbeFailure> {
    let run_there = |context: &ProbeContext| {
        execute_context_with_session_recovery(
            context,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
        )
    };
    match execute_probe(context, model, component, None, input_provenance) {
        Ok((output, converted)) => {
            if detect_hash_routing && let Some(hash_context) = hash_retry_context(context, &output)
            {
                return run_there(&hash_context);
            }
            let behind_hash = detect_hash_routing
                .then(|| instead_of_start_page(context, &output, run_there))
                .flatten();
            Ok(behind_hash.unwrap_or_else(|| (context.clone(), output, converted)))
        }
        Err(mut probe_failure) => {
            if super::action_replay::exploring(&context.state) {
                return Err(probe_failure);
            }
            if detect_hash_routing
                && let Some(output) = probe_failure.output.as_ref()
                && let Some(hash_context) = hash_retry_context(context, output)
            {
                return run_there(&hash_context);
            }
            if detect_hash_routing
                && probe_failure.module_error
                && !context.base_url.contains("#/")
                && route_from_url(&context.base_url).as_deref() != Some("/")
            {
                match observe_boot_routing_mode(context).as_deref() {
                    Some("hash") => {
                        if let Some(hash_context) = context_with_hash_route(context) {
                            return run_there(&hash_context);
                        }
                    }
                    Some("unresolved") => {
                        probe_failure.reason = format!(
                            "execution-routing-unresolved: routing mode could not be proven from observed DOM behavior (no hashchange or popstate navigation observed); {}",
                            probe_failure.reason
                        );
                        return Err(probe_failure);
                    }
                    // The route behind the hash is taken only when the run proves the screen there.
                    _ => {
                        if entry_script_missing(&probe_failure)
                            && let Some(hash_context) = context_with_hash_route(context)
                            && let Ok(proven) = run_there(&hash_context)
                            // A server can return its start page for every address.
                            && (!context.served
                                || observed_routing_mode_from_output(&proven.1) == Some("hash")
                                || reads_only_the_fragment(&proven.1))
                        {
                            return Ok(proven);
                        }
                    }
                }
            }
            if (probe_failure.reason.starts_with("execution-proof-missing")
                || probe_failure
                    .reason
                    .starts_with("execution-route-mismatch:"))
                && probe_failure.output.is_some()
            {
                let ProbeFailure {
                    reason,
                    output,
                    evidence,
                    observed_routing_mode,
                    module_error,
                } = probe_failure;
                let output = output.expect("proof failure output");
                let evidence = if lacks_a_session(context, &output) {
                    with_needed_session(evidence, model, &output)
                } else {
                    evidence
                };
                return session_retry(
                    context,
                    model,
                    component,
                    inputs,
                    &output,
                    &reason,
                    input_provenance,
                )
                .map_err(|error| ProbeFailure {
                    reason: error,
                    evidence,
                    output: Some(output),
                    observed_routing_mode,
                    module_error,
                });
            }
            Err(probe_failure)
        }
    }
}
