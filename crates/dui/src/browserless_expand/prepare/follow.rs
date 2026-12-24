//! Owns the document of a running local server that stays open: each change the server sends is
//! applied by the page itself, and the settled document becomes the next prepared expansion.

use super::{
    super::{
        probe::{converted_output, execution_job},
        request::{ExecutionPreparation, PrepareModelRequest},
        runtime_fonts,
    },
    BridgeStop, ExecutedRun, LayoutBridge, PreparedExpansion, document_files, execute_first,
    plan_execution,
    stop::Stop,
};
use dui_core::source_model::SourceModel;
use dui_ports::{FollowEnd, FollowStep, Renderer as _};
use serde_json::{Value, json};
use std::{borrow::Cow, time::Instant};

/// Calls `take` with every settled state of the served document until it answers false.
pub fn follow_model(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    take: &mut dyn FnMut(ExecutionPreparation<'_>, Value) -> bool,
) -> Result<FollowEnd, String> {
    let plan = plan_execution(model, request).map_err(reason_of)?;
    // The first run answers the page's own requests: remote styles, fonts and mocked data.
    let (active, _, _, recovered) =
        execute_first(model, request, &plan).map_err(|failure| failure.reason)?;
    let options = request
        .expand_options
        .ok_or("a followed document needs a viewport")?;
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    renderer
        .follow_browserless(&execution_job(&active, None), &mut |step| {
            let result = match step {
                FollowStep::Settled(result) => result,
                FollowStep::Broken { reason } => {
                    return take(failed(model, reason, None), Value::Null);
                }
            };
            let received = Instant::now();
            let metrics = result.output["metrics"]["follow"].clone();
            let converted = converted_output(
                &active,
                model,
                request.component,
                result.output,
                plan.input_provenance,
            );
            let (output, executed) = match converted {
                Ok(converted) => converted,
                Err(failure) => {
                    return take(
                        failed(model, failure.reason, failure.evidence),
                        json!({ "worker": metrics }),
                    );
                }
            };
            let converted_ms = received.elapsed().as_secs_f64() * 1000.0;
            let mut run = ExecutedRun::new(output, executed, document_files(&active));
            let settled = LayoutBridge::new(model, request, &plan, &active, options, &recovered)
                .without_replay()
                .settle(&mut run, &recovered);
            let times = json!({
                "worker": metrics,
                "convertMs": converted_ms,
                "expandMs": received.elapsed().as_secs_f64() * 1000.0 - converted_ms,
                "layoutAgrees": run.output["layoutBridge"]["converged"],
            });
            let expanded = match settled {
                Ok(expanded) => expanded,
                Err(stop) => return take(failed(model, bridge_reason(stop), None), times),
            };
            take(
                ExecutionPreparation {
                    dependencies: Default::default(),
                    evidence: run.output.get("metrics").cloned(),
                    failure: None,
                    expanded: expanded
                        .map(|expanded| PreparedExpansion::Expanded(Box::new(expanded))),
                    runtime_fonts: runtime_fonts::blobs(&run.output),
                    model: Cow::Owned(run.model),
                },
                times,
            )
        })
        .map_err(|error| error.to_string())
}

fn failed(
    model: &SourceModel,
    reason: String,
    evidence: Option<Value>,
) -> ExecutionPreparation<'_> {
    ExecutionPreparation {
        dependencies: Default::default(),
        model: Cow::Borrowed(model),
        evidence,
        failure: Some(reason),
        expanded: None,
        runtime_fonts: Default::default(),
    }
}

fn reason_of(stop: Stop) -> String {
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
