//! Owns the open document of a running local server. It is executed once; after that, each
//! change that the server sends is applied by the page itself, and every settled document becomes
//! the next prepared expansion.

use super::{
    super::{
        probe::{converted_output, execution_job},
        probe_context::{ProbeContext, ProbeFailure},
        request::{ExecutionPreparation, PrepareModelRequest},
        runtime_fonts,
    },
    BridgeStop, ExecutedRun, LayoutBridge, PreparedExpansion, document_files, execute_first,
    first_run::RecoveredReads,
    plan::{ExecutionPlan, plan_execution},
    stop::Stop,
};
use crate::served_inputs::{ServedFacts, ServedInputs};
use dui_core::source_model::SourceModel;
use dui_ports::{BrowserlessExecutionOutput, FollowEnd, FollowStep, Renderer as _};
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

/// What a served document came to.
pub enum ServedStep<'a> {
    /// A settled document, or why it has none, and how long its steps took.
    Settled(Box<ExecutionPreparation<'a>>, Value),
    /// The server said something that changed nothing in the document.
    Unchanged,
}

type Take<'t> = &'t mut dyn FnMut(ServedStep<'_>) -> bool;

/// Executes the served document and gives what it comes to, also every later state, until `take`
/// answers false.
pub fn served_model(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    take: Take<'_>,
) -> Result<FollowEnd, String> {
    let plan = plan_execution(model, request).map_err(reason_of)?;
    let started = Instant::now();
    // This run also answers the page's own requests: remote styles, fonts and mocked data.
    let (mut active, output, executed, recovered) = match execute_first(model, request, &plan) {
        Ok(first) => first,
        Err(failure) => {
            take(failed(model, failure));
            return Ok(FollowEnd::Closed);
        }
    };
    active.known_stylesheets = Some(Arc::default());
    let document = ServedDocument {
        model,
        request,
        plan: &plan,
        active: &active,
        recovered: &recovered,
        containers: &KnownContainers::default(),
    };
    let first = document_text(&output);
    let times = json!({ "loadMs": milliseconds(started) });
    if !take(document.settled(output, executed, times)) {
        return Ok(FollowEnd::Stopped);
    }
    let mut opened = Some(first);
    dui_render_browserless::BrowserlessRenderer::new()
        .follow_browserless(&execution_job(&active, None), &mut |step| match step {
            // The page that stays open begins as the one that was drawn already.
            FollowStep::Settled(result)
                if opened
                    .take()
                    .is_some_and(|first| first == document_text(&result.output)) =>
            {
                take(ServedStep::Unchanged)
            }
            FollowStep::Settled(result) => take(document.changed(result)),
            FollowStep::Unchanged => take(ServedStep::Unchanged),
            FollowStep::Broken { reason } => take(refused(model, reason, None, &Value::Null)),
        })
        .map_err(|error| error.to_string())
}

/// The sizes of the query containers in the last picture of a document.
pub(super) type KnownContainers = Mutex<BTreeMap<String, f64>>;

pub(super) struct ServedDocument<'a> {
    pub(super) model: &'a SourceModel,
    pub(super) request: &'a PrepareModelRequest<'a>,
    pub(super) plan: &'a ExecutionPlan,
    pub(super) active: &'a ProbeContext,
    pub(super) recovered: &'a RecoveredReads,
    pub(super) containers: &'a KnownContainers,
}

impl<'a> ServedDocument<'a> {
    fn changed(&self, result: BrowserlessExecutionOutput) -> ServedStep<'a> {
        let received = Instant::now();
        let worker = result.output["metrics"]["follow"].clone();
        let converted = converted_output(
            self.active,
            self.model,
            self.request.component,
            result.output,
            self.plan.input_provenance,
        );
        match converted {
            Ok((output, executed)) => self.settled(
                output,
                executed,
                json!({ "worker": worker, "convertMs": milliseconds(received) }),
            ),
            Err(failure) => failed(self.model, failure),
        }
    }

    /// Draws a settled document. What the server's own client shows over the page is a reason,
    /// not a picture.
    pub(super) fn settled(
        &self,
        output: Value,
        executed: SourceModel,
        mut times: Value,
    ) -> ServedStep<'a> {
        let served = ServedFacts::of(&output);
        if let Some(message) = &served.message {
            return refused(self.model, message.clone(), None, &output);
        }
        let started = Instant::now();
        let options = self.request.expand_options;
        let mut run = ExecutedRun::new(output, executed, document_files(self.active));
        let expanded = options.map(|options| {
            let mut known = self
                .containers
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let mut bridge = LayoutBridge::new(
                self.model,
                self.request,
                self.plan,
                self.active,
                options,
                self.recovered,
            )
            .without_replay()
            .starting_from(std::mem::take(&mut known));
            let expanded = bridge.settle(&mut run, self.recovered);
            *known = bridge.into_containers();
            expanded
        });
        times["expandMs"] = json!(milliseconds(started));
        times["layoutAgrees"] = run.output["layoutBridge"]["converged"].clone();
        let expanded = match expanded.transpose() {
            Ok(expanded) => expanded.flatten(),
            Err(stop) => return refused(self.model, bridge_reason(stop), None, &run.output),
        };
        let preparation = ExecutionPreparation {
            dependencies: Default::default(),
            evidence: run.output.get("metrics").cloned(),
            failure: None,
            expanded: expanded.map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
            runtime_fonts: runtime_fonts::blobs(&run.output),
            model: Cow::Owned(run.model),
            served,
        };
        ServedStep::Settled(Box::new(preparation), times)
    }
}

pub(super) fn milliseconds(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// What decides whether two executions of a document came to the same picture.
fn document_text(output: &Value) -> (Value, ServedInputs) {
    (output["html"].clone(), ServedFacts::of(output).inputs)
}

/// The step of an execution that gave no document.
pub(super) fn failed<'a>(model: &'a SourceModel, failure: ProbeFailure) -> ServedStep<'a> {
    let output = failure.output.unwrap_or_default();
    refused(model, failure.reason, failure.evidence, &output)
}

fn refused<'a>(
    model: &'a SourceModel,
    reason: String,
    evidence: Option<Value>,
    output: &Value,
) -> ServedStep<'a> {
    let preparation = ExecutionPreparation {
        dependencies: Default::default(),
        model: Cow::Borrowed(model),
        evidence,
        failure: Some(reason),
        expanded: None,
        runtime_fonts: Default::default(),
        served: ServedFacts::of(output),
    };
    ServedStep::Settled(Box::new(preparation), Value::Null)
}

pub(super) fn reason_of(stop: Stop) -> String {
    match stop {
        Stop::Fallback { reason, .. } => reason,
        Stop::Failure((_, error)) => error["reason"].as_str().unwrap_or("failed").to_owned(),
    }
}

fn bridge_reason(stop: BridgeStop) -> String {
    match stop {
        BridgeStop::Probe(failure) => failure.reason,
        BridgeStop::Unproven { reason, .. } => reason,
        BridgeStop::Failure((_, error)) => error["reason"].as_str().unwrap_or("failed").to_owned(),
    }
}
