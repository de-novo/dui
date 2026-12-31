//! Owns the inputs shared by every execution of one selected state.

use super::{
    build_evidence,
    prepare::StartingAnswers,
    routes::{
        RedirectExpectation, normalize_route_path, observed_routing_mode_from_output,
        route_from_url, url_with_route,
    },
    runtime_stylesheets::KnownStylesheets,
    selected_state::merge_objects,
};
use dui_core::source_model::{self as sm};
use serde_json::{Map, Value, json};
use std::{
    net::IpAddr,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone)]
pub(super) struct ProbeContext {
    pub(super) archive_navigation: bool,
    // Kept outside worker input. Every later layout/resource replay still
    // uses the accepted fixture, even though the redirect no longer occurs.
    pub(super) session_evidence: Option<Value>,
    pub(super) default_state: bool,
    pub(super) build: Arc<build_evidence::Evidence>,
    pub(super) artifact_root: PathBuf,
    pub(super) html: PathBuf,
    pub(super) module: Option<String>,
    pub(super) project_root: PathBuf,
    pub(super) app_root: PathBuf,
    pub(super) base_url: String,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) state: Value,
    pub(super) bootstrap_js: Option<PathBuf>,
    pub(super) static_document: bool,
    pub(super) static_document_module_scripts: bool,
    pub(super) route_shell: bool,
    pub(super) shell_classic_scripts: bool,
    pub(super) served: bool,
    pub(super) served_address: Option<IpAddr>,
    pub(super) time_zone: dui_ports::TimeZone,
    pub(super) fixed_now: Option<i64>,
    pub(super) timeout: Duration,
    pub(super) memory_cap_bytes: u64,
    pub(super) opened_with: Option<PathBuf>,
    pub(super) opening_watch: Option<dui_render_browserless::OpeningWatch>,
    pub(super) cancellation: Option<Arc<AtomicBool>>,
    pub(super) server_html_tempdir: Option<Arc<tempfile::TempDir>>,
    /// Provenance of the remote stylesheets and fonts read for this document (#935).
    pub(super) remote_records: Arc<[sm::RemoteResource]>,
    /// The initial declarative subset of `remote_records`, before runtime replay rounds.
    pub(super) initial_remote_records: Arc<[sm::RemoteResource]>,
    pub(super) font_inputs: Arc<[sm::RemoteResource]>,
    /// `url: reason` for each remote resource that could not be read.
    pub(super) remote_unavailable: Arc<[String]>,
    /// What the server worker reported, when a server entry rendered the document.
    pub(super) server_output: Option<Arc<Value>>,
    /// Set when the requested route is a declared redirect source (#915).
    pub(super) redirect: Option<RedirectExpectation>,
    /// The layout answers that its first execution starts with.
    pub(super) starting_answers: Option<Arc<StartingAnswers>>,
    /// Set for a document that stays open.
    pub(super) known_stylesheets: Option<Arc<KnownStylesheets>>,
    /// Set when the built server sends the request for the screen on to another one.
    pub(super) forwarded: Option<Forwarded>,
}

/// What was asked for before the server sent the request on to the address that is executed.
#[derive(Clone, Debug)]
pub(super) struct Forwarded {
    pub(super) asked_route: String,
    /// The component of the screen at the address that is executed.
    pub(super) component: String,
}

/// The time at which the clock of a run stood.
pub(super) fn clock_of(output: &Value) -> Option<i64> {
    output["determinism"]["fixedNow"].as_i64()
}

impl ProbeContext {
    /// The same, with the clock of the run that gave `output`. It is for runs that are only
    /// compared with that one. What is shown has the time of its own document.
    pub(super) fn at_the_time_of(&self, output: &Value) -> Self {
        let mut context = self.clone();
        // A build has the same time in every run.
        if self.served {
            context.fixed_now = clock_of(output);
        }
        context
    }

    /// Whether nobody wants the result any more.
    pub(super) fn is_cancelled(&self) -> bool {
        (self.cancellation.as_ref()).is_some_and(|flag| flag.load(Ordering::SeqCst))
    }

    pub(super) fn executed_files(&self) -> build_evidence::ExecutedFiles<'_> {
        build_evidence::ExecutedFiles {
            artifact_root: &self.artifact_root,
            html: &self.html,
            bootstrap_js: self.bootstrap_js.as_deref(),
        }
    }

    /// The component of the screen at the executed address, when `component` was asked for.
    pub(super) fn opened_component<'a>(&'a self, component: &'a str) -> &'a str {
        self.forwarded
            .as_ref()
            .map_or(component, |forwarded| &forwarded.component)
    }

    /// The route that was asked for.
    pub(super) fn asked_route(&self) -> Option<String> {
        self.forwarded
            .as_ref()
            .map(|forwarded| normalize_route_path(&forwarded.asked_route))
            .or_else(|| route_from_url(&self.base_url))
    }

    /// The URL the executed document must settle at: the request itself, or the declared
    /// redirect target in the request's routing form.
    pub(super) fn proof_url(&self) -> String {
        self.redirect
            .as_ref()
            .and_then(|redirect| url_with_route(&self.base_url, &redirect.target))
            .unwrap_or_else(|| self.base_url.clone())
    }
}

pub(super) struct ProbeFailure {
    pub(super) reason: String,
    pub(super) output: Option<Value>,
    pub(super) evidence: Option<Value>,
    pub(super) observed_routing_mode: Option<String>,
    pub(super) module_error: bool,
}

impl ProbeFailure {
    /// A failure without a usable executor output.
    pub(super) fn without_output(reason: String) -> Self {
        Self {
            reason,
            output: None,
            evidence: None,
            observed_routing_mode: None,
            module_error: false,
        }
    }

    /// A failure that keeps the output, and what it says about routing and the client module.
    pub(super) fn with_output(reason: String, output: Value, evidence: Option<Value>) -> Self {
        Self {
            reason,
            evidence,
            observed_routing_mode: observed_routing_mode_from_output(&output).map(str::to_owned),
            module_error: output
                .get("moduleError")
                .is_some_and(|value| !value.is_null()),
            output: Some(output),
        }
    }
}

pub(super) fn context_with_execution(
    context: &ProbeContext,
    material: &Map<String, Value>,
    selected: &str,
) -> ProbeContext {
    let mut next = context.clone();
    // The plan is unchanged but the trial supplies different controlled
    // inputs. Bind the case to this trial before entering the worker.
    if let Some(binding) = next.state.get_mut(super::action_replay::BINDING) {
        binding["initialState"] = json!(selected);
    }
    let environment = next.state["environment"]
        .as_object_mut()
        .expect("worker environment");
    for field in ["storage", "sessionStorage", "cookies", "resources"] {
        if let Some(values) = material.get(field).and_then(Value::as_object) {
            let target = environment
                .entry(field)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("worker environment object");
            merge_objects(target, values);
        }
    }
    next
}
