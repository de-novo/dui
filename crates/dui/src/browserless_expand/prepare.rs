//! Owns preparing the executed model of one selected component, from request to proven result.

use super::{
    artifacts::{
        discover_artifact_root, discover_html, discover_module, module_from_client_manifest,
        module_inside_artifact, path_in_project, project_app_root_near_model, project_snapshot,
    },
    asset_prefix::{ArtifactAssets, valid_asset_prefix},
    build_evidence,
    canvas_sizes::attach_canvas_layout_evidence,
    container_fixed_point::{
        expand_container_query_fixed_point, expand_container_query_fixed_point_with,
    },
    dialog,
    execution_dependencies::{
        build_after_edit, collect_execution_dependency_files, hash_execution_dependencies,
        stable_dependencies,
    },
    expansion_cache::{
        executed_cache_path, execution_cache_key, read_executed_cache, write_executed_cache,
    },
    grid_preview::preview_grid_slots,
    hashing::file_sha256,
    html_scripts::{html_has_module_scripts, module_script_evidence_from_html},
    live_snapshots::{
        SnapshotRoutes, measure_read_time, rectangle_frame_limit, rectangle_reply, snapshot_boxes,
    },
    mapped_page::{mapped_document_binding, static_document_component},
    measurement_feedback::{
        MeasurementViewport, feedback_boxes, measurement_feedback, rectangle_request,
    },
    measurement_reads::{
        empty_measurement_input, measurement_box_lookups, measurement_read_evidence,
        repeated_transient_sizes, replay_limit_evidence, schedule_lost_intersections,
        schedule_moved_intersections, schedule_moved_metrics,
    },
    navigation::archive_navigation_target,
    observed_redirect::{
        ObservedRedirectDecision, attach_observed_redirect_report, prove_observed_redirect,
        report_observed_gate_states,
    },
    probe::execute_probe_detailed,
    probe_context::ProbeContext,
    rectangle_retry::{live_rectangles_confirmed, live_size_reads, retry_document_rectangles},
    request::{
        ExecuteOptions, ExecuteTimeSelection, ExecutionPreparation, PrepareModelRequest,
        PreparedExpansion, reown_preparation,
    },
    routes::{
        execution_base_url, redirect_expectation, route_for_component, route_from_url,
        selected_route_for_component,
    },
    runtime_fonts,
    runtime_rounds::execute_context_with_runtime_resources,
    selected_state::{
        execution_overlay, selected_state_name, state_input_provenance, worker_state,
    },
    server_document::{ServerDocumentBudget, server_document_html},
    static_document::{DocumentClassification, classify_static_document},
    verification::non_finite_layout_answers,
};
use crate::failure;
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::BTreeSet, fs, path::Path, sync::Arc, time::Duration};

const LAYOUT_BRIDGE_MAX_ROUNDS: u32 = 4;

fn write_execution_report(path: Option<&Path>, report: &Value) -> Result<(), (u8, Value)> {
    let Some(path) = path else {
        return Ok(());
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| failure(3, &error.to_string()))?;
    }
    fs::write(
        path,
        serde_json::to_vec_pretty(report).map_err(|error| failure(3, &error.to_string()))?,
    )
    .map_err(|error| failure(3, &error.to_string()))
}

fn write_execution_report_augmented(
    path: Option<&Path>,
    report: &Value,
    observed_redirect: Option<&Value>,
) -> Result<(), (u8, Value)> {
    let Some(observed_redirect) = observed_redirect else {
        return write_execution_report(path, report);
    };
    if report.get("observedRedirect").is_some() {
        return write_execution_report(path, report);
    }
    let mut report = report.clone();
    attach_observed_redirect_report(&mut report, observed_redirect);
    write_execution_report(path, &report)
}

pub fn prepare_model<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    prepare_model_impl(model, request, true, None)
}

fn prepare_model_impl<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    allow_observed_redirect: bool,
    observed_redirect_report: Option<&Value>,
) -> Result<ExecutionPreparation<'a>, (u8, Value)> {
    let PrepareModelRequest {
        model_path,
        component,
        inputs,
        state,
        width,
        height,
        model_sha256,
        options,
        expand_options,
    } = *request;
    if !options.enabled {
        return Ok(ExecutionPreparation {
            dependencies: Default::default(),
            model: Cow::Borrowed(model),
            evidence: None,
            failure: None,
            expanded: None,
            runtime_fonts: Default::default(),
        });
    }
    let fallback = |reason: String| ExecutionPreparation {
        dependencies: Default::default(),
        model: Cow::Borrowed(model),
        evidence: None,
        failure: Some(reason),
        expanded: None,
        runtime_fonts: Default::default(),
    };
    let selected = match selected_state_name(inputs, state).or_else(|| state.map(str::to_owned)) {
        Some(selected) => selected,
        None if inputs.is_some() => {
            return Ok(fallback(
                "execution-input-missing: no selectable sourceInputs state".into(),
            ));
        }
        None => "default".to_owned(),
    };
    if inputs.map_or(selected != "default", |inputs| {
        !inputs["states"][&selected].is_object()
    }) {
        return Ok(fallback(
            "execution-input-missing: invalid or missing selected state".into(),
        ));
    }
    if selected.starts_with("mock:") {
        let executable = inputs
            .and_then(|inputs| inputs.get("states"))
            .and_then(Value::as_object)
            .and_then(|states| states.get(&selected))
            .and_then(|state| state.get("execution"))
            .and_then(Value::as_object)
            .is_some_and(|execution| {
                ["storage", "sessionStorage", "cookies"]
                    .iter()
                    .any(|field| {
                        execution
                            .get(*field)
                            .and_then(Value::as_object)
                            .is_some_and(|values| !values.is_empty())
                    })
            });
        if !executable {
            return Ok(fallback(
                "execution-unavailable: synthetic internal-state mocks use the labelled static fallback".into(),
            ));
        }
    }
    let Some((project, snapshot_path, snapshot_hash, snapshot)) = project_snapshot(model_path)
    else {
        return Ok(fallback(
            "execution-input-missing: snapshot.json does not declare projectRoot".into(),
        ));
    };
    let (_selected, _environment, mut execution) = execution_overlay(inputs, state);
    // An explicit base URL or a state URL already names the document to execute.
    let state_url = execution.get("url").is_some();
    let selected_route = if state_url || (options.base_url.is_some() && options.route.is_none()) {
        route_for_component(model, component)
    } else {
        match selected_route_for_component(model, component, options.route.as_deref()) {
            Ok(route) => route,
            Err(reason) => return Ok(fallback(reason)),
        }
    };
    // A declared redirect source is executed as requested and proven at its target (#915).
    let mut redirect = None;
    if !state_url
        && options.route.is_some()
        && let Some(route) = selected_route.as_deref()
    {
        match redirect_expectation(model, component, route) {
            Ok(found) => redirect = found,
            Err(reason) => return Ok(fallback(reason)),
        }
    }
    let options = &ExecuteOptions {
        route: if state_url {
            None
        } else {
            options.route.as_ref().and(selected_route.clone())
        },
        ..options.clone()
    };
    let archive = model_path.parent().unwrap_or_else(|| Path::new("."));
    let mut route_shell = false;
    let mut archived_document = None;
    let mut archived_path = None;
    let mut server_evidence = None;
    if let Some(route) = selected_route
        && let Some(shells) = execution.get("routeShells").and_then(Value::as_object)
    {
        let Some(entry) = shells.get(&route).and_then(Value::as_object) else {
            return Ok(fallback(format!(
                "execution-input-missing: route {route}: no prerendered HTML evidence was recorded for this route"
            )));
        };
        if let Some(reason) = entry.get("reason").and_then(Value::as_str) {
            if let Some(server) = entry.get("server") {
                server_evidence = Some((route.clone(), server.clone()));
                route_shell = true;
            } else {
                return Ok(fallback(format!("execution-input-missing: {reason}")));
            }
        } else {
            if let Some(digest) = entry.get("documentSha256")
                && options.html.is_none()
            {
                let Some(digest) = digest
                    .as_str()
                    .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                else {
                    return Ok(fallback(
                        "execution-input-missing: invalid archived document digest".into(),
                    ));
                };
                let file = archive.join(format!("asset-{digest}.bin"));
                if !file
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024)
                    || file_sha256(&file).as_deref() != Some(digest)
                {
                    return Ok(fallback(
                        "execution-input-missing: archived route document missing or changed"
                            .into(),
                    ));
                }
                archived_document = Some(file);
                if execution.get("routingMode").is_none() {
                    archived_path = Some(route.clone());
                }
            }
            let html = entry.get("html").and_then(Value::as_str).map(str::to_owned);
            let root = entry
                .get("artifactRoot")
                .and_then(Value::as_str)
                .map(str::to_owned);
            route_shell = entry.get("routeShell").and_then(Value::as_bool) == Some(true);
            if let Some(html) = html {
                execution.insert("html".into(), json!(html));
            }
            if let Some(root) = root {
                execution.insert("artifactRoot".into(), json!(root));
            }
        }
    }
    let (base_url, mock_route_input) =
        match execution_base_url(options, &execution, model, component) {
            Ok(result) => result,
            Err(reason) => return Ok(fallback(reason)),
        };
    let timeout = Duration::from_millis(options.timeout_ms.unwrap_or(10_000).max(1));
    let memory = options
        .memory_mebibytes
        .unwrap_or(384)
        .clamp(64, 512)
        .saturating_mul(1024 * 1024);
    let mut server_html_tempdir = None;
    let mut server_html = None;
    if let Some((route, server)) = server_evidence.as_ref() {
        match server_document_html(
            &project,
            route,
            server,
            inputs,
            state,
            ServerDocumentBudget {
                timeout,
                memory_cap_bytes: memory,
                cancellation: options.cancellation.clone(),
            },
        ) {
            Ok((directory, html, _server_output)) => {
                server_html_tempdir = Some(directory);
                server_html = Some(html);
            }
            Err(reason) => return Ok(fallback(reason)),
        }
    }
    // An HTML map inside a repository names its own app root. Automatic discovery
    // must not pick a different workspace member's shell or scripts.
    let app_root = project_app_root_near_model(model_path, &project);
    let dialog_binding = dialog::binding(model, component);
    let automatic_document = (static_document_component(model, component)
        || dialog_binding.is_some())
        && options.html.is_none()
        && options.artifact_root.is_none()
        && !execution.contains_key("html")
        && !execution.contains_key("artifactRoot")
        && server_html.is_none();
    let discovery_root = if automatic_document {
        let Some(root) = app_root.as_ref() else {
            return Ok(fallback("execution-input-missing: mapped app directory is unavailable or outside the project".into()));
        };
        root
    } else {
        &project
    };
    let mut shell_discovery: Option<crate::declared_shell::ResolvedDeclaredShell> = None;
    let has_archived_document = archived_document.is_some();
    let (artifact, html) = if let Some(html) = server_html.or(archived_document) {
        let Some(artifact) = discover_artifact_root(
            &project,
            archive,
            &execution,
            options.artifact_root.as_deref(),
        ) else {
            return Ok(fallback(
                "execution-input-missing: no built client artifact root was found".into(),
            ));
        };
        (artifact, html)
    } else if options.html.is_none() && execution.get("html").is_none() {
        match crate::declared_shell::discover_declared_shell(
            discovery_root,
            options.artifact_root.as_deref(),
        ) {
            Ok(Some(resolved)) => {
                let pair = (resolved.artifact_root.clone(), resolved.html.clone());
                shell_discovery = Some(resolved);
                pair
            }
            Err(reason) => return Ok(fallback(reason)),
            Ok(None) => {
                let Some(artifact) = discover_artifact_root(
                    discovery_root,
                    archive,
                    &execution,
                    options.artifact_root.as_deref(),
                ) else {
                    return Ok(fallback(
                        "execution-input-missing: no built client artifact root was found".into(),
                    ));
                };
                let Some(html) = discover_html(
                    discovery_root,
                    archive,
                    &artifact,
                    &execution,
                    options.html.as_deref(),
                    &base_url,
                ) else {
                    return Ok(fallback(
                        "execution-input-missing: no HTML shell was found in the client build output; server build output was not inspected because execution is client-only".into(),
                    ));
                };
                (artifact, html)
            }
        }
    } else {
        let Some(artifact) = discover_artifact_root(
            &project,
            archive,
            &execution,
            options.artifact_root.as_deref(),
        ) else {
            return Ok(fallback(
                "execution-input-missing: no built client artifact root was found".into(),
            ));
        };
        let Some(html) = discover_html(
            &project,
            archive,
            &artifact,
            &execution,
            options.html.as_deref(),
            &base_url,
        ) else {
            return Ok(fallback(
                "execution-input-missing: no HTML shell was found in the client build output; server build output was not inspected because execution is client-only".into(),
            ));
        };
        (artifact, html)
    };
    let shell_classic_scripts =
        execution.get("classicScripts").and_then(Value::as_str) == Some("document-order");
    let explicit_client_entry = options.module.is_some()
        || execution.get("module").is_some()
        || options.bootstrap_js.is_some()
        || execution.get("bootstrapJs").is_some()
        || execution.get("bootData").is_some()
        || shell_classic_scripts;
    let prefix = options.asset_prefix.as_deref();
    if let Some(prefix) = prefix {
        if options.module.is_some() || execution.get("module").is_some() {
            return Ok(fallback(
                "execution-input-missing: an asset prefix requires document-owned scripts".into(),
            ));
        }
        // A second physical tree under the public path would give the same URL two owners.
        let nested = artifact.join(prefix.trim_matches('/'));
        if !valid_asset_prefix(prefix)
            || !matches!(fs::symlink_metadata(nested), Err(err) if err.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(fallback(
                "execution-input-missing: ambiguous or invalid artifact asset prefix".into(),
            ));
        }
    }
    // Resolve relative script URLs against the deployed document, before
    // classifying them. The lookup above still uses the archive route.
    let mut mapped_document = if !explicit_client_entry
        && !has_archived_document
        && !route_shell
        && redirect.is_none()
        && execution.get("routingMode").is_none()
    {
        mapped_document_binding(
            model,
            component,
            app_root.as_deref(),
            &artifact,
            &html,
            &base_url,
            options.site_prefix,
        )
    } else {
        None
    };
    let base_url = if options.site_prefix {
        let (Some(binding), Some(prefix), Ok(mut public)) =
            (mapped_document.as_mut(), prefix, url::Url::parse(&base_url))
        else {
            return Ok(fallback(
                "execution-input-missing: a site prefix requires a unique literal mapped document"
                    .into(),
            ));
        };
        let deployed = format!("{prefix}{}", public.path().trim_start_matches('/'));
        binding["route"] = json!(public.path());
        binding["path"] = json!(deployed);
        public.set_path(&deployed);
        public.to_string()
    } else {
        base_url
    };
    let classification = classify_static_document(
        model,
        component,
        &project,
        ArtifactAssets {
            root: &artifact,
            prefix,
        },
        &html,
        &base_url,
        explicit_client_entry,
    );
    if let DocumentClassification::UnsupportedStaticDocument(reason, blockers) = &classification
        && !shell_classic_scripts
    {
        let mut result = fallback(format!("execution-input-missing: {reason}"));
        if let Some(primary) = blockers.first {
            result.evidence = Some(json!({
                "primaryScriptBlocker": primary,
                "scriptBlockers": blockers.all,
            }));
        }
        return Ok(result);
    }
    let static_document = matches!(
        &classification,
        DocumentClassification::StaticDocument { .. }
    );
    let static_document_module_scripts = matches!(
        &classification,
        DocumentClassification::StaticDocument {
            module_scripts: 1..,
            ..
        }
    );
    if static_document && !options.site_prefix {
        mapped_document = None;
    }
    if options.site_prefix
        && !static_document
        && mapped_document
            .as_ref()
            .is_some_and(|binding| binding["route"].as_str().is_some_and(|r| r.ends_with('/')))
    {
        return Ok(fallback(
            "execution-input-missing: directory mount requires a static document".into(),
        ));
    }
    let module = if static_document {
        None
    } else {
        let module = options
            .module
            .clone()
            .or_else(|| {
                execution
                    .get("module")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .or_else(|| {
                // A verified route document already identifies its scripts. Other
                // pages may share this artifact directory and its manifest.
                if has_archived_document || prefix.is_some() || mapped_document.is_some() {
                    None
                } else {
                    module_from_client_manifest(&artifact).or_else(|| discover_module(&artifact))
                }
            });
        if let Some(module) = module {
            if !module_inside_artifact(&artifact, &module) {
                return Ok(fallback(
                    "execution-input-missing: the built client entry is outside the client artifact root"
                        .into(),
                ));
            }
            Some(module)
        } else if html_has_module_scripts(&html) || shell_classic_scripts || route_shell {
            None
        } else {
            return Ok(fallback(
                "execution-input-missing: no built client entry was proven by the HTML shell, client manifest, or an unambiguous artifact".into(),
            ));
        }
    };
    let (_state_name, mut worker_state) = worker_state(inputs, state);
    // This sandbox setting is an explicit CLI selection, never a boot-data field.
    if let Some(fields) = worker_state.as_object_mut() {
        fields.remove("_duiDialog");
        if let Some(binding) = dialog_binding {
            if !static_document {
                return Ok(fallback(
                    "execution-input-missing: dialog requires its mapped document".into(),
                ));
            }
            fields.insert("_duiDialog".into(), binding);
        }
        fields.remove("_duiRecordedScripts");
        fields.remove("_duiDeferredScripts");
        if let DocumentClassification::StaticDocument {
            recorded_scripts,
            deferred_scripts,
            ..
        } = &classification
        {
            if *recorded_scripts > 0 {
                fields.insert("_duiRecordedScripts".into(), json!(recorded_scripts));
            }
            if *deferred_scripts > 0 {
                fields.insert("_duiDeferredScripts".into(), json!(deferred_scripts));
            }
        }
        fields.remove("_duiMappedDocument");
        if let Some(binding) = mapped_document {
            fields.insert("_duiMappedDocument".into(), binding);
        }
        fields.remove("_duiAssetPrefix");
        if let Some(value) = prefix {
            fields.insert("_duiAssetPrefix".into(), json!(value));
        }
    }
    if let Some(path) = archived_path {
        worker_state["archivedRoute"] = json!(path);
    }
    if options.virtual_clock {
        worker_state["virtualClock"] = Value::Bool(true);
    }
    worker_state["canvasFrame"] = Value::Bool(true);
    // Use the same media facts for executed branches and the CSS cascade.
    // The complete worker state is already part of the execution cache key.
    let media = expand_options
        .and_then(|options| options.viewport)
        .map_or(options.media, |viewport| viewport.media);
    let preference = media.prefers_color_scheme.unwrap_or(sm::ColorScheme::Light);
    worker_state["media"] = json!({
        "prefers-color-scheme": preference,
        "hover": media.hover,
        "pointer": media.pointer,
        "prefers-reduced-motion": media.prefers_reduced_motion,
        "prefers-contrast": media.prefers_contrast,
        "forced-colors": media.forced_colors,
    });
    match options.execute_time {
        ExecuteTimeSelection::Combined => {}
        ExecuteTimeSelection::Settle => {
            worker_state["executionTime"] = json!({"selection":"settle"});
        }
        ExecuteTimeSelection::TimeMs(time_ms) => {
            worker_state["executionTime"] = json!({"selection":"time","timeMs":time_ms});
        }
    }
    let input_provenance =
        state_input_provenance(mock_route_input, inputs, state, &execution, &worker_state);
    // Remote stylesheets the initial document loads are read here, in the shell, before the
    // confined executor runs (#935). Their bodies are executor input, so they are part of
    // the worker state and therefore of the executed-expansion cache key.
    let remote = if prefix.is_some() {
        crate::remote_resources::RemoteDocumentResources::default()
    } else {
        crate::remote_resources::read_document_resources(&html, &artifact, &base_url)
    };
    if !remote.worker.is_empty()
        && let Some(environment) = worker_state
            .get_mut("environment")
            .and_then(Value::as_object_mut)
    {
        environment.insert(
            "remoteResources".into(),
            Value::Object(remote.worker.clone()),
        );
    }
    if let Some(language) = options.language.as_deref()
        && let Some(environment) = worker_state
            .get_mut("environment")
            .and_then(Value::as_object_mut)
    {
        environment.insert("language".into(), Value::String(language.to_owned()));
    }
    let Some(build) = build_evidence::Evidence::new(
        &snapshot_path,
        snapshot_hash,
        snapshot.get("buildProof"),
        model,
        &project,
        &artifact,
        inputs,
    ) else {
        return Ok(fallback(
            "execution-input-missing: build proof does not match model, inputs or artifacts".into(),
        ));
    };
    let context = ProbeContext {
        archive_navigation: options.archive_navigation && state.is_none(),
        session_evidence: None,
        default_state: inputs
            .and_then(|i| i["defaultState"].as_str())
            .unwrap_or("default")
            == selected,
        build,
        artifact_root: artifact,
        html,
        module,
        project_root: project.clone(),
        app_root: app_root.unwrap_or_else(|| project.clone()),
        base_url: base_url.clone(),
        width: width.unwrap_or(1440.0).round().max(1.0) as u32,
        height: height.unwrap_or(920.0).round().max(1.0) as u32,
        state: worker_state,
        bootstrap_js: options.bootstrap_js.clone().or_else(|| {
            execution
                .get("bootstrapJs")
                .and_then(Value::as_str)
                .map(|path| path_in_project(&project, path))
        }),
        static_document,
        static_document_module_scripts,
        route_shell,
        shell_classic_scripts: execution.get("classicScripts").and_then(Value::as_str)
            == Some("document-order"),
        timeout,
        memory_cap_bytes: memory,
        cancellation: options.cancellation.clone(),
        server_html_tempdir: server_html_tempdir.map(Arc::new),
        remote_records: remote.records.clone().into(),
        initial_remote_records: remote.records.into(),
        font_inputs: remote.font_inputs.into(),
        remote_unavailable: remote.unavailable.into(),
        redirect: redirect.clone(),
    };
    // An explicit base URL or a declared routing mode is the caller's choice; only an
    // undeclared route may switch to hash routing after the executor observes it.
    let detect_hash_routing = !context.static_document
        && !options.site_prefix
        && options.base_url.is_none()
        && execution.get("routingMode").is_none()
        && !context.base_url.contains("#/");
    let start_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let stale_build =
        || fallback("execution-input-missing: built artifacts predate the live source edit".into());
    let mut executed_cache = expand_options
        .and_then(|expand_options| {
            execution_cache_key(
                &context,
                &context.base_url,
                detect_hash_routing,
                model_sha256,
                inputs,
                state,
                expand_options,
            )
        })
        .and_then(|(key, key_hash)| executed_cache_path(&key_hash).map(|path| (key, path)));
    if let Some((key, path)) = executed_cache.as_ref()
        && let Some(entry) = read_executed_cache(path, key)
    {
        if !build_after_edit(options.source_edit_ns, entry.dependencies.keys()) {
            return Ok(stale_build());
        }
        if !build_evidence::current(&context.build.pinned) {
            return Ok(stale_build());
        }
        let mut dependencies = entry.dependencies;
        dependencies.extend(context.build.pinned.clone());
        write_execution_report_augmented(
            options.report_path.as_deref(),
            &entry.execution_output,
            observed_redirect_report,
        )?;
        return Ok(ExecutionPreparation {
            dependencies,
            model: Cow::Borrowed(model),
            evidence: entry.execution_output.get("metrics").cloned(),
            failure: None,
            expanded: Some(PreparedExpansion::Cached {
                model: entry.expanded_model,
                report: entry.expand_report,
            }),
            runtime_fonts: runtime_fonts::blobs(&entry.execution_output),
        });
    }
    let mut execution_dependencies = std::collections::BTreeSet::new();
    if let Some(module) = context.module.as_ref() {
        execution_dependencies.insert(module.clone());
    }
    if let Some((modules, _)) = module_script_evidence_from_html(&context.html) {
        execution_dependencies.extend(modules);
    }
    execution_dependencies.insert(context.html.to_string_lossy().into_owned());
    if let Some(bootstrap) = context.bootstrap_js.as_ref() {
        execution_dependencies.insert(bootstrap.to_string_lossy().into_owned());
    }
    let before = hash_execution_dependencies(&context.artifact_root, &execution_dependencies);
    let mut bootstrap_sites = BTreeSet::new();
    let mut bootstrap_sizes = Vec::new();
    let layout_options = |options: &dui_expand::ExpandOptions, active: &ProbeContext| {
        let mut options = options.clone();
        options.settled_execution = true;
        if let Some(viewport) = &mut options.viewport {
            viewport.media.screen_size = Some((active.width, active.height));
            viewport.media.prefers_color_scheme = Some(preference);
        }
        options
    };
    let (active_context, mut execution_output, mut executed_model) =
        match execute_context_with_runtime_resources(
            &context,
            model,
            component,
            inputs,
            input_provenance,
            detect_hash_routing,
            |failure| {
                let options = layout_options(expand_options?, &context);
                let mut fonts = crate::archive_text::FontSession::executing(model_path);
                if let Some(output) = failure.output.as_ref() {
                    fonts.set_runtime_fonts(runtime_fonts::blobs(output));
                }
                let (output, converted, sites) = retry_document_rectangles(
                    &context,
                    model,
                    component,
                    input_provenance,
                    &options,
                    &mut fonts,
                    failure.output.as_mut()?,
                )?;
                bootstrap_sizes = live_size_reads(&output)?;
                bootstrap_sites = sites;
                Some((output, converted))
            },
        ) {
            Ok(success) => success,
            Err(mut probe_failure) => {
                if allow_observed_redirect
                    && context.default_state
                    && context.redirect.is_none()
                    && !state_url
                    && probe_failure
                        .reason
                        .starts_with("execution-route-mismatch:")
                    && let Some(requested_route) = route_from_url(&context.base_url)
                {
                    match prove_observed_redirect(
                        &context,
                        model,
                        component,
                        &requested_route,
                        inputs,
                        &selected,
                        options.language.as_deref(),
                        probe_failure.output.as_ref(),
                        Some(&probe_failure.reason),
                    ) {
                        ObservedRedirectDecision::Proven(proof) => {
                            let proof = *proof;
                            let mut nested_options = options.clone();
                            if nested_options.route.is_none() {
                                nested_options.route = Some(requested_route.clone());
                            }
                            let mut nested_expand_options = expand_options.cloned();
                            if let Some(nested) = nested_expand_options.as_mut() {
                                nested.component = proof.target_component.clone();
                            }
                            let nested_model_sha256 = if model_sha256.is_some() {
                                serde_json::to_vec(&proof.model)
                                    .ok()
                                    .map(|bytes| format!("{:x}", Sha256::digest(bytes.as_slice())))
                            } else {
                                None
                            };
                            let nested = prepare_model_impl(
                                &proof.model,
                                &PrepareModelRequest {
                                    model_path,
                                    component: &proof.target_component,
                                    inputs,
                                    state,
                                    width,
                                    height,
                                    model_sha256: nested_model_sha256.as_deref(),
                                    options: &nested_options,
                                    expand_options: nested_expand_options.as_ref(),
                                },
                                false,
                                Some(&proof.report),
                            )?;
                            return Ok(reown_preparation(nested));
                        }
                        ObservedRedirectDecision::Rejected(report) => {
                            if let Some(output) = probe_failure.output.as_mut() {
                                attach_observed_redirect_report(output, &report);
                            }
                            let mut evidence =
                                probe_failure.evidence.take().unwrap_or_else(|| json!({}));
                            if let Some(object) = evidence.as_object_mut() {
                                object.insert("observedRedirect".into(), report);
                            } else {
                                evidence = json!({
                                    "execution": evidence,
                                    "observedRedirect": report,
                                });
                            }
                            probe_failure.evidence = Some(evidence);
                        }
                    }
                }
                if let Some(output) = probe_failure.output.as_ref() {
                    write_execution_report_augmented(
                        options.report_path.as_deref(),
                        output,
                        observed_redirect_report,
                    )?;
                }
                return Ok(ExecutionPreparation {
                    dependencies: Default::default(),
                    model: Cow::Borrowed(model),
                    evidence: probe_failure.evidence,
                    failure: Some(probe_failure.reason),
                    expanded: None,
                    runtime_fonts: Default::default(),
                });
            }
        };
    let changed_build = || {
        fallback("execution-input-missing: runtime file bytes changed or were absent from the build proof".into())
    };
    // Runtime resource input is discovered only by executing once. The cache key used before
    // that execution cannot contain it, so the authoritative key is the final context's key.
    // A hit here still has the exact responses in `workerStateSha256`; a miss is written below.
    executed_cache = expand_options
        .and_then(|expand_options| {
            execution_cache_key(
                &active_context,
                &context.base_url,
                detect_hash_routing,
                model_sha256,
                inputs,
                state,
                expand_options,
            )
        })
        .and_then(|(key, key_hash)| executed_cache_path(&key_hash).map(|path| (key, path)));
    if let Some((key, path)) = executed_cache.as_ref()
        && let Some(entry) = read_executed_cache(path, key)
    {
        if !build_after_edit(options.source_edit_ns, entry.dependencies.keys()) {
            return Ok(stale_build());
        }
        // A hit after resource discovery must also agree with the bytes
        // consumed in the just-completed discovery probes.
        let Some((observed, _)) = context.build.verified() else {
            return Ok(changed_build());
        };
        if !observed
            .iter()
            .all(|(path, sha)| entry.dependencies.get(path) == Some(sha))
        {
            return Ok(changed_build());
        }
        let mut dependencies = entry.dependencies;
        dependencies.extend(context.build.pinned.clone());
        write_execution_report_augmented(
            options.report_path.as_deref(),
            &entry.execution_output,
            observed_redirect_report,
        )?;
        return Ok(ExecutionPreparation {
            dependencies,
            model: Cow::Borrowed(model),
            evidence: entry.execution_output.get("metrics").cloned(),
            failure: None,
            expanded: Some(PreparedExpansion::Cached {
                model: entry.expanded_model,
                report: entry.expand_report,
            }),
            runtime_fonts: runtime_fonts::blobs(&entry.execution_output),
        });
    }
    collect_execution_dependency_files(&execution_output, &mut execution_dependencies);

    let runtime_resource_rounds = execution_output
        .pointer("/metrics/runtimeResourceRounds")
        .cloned();
    let mut final_expanded = None;
    if let Some(expand_options) = expand_options {
        let feedback_directory =
            tempfile::tempdir().map_err(|error| failure(3, &error.to_string()))?;
        let feedback_path = feedback_directory.path().join("measurements.json");
        let layout_width = expand_options
            .viewport
            .map(|viewport| viewport.width)
            .unwrap_or_else(|| width.unwrap_or(1440.0));
        let layout_height = expand_options
            .viewport
            .and_then(|viewport| viewport.height)
            .unwrap_or_else(|| height.unwrap_or(920.0));
        let execution_expand_options = layout_options(expand_options, &active_context);
        let mut read_time: Option<Value> = None;
        let mut rectangle_cache = std::collections::BTreeMap::<_, Option<Value>>::new();
        let mut compact_retry = false;
        let mut compact_documents = true;
        // A fresh worker still verifies element and registration identity. Reuse
        // only the pure layout result of an identical request (including targets)
        // in this expansion, under the same model, viewport and font session.
        let mut last_delivery: Option<([u8; 32], Value)> = None;
        let mut probe_texts = BTreeSet::new();
        let mut probe_paths = BTreeSet::new();
        let mut rectangle_paths = bootstrap_sites.clone();
        let mut moved_metrics: BTreeSet<String> = bootstrap_sizes
            .iter()
            .map(|(path, _)| path.clone())
            .collect();
        rectangle_paths.extend(moved_metrics.iter().cloned());
        let mut moved_intersections = BTreeSet::new();
        let mut input_boxes: Option<Value> = None;
        let mut input_lookups = Value::Array(Vec::new());
        let mut input_round = 0u32;
        let mut fonts = crate::archive_text::FontSession::executing(model_path);
        fonts.set_runtime_fonts(runtime_fonts::blobs(&execution_output));
        let mut rounds = Vec::new();
        let mut converged = false;
        let mut limit_evidence = None;
        let mut stop_reason = None;
        let mut final_canvas_sizes = std::collections::BTreeMap::new();
        for round in 1..=LAYOUT_BRIDGE_MAX_ROUNDS {
            let routes = SnapshotRoutes {
                request: &active_context.base_url,
                source: (component, active_context.proof_url()),
                destination: archive_navigation_target(
                    model,
                    component,
                    &active_context,
                    &execution_output,
                )
                .and_then(|(screen, proof)| {
                    Some((
                        execution_output["settledUrl"].as_str()?.to_owned(),
                        screen.component.as_str(),
                        proof,
                    ))
                }),
            };
            let snapshot = execution_output
                .as_object_mut()
                .and_then(|obj| obj.remove("readTimeSnapshot"));
            let executor_cpu_ms = execution_output
                .pointer("/metrics/cpuMs")
                .cloned()
                .unwrap_or(Value::Null);
            let mut reads = measurement_read_evidence(&execution_output);
            let read_count = reads
                .get("count")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            // A pending callback cannot have changed the attributes used to
            // calculate its own first entry. Measure this snapshot, then expand
            // only the final round with the public observer uncertainty guard.
            let pending_observer =
                reads["reads"].as_array().into_iter().flatten().any(|read| {
                    read["api"] == "IntersectionObserver" && read["status"] == "unknown"
                });
            let expand = if pending_observer {
                dui_expand::expand_for_layout_feedback
            } else {
                dui_expand::expand_model
            };
            let container_fixed_point = match expand_container_query_fixed_point_with(
                &mut fonts,
                &executed_model,
                &execution_expand_options,
                expand,
            ) {
                Ok(fixed_point) => fixed_point,
                Err(error) => {
                    rounds.push(json!({
                        "round": round,
                        "measurementInputRound": input_round,
                        "executorCpuMs": executor_cpu_ms.clone(),
                        "measurementReads": reads,
                        "layoutError": format!("expansion-unavailable: {error}"),
                    }));
                    stop_reason = Some(format!("expansion-unavailable: {error}"));
                    break;
                }
            };
            let mut expanded = container_fixed_point.expanded;
            // Only component props can change during image measurement. Keep
            // the public tree separate without copying the CSS or other metadata.
            // Pending observers always re-expand before publishing.
            let original = (!pending_observer).then(|| expanded.model.components.clone());
            crate::expand_image_assets::annotate_intrinsic_dimensions(
                &mut expanded.model,
                model_path,
            );
            let feedback_model = &expanded.model;
            let publish = |mut expanded: dui_expand::ExpandedModel| {
                if let Some(components) = original {
                    expanded.model.components = components;
                    Ok(expanded)
                } else {
                    drop(expanded);
                    let mut publish_fonts = crate::archive_text::FontSession::executing(model_path);
                    expand_container_query_fixed_point(
                        &mut publish_fonts,
                        &executed_model,
                        &execution_expand_options,
                    )
                    .map(|fixed_point| fixed_point.expanded)
                    .map_err(|error| failure(3, &error.to_string()))
                }
            };
            let (feedback, canvas_sizes) = match measurement_feedback(
                &mut fonts,
                &mut reads,
                feedback_model,
                component,
                MeasurementViewport {
                    width: layout_width,
                    height: layout_height,
                    root_font_size: expand_options.root_font_size,
                    empty_cascade_complete: false,
                },
                Some(&expanded.report.built_css_cascade),
            ) {
                Ok(feedback) => feedback,
                Err(error) => {
                    rounds.push(json!({
                        "round": round,
                        "measurementInputRound": input_round,
                        "executorCpuMs": executor_cpu_ms.clone(),
                        "measurementReads": reads,
                        "layoutError": error,
                    }));
                    stop_reason = Some(error);
                    final_expanded = Some(publish(expanded)?);
                    break;
                }
            };
            final_canvas_sizes = canvas_sizes;
            let boxes = feedback_boxes(&feedback);
            let lookups = measurement_box_lookups(&execution_output);
            // Root scroll reads need a current document even when the root
            // stays at the same path. The sample can fill before the first read.
            let viewport_reads = &reads["viewportScrollReads"];
            let schedule_viewport = execution_output["settled"] == true
                && [
                    ("width", "viewportScrollWidth"),
                    ("height", "viewportScrollHeight"),
                ]
                .iter()
                .any(|&(axis, field)| {
                    viewport_reads[axis].as_u64().is_some_and(|n| n > 0)
                        && boxes["/html[1]"][field].is_number()
                })
                && rectangle_paths.insert("/html[1]".to_owned());
            // Schedule missing geometry only for actual rectangle reads whose
            // targets moved or vanished. A settled sibling is never evidence.
            if round == 1 && execution_output["settled"] == true {
                for read in reads["reads"].as_array().into_iter().flatten() {
                    if matches!(
                        read["api"].as_str(),
                        Some("getBoundingClientRect" | "getClientRects")
                    ) && read["status"] == "unknown"
                        && let Some(path) = read["xpath"].as_str()
                        && let Some(settled) = read.get("settledXpath")
                        && settled != path
                        && settled.as_str().is_none_or(|p| boxes.get(p).is_none())
                    {
                        rectangle_paths.insert(path.to_owned());
                    }
                }
            }
            // Width-only evidence cannot answer rectangle reads. Keep such paths
            // in the live reply without scheduling unrelated rectangle captures.
            let mut width_paths = BTreeSet::new();
            let mut width_reads = 0;
            for read in reads["reads"].as_array().into_iter().flatten() {
                if width_paths.len() + rectangle_paths.len() >= 256 {
                    break;
                }
                if read["api"] == "clientWidth"
                    && read["status"] == "unknown"
                    && let Some(path) = read["xpath"].as_str()
                    && path.len() <= 512
                    && boxes[path]["sizeOnly"] == true
                    && boxes[path]["clientWidth"].is_number()
                {
                    width_paths.insert(path.to_owned());
                    width_reads += 1;
                }
            }
            // Live DOM mutations can exceed the ordinary six frames. Only
            // compact documents qualify for the existing bounded retry.
            compact_retry |= width_reads > 6;
            let scheduled_before = moved_metrics.len() + moved_intersections.len();
            if execution_output["settled"] == true && round < LAYOUT_BRIDGE_MAX_ROUNDS {
                schedule_moved_metrics(&mut moved_metrics, &reads, &boxes);
                rectangle_paths.extend(moved_metrics.iter().cloned());
                schedule_moved_intersections(&mut moved_intersections, &lookups, &boxes);
                schedule_lost_intersections(&mut moved_intersections, &reads, &boxes);
                if !moved_intersections.is_empty() {
                    rectangle_paths.insert("/html[1]".to_owned());
                    rectangle_paths.extend(moved_intersections.iter().cloned());
                }
            }
            let previous_counts = (probe_paths.len(), probe_texts.len());
            if let Some(samples) = execution_output
                .as_object_mut()
                .and_then(|o| o.remove("textProbes"))
            {
                for (name, set) in [("texts", &mut probe_texts), ("paths", &mut probe_paths)] {
                    for value in samples[name]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        if set.len() >= 256 {
                            break;
                        }
                        set.insert(value.to_owned());
                    }
                }
            }
            let mut new_feedback = schedule_viewport
                || (round == 1 && !rectangle_paths.is_empty())
                || scheduled_before != moved_metrics.len() + moved_intersections.len()
                || (probe_paths.len(), probe_texts.len()) != previous_counts;
            if round == 1 && execution_output["settled"] == true {
                read_time = rectangle_request(&reads, &boxes, feedback_model, component);
                new_feedback |= read_time.is_some();
            } else if let Some(request) = read_time.as_ref().filter(|r| r.get("box").is_none()) {
                read_time = snapshot.as_ref().and_then(|doc| {
                    let current = rectangle_request(&reads, &boxes, feedback_model, component)?;
                    if &current != request {
                        return None;
                    }
                    measure_read_time(
                        doc,
                        request,
                        &active_context,
                        model,
                        &routes,
                        &mut fonts,
                        &execution_expand_options,
                    )
                });
                new_feedback |= read_time.is_some();
            }
            let fixed_point = !new_feedback
                && (read_count == 0
                    || (input_boxes.as_ref() == Some(&boxes) && input_lookups == lookups)
                    || (input_boxes.is_none() && empty_measurement_input(Some(&boxes))));
            // A non-finite write can invalidate every later measurement.
            // It schedules more work only. Answers still require live layout.
            compact_retry |= repeated_transient_sizes(&reads, &moved_metrics)
                || reads
                    .pointer("/nonFiniteDimensions/writes")
                    .and_then(Value::as_array)
                    .is_some_and(|writes| {
                        writes
                            .iter()
                            .any(|w| w["precedingNonFiniteRead"].as_u64().is_some_and(|i| i > 0))
                    });
            rounds.push(json!({
                "round": round,
                "measurementInputRound": input_round,
                "executorCpuMs": executor_cpu_ms.clone(),
                "measurementReads": reads,
                "knownBoxes": feedback.get("counts").and_then(|counts| counts.get("known")).cloned().unwrap_or(json!(0)),
                "fontAdvances": feedback["fontAdvances"],
                "sizeOnlyBoxes": feedback["counts"]["sizeOnly"],
                "unresolvedMeasurements": feedback.get("counts").and_then(|counts| counts.get("unresolved")).cloned().unwrap_or(json!(0)),
                "unresolvedMeasurementEvidence": feedback.get("unresolved").cloned().unwrap_or_else(|| json!([])),
                "containerQueryRounds": container_fixed_point.rounds,
                "containerQueryFixedPoint": container_fixed_point.converged,
                "containerInlineSizes": container_fixed_point.proven_container_inline_sizes,
                "containerLayoutError": container_fixed_point.layout_error,
                "fixedPoint": fixed_point,
            }));
            if fixed_point || round == LAYOUT_BRIDGE_MAX_ROUNDS {
                converged = fixed_point;
                if !fixed_point {
                    stop_reason = Some("round-limit".to_owned());
                    limit_evidence = Some(replay_limit_evidence(
                        input_boxes.as_ref() != Some(&boxes),
                        &input_lookups,
                        &lookups,
                    ));
                }
                final_expanded = Some(publish(expanded)?);
                break;
            }
            drop(publish);
            let mut next_feedback = feedback;
            if compact_retry && compact_documents {
                next_feedback["compactFeedback"] = json!(true);
            }
            if let Some(request) = &read_time {
                next_feedback["readTime"] = request.clone();
            }
            if !rectangle_paths.is_empty() {
                next_feedback["rectanglePaths"] = json!(rectangle_paths);
            }
            if !moved_metrics.is_empty() {
                next_feedback["movedMetrics"] = json!(moved_metrics);
            }
            if !moved_intersections.is_empty() {
                next_feedback["movedIntersections"] = json!(moved_intersections);
            }
            if !probe_paths.is_empty() {
                next_feedback["probeTexts"] = json!(probe_texts);
                next_feedback["probePaths"] = json!(probe_paths);
            }
            next_feedback["round"] = json!(round);
            next_feedback["lookups"] = lookups.clone();
            let bytes = serde_json::to_vec(&next_feedback)
                .map_err(|error| failure(3, &error.to_string()))?;
            fs::write(&feedback_path, bytes).map_err(|error| failure(3, &error.to_string()))?;
            input_boxes = Some(boxes);
            input_lookups = lookups;
            input_round = round;
            let mut reply_paths = rectangle_paths.clone();
            reply_paths.extend(width_paths);
            let mut measure = |snapshot: &Value| {
                // Recheck authorization even for an identical cached frame.
                routes.resolve(snapshot)?;
                let document = serde_json::to_vec(snapshot).ok()?;
                let compact = document.len() <= 524_288;
                let key: [u8; 32] = Sha256::digest(document).into();
                let rectangle = snapshot["rectangle"] == true;
                if rectangle {
                    if let Some(entry) = rectangle_cache.get(&key) {
                        return entry.clone();
                    }
                    let limit = rectangle_frame_limit(compact_retry, compact_documents, compact);
                    if rectangle_cache.len() >= limit {
                        return None;
                    }
                    compact_documents &= compact;
                } else if let Some((previous, boxes)) = &last_delivery
                    && *previous == key
                {
                    return Some(boxes.clone());
                }
                let mut reply = snapshot_boxes(
                    snapshot,
                    &active_context,
                    model,
                    &routes,
                    &mut fonts,
                    &execution_expand_options,
                    None,
                );
                if rectangle {
                    if snapshot.get("probeTexts").is_none() {
                        reply = reply.and_then(|boxes| rectangle_reply(boxes, &reply_paths));
                    }
                    rectangle_cache.insert(key, reply.clone());
                } else if let Some(boxes) = &reply {
                    last_delivery = Some((key, boxes.clone()));
                }
                reply
            };
            // A sampling pass needs the pipe only if independent live
            // rectangles can also change the execution sequence.
            let sampling = read_time.as_ref().is_some_and(|r| r.get("box").is_none());
            match execute_probe_detailed(
                &active_context,
                model,
                component,
                Some(feedback_path.clone()),
                input_provenance,
                if sampling && rectangle_paths.is_empty() {
                    None
                } else {
                    Some(&mut measure)
                },
            ) {
                Ok((next_output, next_model)) => {
                    collect_execution_dependency_files(&next_output, &mut execution_dependencies);
                    fonts.set_runtime_fonts(runtime_fonts::blobs(&next_output));
                    execution_output = next_output;
                    executed_model = next_model;
                }
                Err(probe_failure) => {
                    if let Some(output) = probe_failure.output.as_ref() {
                        write_execution_report_augmented(
                            options.report_path.as_deref(),
                            output,
                            observed_redirect_report,
                        )?;
                    }
                    return Ok(ExecutionPreparation {
                        dependencies: Default::default(),
                        model: Cow::Borrowed(model),
                        evidence: probe_failure.evidence,
                        failure: Some(probe_failure.reason),
                        expanded: None,
                        runtime_fonts: Default::default(),
                    });
                }
            }
        }
        if let Some(selection_error) = execution_output
            .pointer("/timeStates/selectionError")
            .and_then(Value::as_str)
        {
            write_execution_report_augmented(
                options.report_path.as_deref(),
                &execution_output,
                observed_redirect_report,
            )?;
            return Ok(ExecutionPreparation {
                dependencies: Default::default(),
                model: Cow::Borrowed(model),
                evidence: execution_output.get("timeStates").cloned(),
                failure: Some(format!(
                    "execution-time-state-unavailable: {selection_error}"
                )),
                expanded: None,
                runtime_fonts: Default::default(),
            });
        }
        if !bootstrap_sites.is_empty()
            && (!live_rectangles_confirmed(&execution_output, &bootstrap_sites)
                || (!bootstrap_sizes.is_empty()
                    && live_size_reads(&execution_output).as_ref() != Some(&bootstrap_sizes)))
        {
            write_execution_report_augmented(
                options.report_path.as_deref(),
                &execution_output,
                observed_redirect_report,
            )?;
            return Ok(fallback(
                "execution-proof-missing: live rectangle retry could not be confirmed".into(),
            ));
        }
        attach_canvas_layout_evidence(
            &mut execution_output,
            final_expanded.as_mut(),
            &final_canvas_sizes,
        );
        if non_finite_layout_answers(&execution_output).is_some()
            && let Some(expanded) = final_expanded.as_mut()
        {
            for component in &mut expanded.model.components {
                preview_grid_slots(&mut component.root, &mut expanded.model.diagnostics);
            }
        }
        let measurer = if rounds
            .iter()
            .any(|round| round["fontAdvances"]["archivedRuns"].as_u64().unwrap_or(0) > 0)
        {
            "dui-layout archived font advances with deterministic fallback"
        } else {
            "dui-layout deterministic text measurer"
        };
        let mut bridge = json!({
            "measurer": measurer,
            "maxRounds": LAYOUT_BRIDGE_MAX_ROUNDS,
            "converged": converged,
            "stopReason": stop_reason,
            "rounds": rounds,
        });
        if !bootstrap_sites.is_empty() {
            bridge["recoveredRectangleSites"] = json!(bootstrap_sites.len());
            if !bootstrap_sizes.is_empty() {
                bridge["recoveredSizeReads"] = json!(bootstrap_sizes.len());
            }
        }
        if let Some(evidence) = limit_evidence {
            bridge["limitEvidence"] = evidence;
        }
        execution_output["layoutBridge"] = bridge.clone();
        if let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("layoutBridge".into(), bridge);
        }
    }
    if let Some(rounds) = runtime_resource_rounds
        && let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
    {
        metrics
            .entry("runtimeResourceRounds".to_owned())
            .or_insert(rounds);
    }
    if let Some(shell) = shell_discovery.as_ref() {
        execution_output["shellDiscovery"] = shell.report.clone();
        if let Some(metrics) = execution_output
            .get_mut("metrics")
            .and_then(Value::as_object_mut)
        {
            metrics.insert("shellDiscovery".into(), shell.report.clone());
        }
    }
    if let Some(report) = observed_redirect_report {
        attach_observed_redirect_report(&mut execution_output, report);
    }
    report_observed_gate_states(
        &active_context,
        model,
        component,
        inputs,
        options.language.as_deref(),
        &mut execution_output,
    );

    let Some((mut dependencies, summary)) = context.build.verified() else {
        return Ok(changed_build());
    };
    execution_output["metrics"]["buildEvidence"] = summary;
    if executed_cache.is_some() || options.source_edit_ns != 0 {
        let after =
            hash_execution_dependencies(&active_context.artifact_root, &execution_dependencies);
        if options.source_edit_ns != 0
            && !build_after_edit(options.source_edit_ns, dependencies.keys())
            && !after
                .as_ref()
                .is_some_and(|deps| build_after_edit(options.source_edit_ns, deps.keys()))
        {
            return Ok(stale_build());
        }
        if let (Some(before), Some(mut after)) = (before, after) {
            if !stable_dependencies(&before, &after, start_ns) {
                return Ok(fallback(
                    "execution-input-missing: built artifacts changed during execution".into(),
                ));
            }
            if context.server_html_tempdir.is_none()
                && let (Some((key, path)), Some(expanded)) =
                    (executed_cache.as_ref(), final_expanded.as_ref())
            {
                if dependencies
                    .iter()
                    .any(|(k, v)| after.get(k).is_some_and(|d| d != v))
                {
                    return Ok(changed_build());
                }
                after.extend(dependencies.clone());
                write_executed_cache(path, key, expanded, &execution_output, &after);
            }
        }
    }
    write_execution_report_augmented(
        options.report_path.as_deref(),
        &execution_output,
        observed_redirect_report,
    )?;
    // Server HTML is transient. Validate it while alive, but never keep
    // a dependency on a temporary file that disappears before the first poll.
    if context.server_html_tempdir.is_some()
        && let Ok(path) = context.html.canonicalize()
        && let Some(path) = path.to_str()
    {
        dependencies.remove(path);
    }
    dependencies.extend(context.build.pinned.clone());
    Ok(ExecutionPreparation {
        dependencies,
        model: Cow::Owned(executed_model),
        evidence: execution_output.get("metrics").cloned(),
        failure: None,
        expanded: final_expanded.map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
        runtime_fonts: runtime_fonts::blobs(&execution_output),
    })
}
