//! Owns one executor run and the checks that turn its output into a model.

use super::{
    dialog,
    evidence_values::record_evidence,
    executed_model::model_with_executed_root,
    execution_evidence::{add_server_evidence, bind_executed_styles},
    navigation::navigation_destination,
    page_errors::{message, page_errors_diagnostics, unproven_message_diagnostic, with_page_error},
    probe_context::{ProbeContext, ProbeFailure},
    routes::{RedirectExpectation, screen_matches_route, settled_route_from_execution},
    session_evidence::{attach_session_evidence, confirmed_fixture},
    tree_validation::{
        ExecutedTreeValidation, validate_executed_tree, validate_page_without_screen,
    },
    visible::{Page, draws_nothing, has_plain_text},
};
use dui_core::source_model::{self as sm, SourceModel};
use dui_ports::BrowserlessExecutionJob;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(super) fn structured_runtime_failure(output: &Value) -> Option<(String, Value)> {
    let failure = output.get("failure").and_then(Value::as_object);
    let module_error = output.get("moduleError").and_then(Value::as_object);
    let incomplete = output
        .get("completedWithoutFatalError")
        .and_then(Value::as_bool)
        != Some(true);
    if failure.is_none() && module_error.is_none() && !incomplete {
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
        .or_else(|| {
            output
                .get("errors")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
                .cloned()
        })
        .unwrap_or_else(|| json!({"message": "uncaught runtime error"}));
    let reason = format!("{code}: {}", message(&error));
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
    let job = execution_job(context, measurement_feedback);
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let output = dui_ports::Renderer::execute_browserless_with_resize(&mut renderer, &job, measure)
        .map_err(|error| {
            let reason = error.to_string();
            ProbeFailure {
                module_error: reason.starts_with("execution-crashed:"),
                ..ProbeFailure::without_output(reason)
            }
        })?
        .output;
    converted_output(context, model, component, output, input_provenance)
}

/// The proven model of one executor output.
pub(super) fn converted_output(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    mut output: Value,
    input_provenance: &str,
) -> Result<(Value, SourceModel), ProbeFailure> {
    if let Some(server_output) = &context.server_output {
        add_server_evidence(&mut output, server_output);
    }
    let reads = output
        .as_object_mut()
        .and_then(|map| map.remove("artifactReads"));
    if let Some(selection_error) = final_time_selection_error(&output) {
        let reason = format!("execution-time-state-unavailable: {selection_error}");
        let evidence = output.get("timeStates").cloned();
        return Err(ProbeFailure {
            module_error: false,
            ..ProbeFailure::with_output(reason, output, evidence)
        });
    }
    if let Some((reason, evidence)) = structured_runtime_failure(&output) {
        return Err(ProbeFailure::with_output(reason, output, Some(evidence)));
    }
    let recorded = if context.served {
        context.build.record_alone(&context.executed_files(), reads)
    } else {
        context.build.record(&context.executed_files(), reads)
    };
    if !recorded {
        return Err(ProbeFailure::without_output(
            "execution-input-missing: runtime file identities conflict or are unavailable".into(),
        ));
    }
    // A default-state navigation is evidence for this request only. Never
    // promote it to an unconditional redirect or synthesize a signed-in state.
    // Validate the actual returned tree against the unique destination screen.
    let destination = navigation_destination(model, component, context, &output);
    let proof_url = destination
        .as_ref()
        .map_or_else(|| context.proof_url(), |there| there.url.clone());
    let proof_component = match &destination {
        Some(there) => there.screen.map(|screen| screen.component.as_str()),
        None => Some(context.opened_component(component)),
    };
    // Asked for a page without an element of the client: it can still have put a text into its shell.
    let is_empty = || {
        // The model of a dialog is not the whole tree.
        let quick = dialog::binding(model, component).is_none() && has_plain_text(&output["tree"]);
        let since = std::time::Instant::now();
        let page = Page {
            component,
            width: f64::from(context.width),
            height: f64::from(context.height),
            root_font_size: None,
        };
        let full = model_of_output(context, model, component, &output, &proof_url)
            .is_ok_and(|converted| draws_nothing(&converted, &page));
        if let Some(file) = std::env::var_os("DUI_BOTH_ANSWERS") {
            use std::io::Write as _;
            let line = format!(
                "{} quick={quick} empty={full} ms={} {proof_url}\n",
                if quick && full { "DIFFERS" } else { "agrees" },
                since.elapsed().as_millis()
            );
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .and_then(|mut file| file.write_all(line.as_bytes()));
        }
        full
    };
    let validated = match proof_component {
        None => validate_page_without_screen(&output, &is_empty).map(|()| None),
        Some(proof_component) => validate_executed_tree(
            model,
            proof_component,
            &output,
            Some(&context.project_root),
            &proof_url,
            ExecutedTreeValidation {
                draws_nothing: &is_empty,
                static_document: context.static_document,
                allow_static_module_scripts: context.static_document_module_scripts,
                route_shell: context.route_shell,
            },
        ),
    };
    let route_provenance = match validated {
        Ok(provenance) => provenance,
        Err(reason) => {
            let reason = with_page_error(reason, &output);
            return Err(ProbeFailure::with_output(reason, output, None));
        }
    };
    if let Some(there) = &destination {
        output["metrics"]["archiveDestination"] = json!(there.route);
    }
    if let Some(evidence) = &context.session_evidence {
        if evidence["redirectRecovery"] == true
            && !confirmed_fixture(&output, &context.base_url, evidence)
        {
            return Err(ProbeFailure::with_output(
                "execution-proof-missing: redirected fixture was not confirmed on replay".into(),
                output,
                None,
            ));
        }
        attach_session_evidence(&mut output, evidence);
    }
    if let Some(redirect) = &context.redirect {
        let evidence = settled_redirect_evidence(redirect, &context.base_url, &output);
        record_evidence(&mut output, "routeRedirect", evidence);
    }
    if let Some(mut provenance) = route_provenance {
        provenance["inputProvenance"] = json!(input_provenance);
        if let Some(redirect) = output.get("routeRedirect") {
            provenance["redirect"] = redirect.clone();
        }
        record_evidence(&mut output, "routeProvenance", provenance);
    }
    if (destination.is_some() || context.forwarded.is_some())
        && let Some(end) = other_end(context, &output)
    {
        output["metrics"]["endsAt"] = json!(end);
    }
    match model_of_output(context, model, component, &output, &proof_url) {
        Ok(converted) => Ok((output, converted)),
        Err(reason) => Err(ProbeFailure::with_output(reason, output, None)),
    }
}

/// The model of an output that was proven to be the page of `component` at `proof_url`.
fn model_of_output(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &Value,
    proof_url: &str,
) -> Result<SourceModel, String> {
    let mut converted = model_with_executed_root(
        model,
        component,
        output,
        Some(&context.project_root),
        proof_url,
        context.static_document,
    )
    .map_err(|error| format!("execution-output-invalid: {error}"))?;
    if let (Some(asked), Some(end)) = (context.asked_route(), output["metrics"]["endsAt"].as_str())
    {
        for screen in &mut converted.screens {
            if screen.component == component && screen_matches_route(screen, &asked) {
                screen.ends_at = Some(end.to_owned());
            }
        }
    }
    bind_executed_styles(&mut converted, output, context);
    report_unavailable_resources(&mut converted, &context.remote_unavailable);
    let notes = page_errors_diagnostics(output).chain(unproven_message_diagnostic(output));
    converted.diagnostics.extend(notes);
    Ok(converted)
}

/// The model of an output that `converted_output` proved before, with other stylesheets since.
pub(super) fn restyled_model(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &Value,
) -> Result<SourceModel, String> {
    let proof_url = navigation_destination(model, component, context, output)
        .map_or_else(|| context.proof_url(), |there| there.url);
    model_of_output(context, model, component, output, &proof_url)
}

/// Where an execution ended when that is not the address that was asked for.
fn other_end(context: &ProbeContext, output: &Value) -> Option<String> {
    let asked = context.asked_route()?;
    settled_route_from_execution(output).filter(|end| *end != asked)
}

pub(super) fn execution_job(
    context: &ProbeContext,
    measurement_feedback: Option<PathBuf>,
) -> BrowserlessExecutionJob {
    BrowserlessExecutionJob {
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
        served: context.served,
        served_address: context.served_address,
        timeout: context.timeout,
        wall_backstop: None,
        memory_cap_bytes: context.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: context.opened_with.clone(),
        cancellation: context.cancellation.clone(),
    }
}

/// The reason why the requested time cannot be shown, unless a later layout round may still
/// answer it. A provisional layout read can schedule a mutation that moves the quiet point past
/// the requested time. prepare_model rejects any remaining selection error before use.
fn final_time_selection_error(output: &Value) -> Option<&str> {
    let error = output
        .pointer("/timeStates/selectionError")
        .and_then(Value::as_str)?;
    let has_layout_reads = output
        .pointer("/measurementReads/count")
        .and_then(Value::as_u64)
        .is_some_and(|count| count > 0);
    let may_still_change = match error {
        "not-an-offered-due-time" | "time-state-not-captured" => true,
        "time-before-settle" => has_layout_reads,
        _ => false,
    };
    (!may_still_change).then_some(error)
}

/// Proven: the request for the redirect source settled at the target. The kind names how the
/// chain entered the model: router-declared edges are declared, edges proven by executing every
/// deterministic state are observed.
fn settled_redirect_evidence(
    redirect: &RedirectExpectation,
    requested_url: &str,
    output: &Value,
) -> Value {
    let observed = !redirect.evidence.is_empty()
        && redirect
            .evidence
            .iter()
            .all(|evidence| evidence == "observed-all-states");
    json!({
        "kind": if observed { "observed-redirect" } else { "declared-redirect" },
        "requestedRoute": redirect.from,
        "settledRoute": redirect.target,
        "chain": redirect.chain,
        "evidence": redirect.evidence,
        "requestedUrl": requested_url,
        "settledUrl": output.get("settledUrl").cloned().unwrap_or(Value::Null),
    })
}

fn report_unavailable_resources(model: &mut SourceModel, unavailable: &[String]) {
    const CODE: &str = "remote-resource-unavailable";
    for message in unavailable {
        if !model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == CODE && &diagnostic.message == message)
        {
            model.diagnostics.push(sm::Diagnostic {
                code: CODE.into(),
                message: message.clone(),
                location: None,
            });
        }
    }
}

pub(super) fn execute_probe(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    measurement_feedback: Option<PathBuf>,
    input_provenance: &str,
) -> Result<(Value, SourceModel), ProbeFailure> {
    if measurement_feedback.is_none()
        && let Some(start) = &context.starting_answers
    {
        return start.execute(context, model, component, input_provenance);
    }
    execute_probe_detailed(
        context,
        model,
        component,
        measurement_feedback,
        input_provenance,
        None,
    )
}
