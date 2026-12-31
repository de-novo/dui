//! Owns resolving a request into the fixed inputs of its executions.

use super::{
    super::{
        artifacts::{path_in_project, project_app_root_near_model, project_snapshot},
        backend_requests::made_up_address,
        build_evidence, dialog,
        mapped_page::static_document_component,
        probe_context::ProbeContext,
        request::{ExecuteOptions, PrepareModelRequest},
        routes::{RedirectExpectation, execution_base_url, route_from_url},
        selected_state::{
            execution_overlay, selected_state_name, state_input_provenance, worker_state,
        },
        server_document::{ServerAnswer, ServerDocumentBudget, server_document_html},
    },
    built_document::{BuiltDocument, DocumentSearch},
    client_entry::{ClientEntry, EntryQuery, classic_scripts_in_document_order},
    route_document::{RouteChoice, RouteShell, apply_route_shell, choose_route},
    server_forward::plan_where_the_server_sends,
    stop::Stop,
    worker_settings::{
        add_document_resources, bind_document, bind_public_folder, select_environment,
    },
};
use crate::{
    remote_resources::{
        CacheReads, RemoteDocumentResources, read_cached_document, read_document_resources,
    },
    source_inputs::ASKS_FOR_SAMPLE,
};
use dui_core::source_model::{self as sm, SourceModel};
use serde_json::{Map, Value};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub(super) struct ExecutionPlan {
    pub(super) context: ProbeContext,
    pub(super) cache_reads: CacheReads,
    /// The caller's options with the route this plan selected.
    pub(super) options: ExecuteOptions,
    pub(super) selected_state: String,
    /// Whether the selected state names its own document URL.
    pub(super) state_url: bool,
    /// Whether dui filled a parameter of the address.
    pub(super) mock_route_input: bool,
    pub(super) input_provenance: &'static str,
    pub(super) color_scheme: sm::ColorScheme,
    pub(super) detect_hash_routing: bool,
    /// Whether a screen behind a login is shown with a sample session. A state that is named
    /// shows what the app itself does.
    pub(super) shows_sample_session: bool,
    pub(super) shell_report: Option<Value>,
}

impl ExecutionPlan {
    pub(super) fn requested_route(&self) -> Option<String> {
        route_from_url(&self.context.base_url)
    }

    /// The address as a mocked value, when dui filled a parameter of it.
    pub(super) fn made_up_address(&self) -> Option<Value> {
        let route = self.requested_route().filter(|_| self.mock_route_input)?;
        Some(made_up_address(&route))
    }
}

/// Why a screen has no plan of its own.
pub(super) enum Unplanned {
    Stopped(Stop),
    /// The built server sends the request on to this route.
    SentOn(String),
}

impl From<Stop> for Unplanned {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

pub(super) fn plan_execution(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
) -> Result<ExecutionPlan, Stop> {
    plan_screen(model, request).or_else(|unplanned| match unplanned {
        Unplanned::Stopped(stop) => Err(stop),
        Unplanned::SentOn(route)
            if request.options.archive_navigation && request.state.is_none() =>
        {
            plan_where_the_server_sends(model, request, route)
        }
        // One screen that is asked for alone, or in a named state, is meant at its own address.
        Unplanned::SentOn(route) => Err(Stop::fallback(format!(
            "execution-route-mismatch: the built server sends this address to {route}"
        ))),
    })
}

pub(super) fn plan_screen(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
) -> Result<ExecutionPlan, Unplanned> {
    let selected_state = executable_state(request.inputs, request.state)?;
    let routed = RoutedRequest::resolve(model, request)?;
    let mut opened = routed.open_document()?;
    let input = routed.worker_input(&mut opened)?;
    let shell_report = opened.document.shell_report.take();
    let context = routed.probe_context(&selected_state, opened, input.state, input.remote)?;
    // An explicit base URL or a declared routing mode is the caller's choice; only an
    // undeclared route may switch to hash routing after the executor observes it.
    let detect_hash_routing = !context.static_document
        && !routed.options.site_prefix
        && routed.options.base_url.is_none()
        && routed.execution.get("routingMode").is_none()
        && !context.base_url.contains("#/");
    let shows_sample_session = request.state.is_none()
        || routed.execution.get(ASKS_FOR_SAMPLE) == Some(&Value::Bool(true));
    Ok(ExecutionPlan {
        context,
        cache_reads: input.cache_reads,
        options: routed.options,
        selected_state,
        state_url: routed.state_url,
        mock_route_input: routed.mock_route_input,
        input_provenance: input.provenance,
        color_scheme: input.color_scheme,
        detect_hash_routing,
        shows_sample_session,
        shell_report,
    })
}

/// The name of the selected state, when that state can be executed at all.
fn executable_state(inputs: Option<&Value>, state: Option<&str>) -> Result<String, Stop> {
    let selected = match selected_state_name(inputs, state).or_else(|| state.map(str::to_owned)) {
        Some(selected) => selected,
        None if inputs.is_some() => {
            return Err(Stop::fallback(
                "execution-input-missing: no selectable sourceInputs state",
            ));
        }
        None => "default".to_owned(),
    };
    if inputs.map_or(selected != "default", |inputs| {
        !inputs["states"][&selected].is_object()
    }) {
        return Err(Stop::fallback(
            "execution-input-missing: invalid or missing selected state",
        ));
    }
    if selected.starts_with("mock:") && !mock_state_has_session(inputs, &selected) {
        return Err(Stop::fallback(
            "execution-unavailable: synthetic internal-state mocks use the labelled static fallback",
        ));
    }
    Ok(selected)
}

fn mock_state_has_session(inputs: Option<&Value>, state: &str) -> bool {
    inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
        .and_then(|states| states.get(state))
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
        })
}

/// The request once its route, execution overlay and base URL are known.
struct RoutedRequest<'r> {
    model: &'r SourceModel,
    request: &'r PrepareModelRequest<'r>,
    options: ExecuteOptions,
    snapshot: ProjectSnapshot,
    execution: Map<String, Value>,
    state_url: bool,
    redirect: Option<RedirectExpectation>,
    shell: RouteShell,
    base_url: String,
    mock_route_input: bool,
    timeout: Duration,
    memory_cap_bytes: u64,
}

struct ProjectSnapshot {
    project: PathBuf,
    path: PathBuf,
    hash: String,
    content: Value,
}

struct OpenedDocument {
    document: BuiltDocument,
    entry: ClientEntry,
    app_root: Option<PathBuf>,
    dialog: Option<Value>,
    server: Option<ServerDocument>,
}

/// The document a server entry rendered, in a directory that lives as long as its execution.
struct ServerDocument {
    directory: Arc<tempfile::TempDir>,
    html: PathBuf,
    output: Arc<Value>,
}

struct WorkerInput {
    state: Value,
    cache_reads: CacheReads,
    provenance: &'static str,
    color_scheme: sm::ColorScheme,
    remote: RemoteDocumentResources,
}

impl<'r> RoutedRequest<'r> {
    fn resolve(model: &'r SourceModel, request: &'r PrepareModelRequest<'r>) -> Result<Self, Stop> {
        let Some((project, path, hash, content)) = project_snapshot(request.model_path) else {
            return Err(Stop::fallback(
                "execution-input-missing: snapshot.json does not declare projectRoot",
            ));
        };
        let (_selected, _environment, mut execution) =
            execution_overlay(request.inputs, request.state);
        // An explicit base URL or a state URL already names the document to execute.
        let state_url = execution.get("url").is_some();
        let RouteChoice { route, redirect } =
            choose_route(model, request.component, request.options, state_url)?;
        let options = ExecuteOptions {
            route: if state_url {
                None
            } else {
                request.options.route.as_ref().and(route.clone())
            },
            ..request.options.clone()
        };
        let shell = apply_route_shell(&mut execution, route, archive_of(request), &options)?;
        let (base_url, mock_route_input) =
            execution_base_url(&options, &execution, model, request.component)
                .map_err(Stop::fallback)?;
        Ok(Self {
            model,
            request,
            snapshot: ProjectSnapshot {
                project,
                path,
                hash,
                content,
            },
            execution,
            state_url,
            redirect,
            shell,
            base_url,
            mock_route_input: mock_route_input || options.made_up_address,
            timeout: options.cpu_limit(),
            memory_cap_bytes: options
                .memory_mebibytes
                .unwrap_or(384)
                .clamp(64, 512)
                .saturating_mul(1024 * 1024),
            options,
        })
    }

    fn open_document(&self) -> Result<OpenedDocument, Unplanned> {
        let project = &self.snapshot.project;
        let component = self.request.component;
        let server = self.render_on_server()?;
        let server_html = server.as_ref().map(|server| server.html.clone());
        // An HTML map inside a repository names its own app root. Automatic discovery
        // must not pick a different workspace member's shell or scripts.
        let app_root = project_app_root_near_model(self.request.model_path, project);
        let dialog = dialog::binding(self.model, component);
        let automatic_document = (static_document_component(self.model, component)
            || dialog.is_some())
            && self.options.html.is_none()
            && self.options.artifact_root.is_none()
            && !self.execution.contains_key("html")
            && !self.execution.contains_key("artifactRoot")
            && server_html.is_none();
        let discovery_root = if automatic_document {
            app_root.as_deref().ok_or_else(|| {
                Stop::fallback("execution-input-missing: mapped app directory is unavailable or outside the project")
            })?
        } else {
            project
        };
        let document = DocumentSearch {
            project,
            archive: archive_of(self.request),
            execution: &self.execution,
            options: &self.options,
            base_url: &self.base_url,
        }
        .locate(
            discovery_root,
            server_html.or_else(|| self.shell.archived_document.clone()),
        )?;
        let entry = EntryQuery {
            model: self.model,
            component,
            project,
            app_root: app_root.as_deref(),
            document: &document,
            execution: &self.execution,
            options: &self.options,
            has_archived_document: self.shell.archived_document.is_some(),
            route_shell: self.shell.is_shell,
            redirected: self.redirect.is_some(),
        }
        .resolve(self.base_url.clone())?;
        Ok(OpenedDocument {
            document,
            entry,
            app_root,
            dialog,
            server,
        })
    }

    /// Whether the files of the build are all that answers on the address of the page. A build
    /// with a server of its own records what each route gets from it, and a running server is
    /// followed.
    fn serves_only_files(&self) -> bool {
        !self.options.served && !self.execution.contains_key("routeShells")
    }

    fn render_on_server(&self) -> Result<Option<ServerDocument>, Unplanned> {
        let Some((route, server)) = &self.shell.server else {
            return Ok(None);
        };
        let answer = server_document_html(
            &self.snapshot.project,
            route,
            server,
            self.request.inputs,
            self.request.state,
            ServerDocumentBudget {
                timeout: self.timeout,
                memory_cap_bytes: self.memory_cap_bytes,
                cancellation: self.options.cancellation.clone(),
            },
        )
        .map_err(Stop::fallback)?;
        match answer {
            ServerAnswer::SentOn(route) => Err(Unplanned::SentOn(route)),
            ServerAnswer::Document {
                directory,
                html,
                output,
            } => Ok(Some(ServerDocument {
                directory: Arc::new(directory),
                html,
                output: Arc::new(output),
            })),
        }
    }

    fn worker_input(&self, opened: &mut OpenedDocument) -> Result<WorkerInput, Stop> {
        let PrepareModelRequest {
            inputs,
            state: selected,
            expand_options,
            ..
        } = *self.request;
        let asset_prefix = self.options.asset_prefix.as_deref();
        let (state_name, mut state) = worker_state(inputs, selected);
        let static_files = self.serves_only_files() && opened.entry.static_scripts.is_none();
        bind_document(
            &mut state,
            &mut opened.entry,
            opened.dialog.take(),
            asset_prefix,
            static_files,
        )?;
        let app_root = opened.app_root.as_deref().filter(|_| self.options.served);
        bind_public_folder(&mut state, app_root);
        super::super::action_replay::bind_path(
            &mut state,
            state_name.as_deref().unwrap_or("default"),
            self.execution.get("replay"),
            self.options.exploration.as_deref(),
        )
        .map_err(|reason| Stop::fallback(format!("execution-input-missing: {reason}")))?;
        if self.options.exploration.is_some()
            && let Some(raw) = self.execution.get("schedule")
        {
            let schedule = crate::source_inputs::schedule::prepare(raw)
                .map_err(|reason| Stop::fallback(format!("execution-input-missing: {reason}")))?;
            state[super::super::action_replay::BINDING]["schedule"] = schedule;
        }
        if self.options.exploration.is_some()
            && let Some(raw) = self.execution.get("variants")
        {
            let samples = crate::source_inputs::variants::parse(Some(raw))
                .map_err(|reason| Stop::fallback(format!("execution-input-missing: {reason}")))?;
            let selectors = samples
                .iter()
                .map(crate::source_inputs::variants::Variant::selector)
                .collect::<Vec<_>>();
            state[super::super::action_replay::BINDING]["selectors"] = Value::Array(selectors);
        }
        let media = expand_options
            .and_then(|options| options.viewport)
            .map_or(self.options.media, |viewport| viewport.media);
        let color_scheme = media.prefers_color_scheme.unwrap_or(sm::ColorScheme::Light);
        select_environment(
            &mut state,
            &self.options,
            self.shell.archived_route.as_deref(),
            media,
            color_scheme,
        );
        let provenance = state_input_provenance(
            self.mock_route_input,
            inputs,
            selected,
            &self.execution,
            &state,
        );
        // Remote stylesheets the initial document loads are read here, in the shell, before the
        // confined executor runs (#935). Their bodies are executor input, so they are part of
        // the worker state and therefore of the executed-expansion cache key.
        let mut cache_reads = CacheReads::default();
        let remote = if asset_prefix.is_some() {
            RemoteDocumentResources::default()
        } else if self.options.exploration.is_some() {
            read_cached_document(
                &opened.document.html,
                &opened.document.artifact,
                &opened.entry.base_url,
                &mut cache_reads,
            )
        } else {
            read_document_resources(
                &opened.document.html,
                &opened.document.artifact,
                &opened.entry.base_url,
            )
        };
        add_document_resources(&mut state, &remote, self.options.language.as_deref());
        Ok(WorkerInput {
            state,
            cache_reads,
            provenance,
            color_scheme,
            remote,
        })
    }

    fn probe_context(
        &self,
        selected_state: &str,
        opened: OpenedDocument,
        worker_state: Value,
        remote: RemoteDocumentResources,
    ) -> Result<ProbeContext, Stop> {
        let OpenedDocument {
            document,
            entry,
            app_root,
            server,
            ..
        } = opened;
        let project = &self.snapshot.project;
        let Some(build) = build_evidence::Evidence::new(
            &self.snapshot.path,
            self.snapshot.hash.clone(),
            self.snapshot.content.get("buildProof"),
            self.model,
            project,
            &document.artifact,
            self.request.inputs,
        ) else {
            return Err(Stop::fallback(
                "execution-input-missing: build proof does not match model, inputs or artifacts",
            ));
        };
        let default_state = self
            .request
            .inputs
            .and_then(|inputs| inputs["defaultState"].as_str())
            .unwrap_or("default");
        Ok(ProbeContext {
            archive_navigation: self.options.archive_navigation && self.request.state.is_none(),
            session_evidence: None,
            default_state: default_state == selected_state,
            build,
            artifact_root: document.artifact,
            html: document.html,
            module: entry.module,
            project_root: project.clone(),
            app_root: app_root.unwrap_or_else(|| project.clone()),
            base_url: entry.base_url,
            width: self.request.width.unwrap_or(1440.0).round().max(1.0) as u32,
            height: self.request.height.unwrap_or(920.0).round().max(1.0) as u32,
            state: worker_state,
            bootstrap_js: self.options.bootstrap_js.clone().or_else(|| {
                self.execution
                    .get("bootstrapJs")
                    .and_then(Value::as_str)
                    .map(|path| path_in_project(project, path))
            }),
            static_document: entry.static_scripts.is_some(),
            static_document_module_scripts: entry
                .static_scripts
                .is_some_and(|scripts| scripts.modules > 0),
            route_shell: self.shell.is_shell,
            shell_classic_scripts: classic_scripts_in_document_order(&self.execution),
            served: self.options.served,
            served_address: self.options.served_address,
            served_fonts: Arc::clone(&self.options.served_fonts),
            time_zone: self.options.time_zone.clone(),
            timeout: self.timeout,
            memory_cap_bytes: self.memory_cap_bytes,
            opened_with: self.options.opened_with.clone(),
            opening_watch: None,
            cancellation: self.options.cancellation.clone(),
            server_output: server.as_ref().map(|server| server.output.clone()),
            server_html_tempdir: server.map(|server| server.directory),
            remote_records: remote.records.clone().into(),
            initial_remote_records: remote.records.into(),
            font_inputs: remote.font_inputs.into(),
            remote_unavailable: remote.unavailable.into(),
            redirect: self.redirect.clone(),
            starting_answers: None,
            known_stylesheets: None,
            forwarded: None,
        })
    }
}

fn archive_of<'a>(request: &PrepareModelRequest<'a>) -> &'a Path {
    request
        .model_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
}
