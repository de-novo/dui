//! Owns one executor run and the checks that turn its output into a model.

use super::{
    executed_model::model_with_executed_root,
    execution_evidence::bind_executed_styles,
    navigation::archive_navigation_target,
    probe_context::{ProbeContext, ProbeFailure},
    routes::observed_routing_mode_from_output,
    session_evidence::{attach_session_evidence, confirmed_fixture},
    tree_validation::{ExecutedTreeValidation, validate_executed_tree},
};
use dui_core::source_model::{self as sm, SourceModel};
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(super) fn structured_runtime_failure(output: &Value) -> Option<(String, Value)> {
    let failure = output.get("failure").and_then(Value::as_object);
    let module_error = output.get("moduleError").and_then(Value::as_object);
    let uncaught = output.get("uncaughtErrors").and_then(Value::as_array);
    let has_uncaught = uncaught.is_some_and(|items| !items.is_empty());
    let incomplete = output
        .get("completedWithoutFatalError")
        .and_then(Value::as_bool)
        != Some(true);
    if failure.is_none() && module_error.is_none() && !has_uncaught && !incomplete {
        return None;
    }
    let code = failure
        .and_then(|entry| entry.get("code"))
        .and_then(Value::as_str)
        .unwrap_or(if module_error.is_some() {
            "execution-module-error"
        } else {
            "execution-runtime-error"
        });
    let error = failure
        .and_then(|entry| entry.get("error"))
        .filter(|value| !value.is_null())
        .cloned()
        .or_else(|| module_error.map(|entry| Value::Object(entry.clone())))
        .or_else(|| uncaught.and_then(|items| items.first()).cloned())
        .or_else(|| {
            output
                .get("errors")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .cloned()
        })
        .unwrap_or_else(|| json!({"message": "uncaught runtime error"}));
    let name = error.get("name").and_then(Value::as_str);
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("unknown runtime error");
    let reason = match name {
        Some(name) if !name.is_empty() && !message.starts_with(name) => {
            format!("{code}: {name}: {message}")
        }
        _ => format!("{code}: {message}"),
    };
    let evidence = json!({
        "code": code,
        "error": error,
        "uncaughtErrors": output.get("uncaughtErrors").cloned().unwrap_or_else(|| json!([])),
        "missingBrowserApis": output.get("missingBrowserApis").cloned().unwrap_or_else(|| json!([])),
        "partialDom": {
            "elementCount": output
                .pointer("/metrics/elementCount")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            "settled": output.get("settled").and_then(Value::as_bool).unwrap_or(false),
            "completedWithoutFatalError": output
                .get("completedWithoutFatalError")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            "clientMounted": output
                .get("mount")
                .and_then(|mount| mount.get("clientMounted"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
    });
    Some((reason, evidence))
}

pub(super) fn execute_probe_detailed(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    measurement_feedback: Option<PathBuf>,
    input_provenance: &str,
    measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
) -> Result<(Value, SourceModel), ProbeFailure> {
    let job = BrowserlessExecutionJob {
        artifact_root: context.artifact_root.clone(),
        html: context.html.clone(),
        module: context.module.clone(),
        project_root: Some(context.project_root.clone()),
        base_url: context.base_url.clone(),
        width: context.width,
        height: context.height,
        state: context.state.clone(),
        bootstrap_js: context.bootstrap_js.clone(),
        measurement_feedback,
        probe_global: None,
        document_scripts: context.static_document,
        shell_classic_scripts: context.shell_classic_scripts,
        timeout: context.timeout,
        memory_cap_bytes: context.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: context.cancellation.clone(),
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let mut execution =
        dui_ports::Renderer::execute_browserless_with_resize(&mut renderer, &job, measure)
            .map_err(|error| {
                let reason = error.to_string();
                let module_error = reason.starts_with("execution-crashed:");
                ProbeFailure {
                    reason,
                    output: None,
                    evidence: None,
                    observed_routing_mode: None,
                    module_error,
                }
            })?;
    let reads = execution
        .output
        .as_object_mut()
        .and_then(|map| map.remove("artifactReads"));
    let observed_mode = observed_routing_mode_from_output(&execution.output).map(str::to_owned);
    if let Some(selection_error) = execution
        .output
        .pointer("/timeStates/selectionError")
        .and_then(Value::as_str)
    {
        // A provisional layout read can schedule a mutation that moves the
        // quiet point past the requested time. Let layout feedback run first.
        // prepare_model rejects any remaining selection error before use.
        let provisional_settle = selection_error == "time-before-settle"
            && execution
                .output
                .pointer("/measurementReads/count")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0);
        if selection_error != "not-an-offered-due-time"
            && selection_error != "time-state-not-captured"
            && !provisional_settle
        {
            let evidence = execution.output.get("timeStates").cloned();
            return Err(ProbeFailure {
                reason: format!("execution-time-state-unavailable: {selection_error}"),
                output: Some(execution.output),
                evidence,
                observed_routing_mode: observed_mode,
                module_error: false,
            });
        }
    }
    let module_error = execution
        .output
        .get("moduleError")
        .is_some_and(|value| !value.is_null());
    if let Some((reason, evidence)) = structured_runtime_failure(&execution.output) {
        return Err(ProbeFailure {
            reason,
            output: Some(execution.output),
            evidence: Some(evidence),
            observed_routing_mode: observed_mode,
            module_error,
        });
    }
    if !context.build.record(&context.executed_files(), reads) {
        return Err(ProbeFailure {
            reason: "execution-input-missing: runtime file identities conflict or are unavailable"
                .into(),
            output: None,
            evidence: None,
            observed_routing_mode: None,
            module_error: false,
        });
    }
    // A default-state navigation is evidence for this request only. Never
    // promote it to an unconditional redirect or synthesize a signed-in state.
    // Validate the actual returned tree against the unique destination screen.
    let navigation = archive_navigation_target(model, component, context, &execution.output);
    let (proof_component, proof_url) = navigation.as_ref().map_or_else(
        || (component, context.proof_url()),
        |(screen, url)| (screen.component.as_str(), url.clone()),
    );
    let route_provenance = match validate_executed_tree(
        model,
        proof_component,
        &execution.output,
        Some(&context.project_root),
        &proof_url,
        ExecutedTreeValidation {
            static_document: context.static_document,
            allow_static_module_scripts: context.static_document_module_scripts,
            route_shell: context.route_shell,
        },
    ) {
        Ok(provenance) => provenance,
        Err(reason) => {
            return Err(ProbeFailure {
                reason,
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
    };
    if let Some((screen, _)) = navigation {
        execution.output["metrics"]["archiveDestination"] = json!(screen.route);
    }
    if let Some(evidence) = &context.session_evidence {
        if evidence["redirectRecovery"] == true
            && !confirmed_fixture(&execution.output, &context.base_url, evidence)
        {
            return Err(ProbeFailure {
                reason: "execution-proof-missing: redirected fixture was not confirmed on replay"
                    .into(),
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
        attach_session_evidence(&mut execution.output, evidence);
    }
    if let Some(redirect) = &context.redirect {
        // Proven: the request for the redirect source settled at the target. The kind names
        // how the chain entered the model: router-declared edges are declared, edges proven
        // by executing every deterministic state are observed.
        let settled_url = execution
            .output
            .get("settledUrl")
            .cloned()
            .unwrap_or(Value::Null);
        let observed = !redirect.evidence.is_empty()
            && redirect
                .evidence
                .iter()
                .all(|evidence| evidence == "observed-all-states");
        execution.output["routeRedirect"] = json!({
            "kind": if observed { "observed-redirect" } else { "declared-redirect" },
            "requestedRoute": redirect.from,
            "settledRoute": redirect.target,
            "chain": redirect.chain,
            "evidence": redirect.evidence,
            "requestedUrl": context.base_url,
            "settledUrl": settled_url,
        });
        let redirect = execution.output["routeRedirect"].clone();
        if let Some(metrics) = execution
            .output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("routeRedirect".into(), redirect);
        }
    }
    if let Some(mut provenance) = route_provenance {
        if let Some(obj) = provenance.as_object_mut() {
            obj.insert("inputProvenance".into(), json!(input_provenance));
            if let Some(redirect) = execution.output.get("routeRedirect") {
                obj.insert("redirect".into(), redirect.clone());
            }
        }
        execution.output["routeProvenance"] = provenance.clone();
        if let Some(metrics) = execution
            .output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("routeProvenance".into(), provenance);
        }
    }
    let mut converted = match model_with_executed_root(
        model,
        component,
        &execution.output,
        Some(&context.project_root),
        &proof_url,
        context.static_document,
    ) {
        Ok(converted) => converted,
        Err(error) => {
            return Err(ProbeFailure {
                reason: format!("execution-output-invalid: {error}"),
                output: Some(execution.output),
                evidence: None,
                observed_routing_mode: observed_mode,
                module_error,
            });
        }
    };
    bind_executed_styles(&mut converted, &execution.output, context);
    for unavailable in context.remote_unavailable.iter() {
        if !converted.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "remote-resource-unavailable" && &diagnostic.message == unavailable
        }) {
            converted.diagnostics.push(sm::Diagnostic {
                code: "remote-resource-unavailable".into(),
                message: unavailable.clone(),
                location: None,
            });
        }
    }
    Ok((execution.output, converted))
}

pub(super) fn execute_probe(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    measurement_feedback: Option<PathBuf>,
    input_provenance: &str,
) -> Result<(Value, SourceModel), ProbeFailure> {
    execute_probe_detailed(
        context,
        model,
        component,
        measurement_feedback,
        input_provenance,
        None,
    )
}
