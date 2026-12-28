//! Run the bounded explorer against the same worker as an explicit expansion.
mod report;
pub(super) mod restore;
mod revision;

use super::{ExpandArguments, PrepareModelRequest, browserless_expand, read_inputs, source_inputs};
use crate::{
    browserless_expand::ExecutionPreparation,
    ports::{Reply, failure},
};
use dui_app::explorer::{self, Attempt, Limits};
use dui_core::{
    source_model::{ExecutionDeterminismEvidence, SourceModel},
    state_machine::recorded::{Action, Trace},
};
use dui_render_browserless::budget::resource_limit_of;
use revision::Revision;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const BUDGET: Duration = Duration::from_secs(30);

/// The initial document and final recheck are host reads, outside the
/// worker's own resource limits. All final reads share one deadline.
pub(super) fn server_limits(timeout_ms: Option<u64>) -> crate::loopback::Limits {
    crate::loopback::Limits {
        deadline: Instant::now()
            + Duration::from_millis(timeout_ms.unwrap_or(10_000).clamp(1, 30_000)),
        max_bytes: 32 * 1024 * 1024,
    }
}

pub(super) fn run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
) -> Reply {
    let mut limits = Limits::default();
    if let Some(value) = args.runs {
        limits.runs = value;
    }
    if let Some(value) = args.depth {
        limits.depth = value;
    }
    limits.validate().map_err(|s| failure(2, s))?;
    let started = Instant::now();
    let deadline = started + BUDGET;
    // A single cancellation signal covers all rounds, measurements and repeats.
    let cancel = Arc::new(AtomicBool::new(false));
    let signal = cancel.clone();
    std::thread::scope(|scope| {
        let (done, waiting) = mpsc::channel::<()>();
        scope.spawn(move || {
            if matches!(
                waiting.recv_timeout(deadline.saturating_duration_since(Instant::now())),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                signal.store(true, Ordering::Release);
            }
        });
        let mut options = request.options.clone();
        options.cancellation = Some(cancel);
        let result = search(
            model,
            &PrepareModelRequest {
                options: &options,
                ..*request
            },
            args,
            limits,
            started,
        );
        drop(done);
        result
    })
}

fn repeated(run: &ExecutionPreparation<'_>) -> bool {
    run.failure.is_none()
        && run
            .evidence
            .as_ref()
            .and_then(|m| m.pointer("/secondRun/same"))
            == Some(&Value::Bool(true))
}

fn observed(run: &ExecutionPreparation<'_>) -> Option<(Trace, ExecutionDeterminismEvidence)> {
    let document = run.model.executed_document.as_ref()?;
    let mut clock = document.determinism.clone()?;
    if !clock.unseeded.is_empty() {
        return None;
    }
    // Usage counts belong to one path. Only compare the fixed input settings.
    clock.clock_reads = 0;
    clock.random_reads = 0;
    let pages = Vec::deserialize(run.evidence.as_ref()?.get("replayPages")?).ok()?;
    Some((
        Trace {
            replay: document.replay.clone(),
            pages,
        },
        clock,
    ))
}

#[derive(Default)]
struct Metrics {
    peak_rss: u64,
    worker_ms: f64,
}

impl Metrics {
    fn record(&mut self, run: &ExecutionPreparation<'_>) {
        if let Some(m) = &run.evidence {
            self.peak_rss = self
                .peak_rss
                .max(m["maxRssBytes"].as_u64().unwrap_or_default());
            self.worker_ms += m["wallMs"].as_f64().unwrap_or_default();
        }
    }
}

fn search(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    limits: Limits,
    started: Instant,
) -> Reply {
    let out = args.out.ok_or_else(|| failure(2, "missing graph output"))?;
    let mut revision = Revision::open(request).map_err(|s| failure(3, s))?;
    let mut metrics = Metrics::default();
    let worker_ms = request.options.timeout_ms.unwrap_or(10_000).max(1);
    let execute = |suffix: Vec<Action>, left: Duration| {
        let mut options = request.options.clone();
        options.keep_model = true;
        options.exploration = Some(suffix);
        options.timeout_ms = Some(worker_ms.min(left.as_millis() as u64).max(1));
        browserless_expand::prepare_model(
            model,
            &PrepareModelRequest {
                options: &options,
                ..*request
            },
        )
    };
    let first = execute(vec![], BUDGET.saturating_sub(started.elapsed()))?;
    if let Some(reason) = &first.failure {
        return Err(failure(3, reason));
    }
    let (seed, clock) = observed(&first).filter(|_| repeated(&first)).ok_or_else(|| failure(3,
        "exploration requires a reproducible starting page with a controlled clock and randomness"))?;
    metrics.record(&first);
    let consumed = revision
        .include(first.dependencies, first.served.inputs)
        .map_err(|s| failure(3, s))?;
    let prefix = seed.steps().len();
    let exploration = explorer::explore(
        (seed, consumed),
        limits,
        || Ok(BUDGET.saturating_sub(started.elapsed())),
        |parent, action, left| {
            revision.verify()?;
            let mut suffix: Vec<_> = parent.steps()[prefix..].iter().map(Action::from).collect();
            suffix.push(action.clone());
            // A worker's CPU allowance can expire just ahead of the search
            // timer when it has been shortened to the last few milliseconds.
            let failed = |reason: Option<&str>| {
                if started.elapsed() >= BUDGET
                    || (left < Duration::from_millis(worker_ms)
                        && matches!(
                            reason.and_then(resource_limit_of),
                            Some("cpu-time" | "wall-clock")
                        ))
                {
                    Attempt::TimeLimit
                } else {
                    Attempt::Failed
                }
            };
            let mut next = match execute(suffix, left) {
                Ok(run) => run,
                Err((_, error)) => return Ok(failed(error["reason"].as_str())),
            };
            metrics.record(&next);
            let consumed = revision.include(
                std::mem::take(&mut next.dependencies),
                std::mem::take(&mut next.served.inputs),
            )?;
            let result = if let Some(reason) = &next.failure {
                failed(Some(reason))
            } else if let Some((trace, settings)) = observed(&next)
                && settings == clock
                && repeated(&next)
            {
                Attempt::Observed(trace, consumed)
            } else if started.elapsed() >= BUDGET {
                Attempt::TimeLimit
            } else {
                Attempt::Unverified
            };
            Ok(result)
        },
    )
    .map_err(|s| failure(3, s))?;
    let graph = report::graph(model, request, &clock, &revision.id(), &exploration, limits)
        .map_err(|s| failure(3, s))?;
    publish(&revision, request, args, out, &graph)?;
    Ok(json!({
        "status":"ok", "output":out, "component": request.component,
        "exploration": {
            "attempts": exploration.attempts, "repeatedPaths": exploration.runs.len(),
            "plannedSteps": exploration.steps, "traceBytes": exploration.trace_bytes,
            "edges":graph["transitions"].as_array().map(Vec::len),
            "unvisited":exploration.unvisited.len(), "failed":exploration.failed.len(),
            "elapsedMs":started.elapsed().as_millis(), "workerMs":metrics.worker_ms,
            "maxWorkerRssBytes":metrics.peak_rss,
        }
    }))
}

fn publish(
    revision: &Revision,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    out: &Path,
    document: &impl serde::Serialize,
) -> Result<(), crate::cli::options::Failure> {
    let archived = request
        .model_path
        .with_file_name(source_inputs::ARCHIVE_FILE);
    revision
        .publish(out, document, args.inputs.unwrap_or(&archived), || {
            read_inputs(args.inputs, request.model_path).is_ok_and(|fresh| {
                source_inputs::with_generated_state(fresh, request.state).as_ref() == request.inputs
            })
        })
        .map_err(|s| failure(3, s))
}
