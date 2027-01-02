//! Owns one executor run and the checks that turn its output into a model.

use super::{
    dialog,
    evidence_values::record_evidence,
    executed_model::model_with_executed_root,
    execution_evidence::{add_server_evidence, bind_executed_styles},
    navigation::navigation_destination,
    page_errors::{message, page_errors_diagnostics, unproven_message_diagnostic, with_page_error},
    probe_context::{ProbeContext, ProbeFailure},
    replay_departure,
    replay_page::{self, OpenedPage, opened_address},
    routes::{
        RedirectExpectation, screen_matches_route, settled_route_from_execution, url_with_route,
    },
    screen_limits, served_pictures,
    session_evidence::{attach_session_evidence, confirmed_fixture},
    tree_validation::{
        ExecutedTreeValidation, MOUNT_UNPROVEN, validate_executed_tree,
        validate_page_without_screen,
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
    let mut measure = measure;
    let mut run = |context: &ProbeContext| {
        run_once(
            context,
            measurement_feedback.clone(),
            measure.as_deref_mut(),
        )
    };
    let mut output = run(context)?;
    let Some(earlier) = replay_departure::steps_before(context, model, component, &mut output)?
    else {
        return converted_output(context, model, component, output, input_provenance);
    };
    // Where the step led depends on what the destination read as well.
    record_reads(context, &mut output)?;
    let output = run(&earlier)?;
    converted_output(&earlier, model, component, output, input_provenance)
}

fn run_once(
    context: &ProbeContext,
    measurement_feedback: Option<PathBuf>,
    measure: Option<&mut dui_ports::ResizeMeasurement<'_>>,
) -> Result<Value, ProbeFailure> {
    let job = execution_job(context, measurement_feedback);
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    if let Some(watch) = &context.opening_watch {
        renderer.watch_opening(watch.clone());
    }
    dui_ports::Renderer::execute_browserless_with_resize(&mut renderer, &job, measure)
        .map(|result| {
            if context.served && super::action_replay::exploring(&context.state) {
                context.build.note_asked(&result.output);
            }
            result.output
        })
        .map_err(|error| {
            let reason = error.to_string();
            ProbeFailure {
                module_error: reason.starts_with("execution-crashed:"),
                ..ProbeFailure::without_output(reason)
            }
        })
}

/// Notes the files that an execution read, which decide when it is out of date.
fn record_reads(context: &ProbeContext, output: &mut Value) -> Result<(), ProbeFailure> {
    let reads = output
        .as_object_mut()
        .and_then(|map| map.remove("artifactReads"));
    let recorded = if context.served && super::action_replay::exploring(&context.state) {
        context
            .build
            .record_served(output, &context.base_url)
            .is_some()
            && context.build.record(&context.executed_files(), reads)
    } else if context.served {
        context.build.record_alone(&context.executed_files(), reads)
    } else {
        context.build.record(&context.executed_files(), reads)
    };
    if recorded {
        return Ok(());
    }
    Err(ProbeFailure::without_output(
        "execution-input-missing: runtime file identities conflict or are unavailable".into(),
    ))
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
    let opened = OpenedPage::take(&mut output);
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
    super::action_replay::record(&context.state, &mut output).map_err(|reason| {
        ProbeFailure::without_output(format!("execution-proof-missing: {reason}"))
    })?;
    record_reads(context, &mut output)?;
    // A step can take the component off its own screen. What has to be proven is the page that the
    // steps started on, as the same run reported it.
    let has_steps = output.get("replay").is_some() && !context.static_document;
    if has_steps && opened.is_none() {
        return Err(ProbeFailure::with_output(
            "execution-proof-missing: the page before the replay was not reported".into(),
            output,
            None,
        ));
    }
    let mut opened = opened.filter(|_| has_steps);
    if let Some(page) = &mut opened {
        page.exchange(&mut output);
    }
    let proven = match prove_opened_page(context, model, component, &mut output, input_provenance) {
        Ok(proven) => proven,
        Err(reason) => return Err(ProbeFailure::with_output(reason, output, None)),
    };
    if let Some(page) = &mut opened {
        page.exchange(&mut output);
        if let Err(reason) = note_replay_end(context, model, component, &proven, &mut output) {
            let reason = with_page_error(reason, &output);
            return Err(ProbeFailure::with_output(reason, output, None));
        }
    }
    if (proven.is_elsewhere || context.forwarded.is_some())
        && let Some(end) = other_end(context, opened_address(&output))
    {
        output["metrics"]["endsAt"] = json!(end);
    }
    if context.served {
        served_pictures::keep(&mut output, &context.artifact_root, &context.base_url);
    }
    match model_of_output(context, model, component, &output, &proven.url) {
        Ok(converted) => Ok((output, converted)),
        Err(reason) => Err(ProbeFailure::with_output(reason, output, None)),
    }
}

/// What the page that an execution opened was proven to be.
struct ProvenPage {
    url: String,
    /// The component of its screen, when the model has one there.
    component: Option<String>,
    /// Whether the default state of the requested screen settled at another address.
    is_elsewhere: bool,
}

fn prove_opened_page(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &mut Value,
    input_provenance: &str,
) -> Result<ProvenPage, String> {
    // A default-state navigation is evidence for this request only. Never
    // promote it to an unconditional redirect or synthesize a signed-in state.
    // Validate the actual returned tree against the unique destination screen.
    let destination = navigation_destination(model, component, context, output);
    let proof_url = destination
        .as_ref()
        .map_or_else(|| context.proof_url(), |there| there.url.clone());
    let proof_component = match &destination {
        Some(there) => there.screen.map(|screen| screen.component.as_str()),
        None => Some(context.opened_component(component)),
    };
    let is_empty = || is_empty_page(context, model, component, output, &proof_url);
    let route_provenance = match proof_component {
        None => validate_page_without_screen(output, &is_empty).map(|()| None),
        Some(proof_component) => validate_page_of(
            context,
            model,
            proof_component,
            output,
            &proof_url,
            &is_empty,
        ),
    }
    .map_err(|reason| with_page_error(reason, output))?;
    if let Some(there) = &destination {
        output["metrics"]["archiveDestination"] = json!(there.route);
    }
    if let Some(evidence) = &context.session_evidence {
        if evidence["redirectRecovery"] == true
            && !confirmed_fixture(output, &context.base_url, evidence)
        {
            return Err(
                "execution-proof-missing: redirected fixture was not confirmed on replay".into(),
            );
        }
        attach_session_evidence(output, evidence);
    }
    if let Some(redirect) = &context.redirect {
        let evidence = settled_redirect_evidence(redirect, &context.base_url, output);
        record_evidence(output, "routeRedirect", evidence);
    }
    if let Some(mut provenance) = route_provenance {
        provenance["inputProvenance"] = json!(input_provenance);
        if let Some(redirect) = output.get("routeRedirect") {
            provenance["redirect"] = redirect.clone();
        }
        record_evidence(output, "routeProvenance", provenance);
    }
    Ok(ProvenPage {
        component: proof_component.map(str::to_owned),
        is_elsewhere: destination.is_some(),
        url: proof_url,
    })
}

/// Notes whether the steps of a replay left the component on the page. They ended on the same
/// screen: a run that left it was repeated with fewer steps.
fn note_replay_end(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    opened: &ProvenPage,
    output: &mut Value,
) -> Result<(), String> {
    let is_empty = || is_empty_page(context, model, component, output, &opened.url);
    validate_page_without_screen(output, &is_empty)?;
    let Some(shown) = opened.component.as_deref() else {
        return Ok(());
    };
    if validate_page_of(context, model, shown, output, &opened.url, &is_empty).is_ok() {
        return Ok(());
    }
    if is_empty() {
        return Err(format!(
            "{MOUNT_UNPROVEN}: the replay left a page where nothing can be seen"
        ));
    }
    replay_page::record_lost_component(output);
    Ok(())
}

/// Whether the page of a raw output still proves the component that its replay started on.
pub(super) fn shows_opened_component(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &mut Value,
) -> bool {
    if let Some(server_output) = &context.server_output {
        add_server_evidence(output, server_output);
    }
    // The proof of a static document reads the steps that changed its address.
    let Ok(replay) = super::action_replay::observed(&context.state, output) else {
        return false;
    };
    output["replay"] = replay;
    let opened = json!({
        "settled": output["settled"],
        "completedWithoutFatalError": output["completedWithoutFatalError"],
        "settledUrl": opened_address(output)["settledUrl"],
        "location": opened_address(output)["location"],
    });
    let destination = navigation_destination(model, component, context, &opened);
    let (shown, url) = match &destination {
        Some(there) => (
            there.screen.map(|one| one.component.as_str()),
            there.url.clone(),
        ),
        None => (
            Some(context.opened_component(component)),
            context.proof_url(),
        ),
    };
    let is_empty = || is_empty_page(context, model, component, output, &url);
    shown.is_some_and(|shown| {
        validate_page_of(context, model, shown, output, &url, &is_empty).is_ok()
    })
}

fn validate_page_of(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &Value,
    url: &str,
    is_empty: &dyn Fn() -> bool,
) -> Result<Option<Value>, String> {
    validate_executed_tree(
        model,
        component,
        output,
        Some(&context.project_root),
        url,
        ExecutedTreeValidation {
            draws_nothing: is_empty,
            static_document: context.static_document,
            allow_static_module_scripts: context.static_document_module_scripts,
            route_shell: context.route_shell,
        },
    )
}

/// Asked for a page without an element of the client: it can still have put a text into its shell.
fn is_empty_page(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &Value,
    url: &str,
) -> bool {
    // The model of a dialog is not the whole tree.
    if dialog::binding(model, component).is_none() && has_plain_text(&output["tree"]) {
        return false;
    }
    let page = Page {
        component,
        width: f64::from(context.width),
        height: f64::from(context.height),
        root_font_size: None,
    };
    model_of_output(context, model, component, output, url)
        .is_ok_and(|converted| draws_nothing(&converted, &page))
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
    bind_executed_styles(&mut converted, component, output, context);
    report_unavailable_resources(&mut converted, &context.remote_unavailable);
    let notes = page_errors_diagnostics(output)
        .chain(unproven_message_diagnostic(output))
        .chain(missing_page_diagnostic(context, output))
        .chain(replay_page::lost_component_diagnostic(output, component));
    converted.diagnostics.extend(notes);
    Ok(converted)
}

/// The note that the server has no page at the address, with the page that says so.
fn missing_page_diagnostic(context: &ProbeContext, output: &Value) -> Option<sm::Diagnostic> {
    let is_missing = output["served"]["missingPage"] == true;
    let route = context.asked_route().filter(|_| is_missing)?;
    Some(sm::Diagnostic {
        code: "page-not-found".to_owned(),
        message: format!(
            "The server answered {route} with status 404. This is its page for an address that it does not have."
        ),
        location: None,
    })
}

/// The model of an output that `converted_output` proved before, with other stylesheets since.
pub(super) fn restyled_model(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &Value,
) -> Result<SourceModel, String> {
    let proof_url = output["metrics"]["archiveDestination"]
        .as_str()
        .and_then(|route| url_with_route(&context.base_url, route))
        .unwrap_or_else(|| context.proof_url());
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
    let limits = screen_limits(context.timeout);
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
        time_zone: context.time_zone.clone(),
        fixed_now: context.fixed_now,
        timeout: limits.cpu,
        wall_backstop: Some(limits.wall_backstop),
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
