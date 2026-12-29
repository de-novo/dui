//! Reconstruct just the chosen sequence. The graph supplies references, never
//! live state, samples, credentials or a tree that could replace execution.
mod archive;
mod source;
use super::{
    ExecutionPreparation, ExpandArguments, PrepareModelRequest, Revision, browserless_expand,
    observed, publish, repeated, report, revision::Proof, samples::Samples,
};
use crate::{
    browserless_expand::ExecuteOptions,
    cli::expand::{ExecutionOutcome, ExpansionOutput, expand_statically},
    ports::{Reply, failure},
};
use dui_core::{
    source_model::SourceModel,
    state_machine::{
        recorded::{Action, Trace},
        viewer::{GraphView, VisitKey, VisitResult},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

const MAX_GRAPH_BYTES: u64 = 64 * 1024 * 1024;
const MISMATCH: &str = "replay-mismatch: the selected path no longer matches the model, inputs, environment or observed build";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Graph {
    schema_version: u32,
    component: String,
    source_model_sha256: String,
    inputs_sha256: String,
    environment: Value,
    replays: Vec<PathRecord>,
    #[serde(default)]
    variants: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathRecord {
    id: String,
    variant: Option<usize>,
    forked_at: Option<Fork>,
    verification: String,
    explicit_steps: usize,
    artifacts_sha256: String,
    trace: Trace,
}

#[derive(Deserialize)]
struct Fork {
    replay: String,
    visit: usize,
}

impl Graph {
    /// Check both kinds of history before restoring a sample. A new sample
    /// starts with the same inputs as its control except for the selected
    /// declaration. A later action continues its parent's exact prefix.
    fn check_variant_links(&self) -> Result<(), &'static str> {
        let invalid = "invalid replay variant history";
        if self.variants.is_empty() && self.replays.iter().all(|r| r.variant.is_none()) {
            return Ok(());
        }
        for (index, record) in self.replays.iter().enumerate() {
            record.trace.validate()?;
            if record.verification != "matched" {
                return Err(invalid);
            }
            let previous = &self.replays[..index];
            if let Some(fork) = &record.forked_at {
                let parent = previous
                    .iter()
                    .find(|r| r.id == fork.replay)
                    .ok_or(invalid)?;
                let last = record.trace.steps().last().ok_or(invalid)?;
                if parent.variant != record.variant
                    || parent.trace.pages.len().checked_sub(1) != Some(fork.visit)
                    || !record.trace.extends(&parent.trace, &Action::from(last))
                {
                    return Err(invalid);
                }
            } else if let Some(slot) = record.variant {
                let row = self.variants.get(slot).ok_or(invalid)?;
                let control = previous
                    .iter()
                    .find(|r| row["observedIn"] == r.id && r.variant.is_none())
                    .ok_or(invalid)?;
                if row["status"] != "matched"
                    || row["replay"] != record.id
                    || !dui_app::explorer::same_sample_plan(&control.trace, &record.trace)
                {
                    return Err(invalid);
                }
            } else if index != 0 {
                return Err(invalid);
            }
        }
        for (slot, row) in self.variants.iter().enumerate() {
            if row["status"] == "matched"
                && !self.replays.iter().any(|r| {
                    row["replay"] == r.id && r.forked_at.is_none() && r.variant == Some(slot)
                })
            {
                return Err(invalid);
            }
        }
        Ok(())
    }
}

struct CheckedGraph {
    graph: Graph,
    view: Option<GraphView>,
}

fn read(
    path: &Path,
    request: &PrepareModelRequest<'_>,
    revision: &mut Revision,
    model: &SourceModel,
    selection: Option<&VisitKey>,
) -> Result<CheckedGraph, &'static str> {
    let invalid = "invalid replay graph or path ID";
    let path = path
        .canonicalize()
        .map_err(|_| "could not open replay graph")?;
    let file = fs::File::open(&path).map_err(|_| "could not open replay graph")?;
    if !file.metadata().map_err(|_| invalid)?.is_file() {
        return Err(invalid);
    }
    let mut bytes = Vec::new();
    file.take(MAX_GRAPH_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid)?;
    if bytes.len() as u64 > MAX_GRAPH_BYTES {
        return Err("replay graph exceeds 64 MiB");
    }
    let (graph, view): (Graph, _) = if let Some(key) = selection {
        let document: Value = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
        let view = GraphView::from_graph(&document)?;
        view.visit(key)?;
        if view.candidates
            != dui_core::state_machine::source::candidates(&model.components, request.component)
        {
            return Err(MISMATCH);
        }
        (
            serde_json::from_value(document).map_err(|_| invalid)?,
            Some(view),
        )
    } else {
        (serde_json::from_slice(&bytes).map_err(|_| invalid)?, None)
    };
    revision.pin_graph(&path, &bytes)?;
    if graph.schema_version != 1
        || graph.replays.len() > dui_app::explorer::MAX_RUNS
        || graph
            .replays
            .iter()
            .enumerate()
            .any(|(i, r)| r.id != format!("r{i}"))
    {
        return Err(invalid);
    }
    if graph.component != request.component
        || Some(graph.source_model_sha256.as_str()) != request.model_sha256
        || graph.inputs_sha256 != report::input_digest(request)?
    {
        return Err(MISMATCH);
    }
    let samples = super::samples::Samples::read(request)?;
    samples.validate(&graph.variants)?;
    graph.check_variant_links()?;
    Ok(CheckedGraph { graph, view })
}

fn check_plan(record: &PathRecord, request: &PrepareModelRequest<'_>) -> Result<(), &'static str> {
    let invalid = "invalid replay graph or path ID";
    if record.verification != "matched" || record.explicit_steps > record.trace.steps().len() {
        return Err(invalid);
    }
    record.trace.validate()?;
    let selected = browserless_expand::selected_state_name(request.inputs, request.state)
        .and_then(|name| browserless_expand::layered_values(request.inputs?, &name));
    let plan = selected
        .as_ref()
        .and_then(|state| {
            state
                .get("execution")?
                .get("replay")?
                .get("steps")?
                .as_array()
        })
        .map_or(&[][..], Vec::as_slice);
    if plan.len() != record.explicit_steps
        || record.trace.steps()[..record.explicit_steps]
            .iter()
            .zip(plan)
            .any(|(observed, requested)| {
                requested["targetId"] != observed.target_id
                    || requested["kind"] != json!(observed.kind)
                    || requested["sampleId"] != json!(observed.sample_id)
            })
    {
        return Err(MISMATCH);
    }
    Ok(())
}

pub(in crate::cli::expand) fn run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    path: &Path,
    id: &str,
) -> Reply {
    let selection = args
        .replay_revision
        .zip(args.replay_visit)
        .map(|(revision, visit)| VisitKey {
            revision: revision.into(),
            replay: id.into(),
            visit,
        });
    execute(model, request, args, path, id, selection.as_ref()).map_err(|(code, mut response)| {
        if let Some(selection) = selection {
            let reason = response["reason"]
                .as_str()
                .unwrap_or("replay failed")
                .into();
            response["visitResult"] = json!(VisitResult::Failed { selection, reason });
        }
        (code, response)
    })
}

/// Truncate only the private copy of the selected action plan. Both the
/// selected state and its default layer can contribute a plan.
fn shorten(inputs: &mut Value, explicit: usize) -> Result<(), &'static str> {
    for state in inputs["states"]
        .as_object_mut()
        .ok_or(MISMATCH)?
        .values_mut()
    {
        if let Some(values) = state.get_mut("execution").and_then(Value::as_object_mut)
            && let Some(plan) = values.get_mut("replay")
        {
            if explicit == 0 {
                values.remove("replay");
            } else {
                plan["steps"]
                    .as_array_mut()
                    .ok_or(MISMATCH)?
                    .truncate(explicit);
            }
        }
    }
    Ok(())
}

type Verified<'a> = Result<(ExecutionPreparation<'a>, Proof), (u8, Value)>;
fn verify<'a>(
    model: &'a SourceModel,
    request: &PrepareModelRequest<'_>,
    revision: &mut Revision,
    record: &PathRecord,
    environment: &Value,
    samples: &Samples,
    prefix: Option<&Trace>,
) -> Verified<'a> {
    let expected = prefix.unwrap_or(&record.trace);
    let mut supplied = samples
        .apply(request.inputs, record.variant)
        .map_err(|s| failure(2, s))?;
    let explicit = expected.steps().len().min(record.explicit_steps);
    if explicit < record.explicit_steps {
        let inputs = match supplied.as_mut() {
            Some(values) => values,
            None => supplied.insert(request.inputs.ok_or_else(|| failure(2, MISMATCH))?.clone()),
        };
        shorten(inputs, explicit).map_err(|s| failure(2, s))?;
    }
    let mut options = request.options.clone();
    options.keep_model = true;
    options.exploration = Some(
        expected.steps()[explicit..]
            .iter()
            .map(Action::from)
            .collect(),
    );
    let execute = |options: &ExecuteOptions| {
        let run = browserless_expand::prepare_model(
            model,
            &PrepareModelRequest {
                inputs: supplied.as_ref().or(request.inputs),
                options,
                ..*request
            },
        )?;
        if let Some(reason) = &run.failure {
            return Err(failure(3, reason));
        }
        let (trace, clock) = observed(&run)
            .filter(|_| repeated(&run))
            .ok_or_else(|| failure(3, MISMATCH))?;
        Ok((run, trace, clock))
    };
    options.measure_targets = Some(Arc::new(AtomicBool::new(true)));
    let (mut run, mut trace, mut clock) = execute(&options)?;
    if &trace != expected && !options.served {
        // A graph of follow mode has the boxes of the last layout. Either way the path has to
        // show exactly the recorded visits.
        options.measure_targets = None;
        (run, trace, clock) = execute(&options)?;
    }
    // A selected visit can precede the request that justifies a variant.
    // The complete path always has to prove its use first.
    if prefix.is_none()
        && let Some(index) = record.variant
        && !samples
            .matches(&run)
            .map_err(|s| failure(3, s))?
            .contains(&index)
    {
        return Err(failure(3, MISMATCH));
    }
    let proof = revision
        .include(
            std::mem::take(&mut run.dependencies),
            std::mem::take(&mut run.served.inputs),
            std::mem::take(&mut run.cache_reads),
        )
        .map_err(|s| failure(3, s))?;
    if &trace != expected
        || (prefix.is_none() && proof.digest != record.artifacts_sha256)
        || report::environment(request, &clock) != *environment
    {
        return Err(failure(3, MISMATCH));
    }
    Ok((run, proof))
}

fn execute(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    path: &Path,
    id: &str,
    selection: Option<&VisitKey>,
) -> Reply {
    let mut revision = Revision::open(request).map_err(|s| failure(3, s))?;
    let CheckedGraph { graph, view } =
        read(path, request, &mut revision, model, selection).map_err(|s| failure(2, s))?;
    let samples = Samples::read(request).map_err(|s| failure(2, s))?;
    if args.replay_view {
        let view = view
            .zip(selection)
            .ok_or_else(|| failure(2, "missing initial visit"))?;
        return archive::write(model, request, args, revision, graph, view, samples);
    }
    let record = graph
        .replays
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| failure(2, "invalid replay graph or path ID"))?;
    check_plan(&record, request).map_err(|s| failure(2, s))?;
    let environment = graph.environment;
    let (mut run, proof) = verify(
        model,
        request,
        &mut revision,
        &record,
        &environment,
        &samples,
        None,
    )?;
    let mut steps = record.trace.steps().len();
    let mut result = None;
    if let Some(key) = selection {
        let selected = record
            .trace
            .through_visit(key.visit)
            .map_err(|s| failure(2, s))?;
        if selected != record.trace {
            drop(run);
            let (fresh, observed) = verify(
                model,
                request,
                &mut revision,
                &record,
                &environment,
                &samples,
                Some(&selected),
            )?;
            if !proof.covers(&observed) {
                return Err(failure(3, MISMATCH));
            }
            run = fresh;
            steps = selected.steps().len();
        }
        let source = source::check(model, request.component, &mut revision);
        result = Some(VisitResult::Matched {
            selection: key.clone(),
            source,
        });
    }
    let (expanded, execution) = output(run, request, args)?;
    let mut summary = expanded.write_with(
        request.component,
        request.model_path,
        (args.out, args),
        &execution,
        |out, document| publish(&revision, request, args, out, document),
    )?;
    summary["replay"] = json!({"id":id,"matched":true,"steps":steps});
    if let Some(result) = result {
        summary["visitResult"] = json!(result);
    }
    Ok(summary)
}

fn output(
    run: ExecutionPreparation<'_>,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
) -> Result<(ExpansionOutput, ExecutionOutcome), (u8, Value)> {
    let prepared = match run.expanded {
        Some(result) => result,
        None => expand_statically(
            request.model_path,
            &run.model,
            request
                .expand_options
                .ok_or_else(|| failure(2, "missing expansion options"))?,
        )?,
    };
    let execution = ExecutionOutcome {
        enabled: true,
        failure: None,
        evidence: run.evidence,
        runtime_fonts: run.runtime_fonts,
    };
    Ok((ExpansionOutput::new(prepared, args)?, execution))
}
