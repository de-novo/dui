//! Run the bounded explorer against the same worker as an explicit expansion.
pub(super) mod refresh;
mod report;
pub(super) mod restore;
mod revision;
mod samples;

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
    cell::Cell,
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
    mut refresh: Option<&mut refresh::Session>,
) -> Reply {
    let mut limits = Limits::default();
    if let Some(value) = args.runs {
        limits.runs = value;
    }
    if let Some(value) = args.depth {
        limits.depth = value;
    }
    limits.validate().map_err(|s| failure(2, s))?;
    let revision = Revision::open(request).map_err(|s| failure(3, s))?;
    let start = match refresh.as_deref_mut() {
        Some(session) => session
            .start(request, &revision)
            .map_err(|s| failure(3, s))?,
        None => refresh::Start::Clean,
    };
    if matches!(start, refresh::Start::Unchanged) {
        return Ok(json!({"status":"unchanged"}));
    }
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
            Search {
                limits,
                started,
                revision,
                start,
                refresh,
            },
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

struct Search<'a> {
    limits: Limits,
    started: Instant,
    revision: Revision,
    start: refresh::Start,
    refresh: Option<&'a mut refresh::Session>,
}

fn search(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    search: Search<'_>,
) -> Reply {
    let Search {
        limits,
        started,
        mut revision,
        start,
        mut refresh,
    } = search;
    let out = args.out.ok_or_else(|| failure(2, "missing graph output"))?;
    let mut metrics = Metrics::default();
    let worker_ms = request.options.timeout_ms.unwrap_or(10_000).max(1);
    let follow = refresh.is_some();
    let samples = samples::Samples::read(request).map_err(|s| failure(2, s))?;
    let measure_targets = Arc::new(AtomicBool::new(true));
    // All runs of one search have the time of its first one, also when the server writes another
    // document each time. The result records one time, and a stored path runs at that.
    let time = Cell::new(match &start {
        refresh::Start::Refresh(_, clock) => Some(clock.fixed_now),
        refresh::Start::Clean | refresh::Start::Unchanged => {
            refresh.as_deref().and_then(refresh::Session::time)
        }
    });
    let execute =
        |revision: &Revision, suffix: Vec<Action>, sample: Option<usize>, left: Duration| {
            let supplied = samples.apply(request.inputs, sample)?;
            let mut options = request.options.clone();
            options.keep_model = true;
            options.exploration = Some(suffix);
            // A build has the same time in every run.
            if options.served {
                options.fixed_now = time.get();
            }
            options.measure_targets = Some(measure_targets.clone());
            options.timeout_ms = Some(worker_ms.min(left.as_millis() as u64).max(1));
            let run = || {
                browserless_expand::prepare_model(
                    model,
                    &PrepareModelRequest {
                        inputs: supplied.as_ref().or(request.inputs),
                        options: &options,
                        ..*request
                    },
                )
            };
            if follow && let Some(cancel) = &options.cancellation {
                return refresh::guarded(
                    cancel,
                    || revision.verify().is_ok() && inputs_current(args.inputs, request),
                    run,
                );
            }
            Ok(run())
        };
    let mut retained = None;
    let mut reused = 0usize;
    let mut remaining = (follow && samples.is_empty()).then_some(refresh::MAX_EVIDENCE);
    let (seed, consumed, clock) = if let refresh::Start::Refresh(mut saved, clock) = start {
        let root = saved
            .seed()
            .ok_or_else(|| failure(3, "missing verified starting path"))?;
        revision
            .retain(&root.provenance)
            .map_err(|s| failure(3, s))?;
        retained = Some(saved);
        reused += 1;
        (root.trace, root.provenance, clock)
    } else {
        let first = execute(
            &revision,
            vec![],
            None,
            BUDGET.saturating_sub(started.elapsed()),
        )
        .map_err(|s| failure(3, s))??;
        if let Some(reason) = &first.failure {
            return Err(failure(3, reason));
        }
        let (seed, clock) = observed(&first).filter(|_| repeated(&first)).ok_or_else(|| failure(3,
            "exploration requires a reproducible starting page with a controlled clock and randomness"))?;
        time.set(Some(clock.fixed_now));
        metrics.record(&first);
        let matched = samples.matches(&first).map_err(|s| failure(3, s))?;
        let mut consumed = revision
            .include(first.dependencies, first.served.inputs, first.cache_reads)
            .map_err(|s| failure(3, s))?;
        consumed.observed_variants = matched;
        (seed, consumed, clock)
    };
    let prefix = seed.steps().len();
    let exploration = explorer::explore_variants(
        (seed, consumed.bounded(&mut remaining)),
        limits,
        || Ok(BUDGET.saturating_sub(started.elapsed())),
        |proof| &proof.observed_variants,
        |source, action, sample, left| {
            let parent = &source.trace;
            revision.verify()?;
            if let Some(action) = action
                && let Some(path) = retained
                    .as_mut()
                    .and_then(|paths| paths.child(parent, action))
            {
                revision.retain(&path.provenance)?;
                reused += 1;
                return Ok(Attempt::Observed(
                    path.trace,
                    path.provenance.bounded(&mut remaining),
                ));
            }
            let mut suffix: Vec<_> = parent.steps()[prefix..].iter().map(Action::from).collect();
            suffix.extend(action.cloned());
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
            let mut next = match execute(&revision, suffix, sample.map(|s| s.index), left)? {
                Ok(run) => run,
                Err((_, error)) => return Ok(failed(error["reason"].as_str())),
            };
            metrics.record(&next);
            if let Some(reason) = &next.failure {
                let served = &next.served;
                let is_stale = revision.contradicts(&served.inputs)
                    || refresh.as_deref_mut().is_some_and(|session| {
                        session.is_new_change(&served.changed) || session.misses(&served.inputs)
                    })
                    || ((follow || request.options.served)
                        && browserless_expand::build_changed(reason));
                return if is_stale {
                    Err("exploration-stale: the build or server changed during replay")
                } else {
                    Ok(failed(Some(reason)))
                };
            }
            let mut consumed = revision.include(
                std::mem::take(&mut next.dependencies),
                std::mem::take(&mut next.served.inputs),
                std::mem::take(&mut next.cache_reads),
            )?;
            let result = if let Some((trace, settings)) = observed(&next)
                && settings == clock
                && repeated(&next)
            {
                consumed.observed_variants = samples.matches(&next)?;
                Attempt::Observed(trace, consumed.bounded(&mut remaining))
            } else if started.elapsed() >= BUDGET {
                Attempt::TimeLimit
            } else {
                Attempt::Unverified
            };
            Ok(result)
        },
    )
    .map_err(|s| failure(3, s))?;
    let skipped = &exploration.skipped_samples;
    if follow {
        let branches = exploration.failed.iter().chain(&exploration.unvisited);
        let mut reasons =
            (branches.map(|branch| branch.reason)).chain(skipped.iter().map(|s| s.reason));
        if reasons.any(|reason| reason == "time-limit") {
            return Err(failure(
                3,
                "exploration-incomplete: the search exceeded its deadline",
            ));
        }
        if !exploration.failed.is_empty() || skipped.iter().any(|sample| sample.attempted) {
            // Nothing proves which inputs a failed path has, so the next pass searches it again.
            remaining = None;
        }
    }
    let mut graph = report::graph(model, request, &clock, &revision.id(), &exploration, limits)
        .map_err(|s| failure(3, s))?;
    samples.report(&mut graph, &exploration);
    if let Some(session) = refresh.as_deref_mut()
        && session
            .duplicate(
                &graph,
                remaining.is_some(),
                time.get().filter(|_| request.options.served),
            )
            .map_err(|s| failure(3, s))?
    {
        return Ok(json!({"status":"unchanged"}));
    }
    publish(&revision, request, args, out, &graph)?;
    let mut summary = json!({
        "status":"ok", "output":out, "component": request.component,
        "exploration": {
            "attempts": exploration.attempts, "repeatedPaths": exploration.runs.len(),
            "plannedSteps": exploration.steps, "traceBytes": exploration.trace_bytes,
            "edges":graph["transitions"].as_array().map(Vec::len),
            "unvisited":exploration.unvisited.len(), "failed":exploration.failed.len(),
            "elapsedMs":started.elapsed().as_millis(), "workerMs":metrics.worker_ms,
            "maxWorkerRssBytes":metrics.peak_rss,
        }
    });
    if !samples.is_empty() {
        let summary = &mut summary["exploration"];
        summary["variantRuns"] = json!(
            exploration
                .runs
                .iter()
                .filter(|r| r.sample.is_some())
                .count()
        );
        summary["failed"] =
            json!(exploration.failed.len() + skipped.iter().filter(|s| s.attempted).count());
        summary["unvisited"] =
            json!(exploration.unvisited.len() + skipped.iter().filter(|s| !s.attempted).count());
    }
    if let Some(session) = refresh {
        session.note_published(&revision, !exploration.failed.is_empty());
        summary["refresh"] = json!({"reusedPaths":reused,"executedPaths":exploration.attempts-reused,"revision":graph["revision"]});
        if remaining.is_some() {
            session.remember(&graph, clock, exploration);
        }
    }
    Ok(summary)
}

fn inputs_current(inputs: Option<&Path>, request: &PrepareModelRequest<'_>) -> bool {
    read_inputs(inputs, request.model_path).is_ok_and(|fresh| {
        source_inputs::with_generated_state(fresh, request.state).as_ref() == request.inputs
    })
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
            inputs_current(args.inputs, request)
        })
        .map_err(|s| failure(3, s))
}
