//! Reconstruct just the chosen sequence. The graph supplies references, never
//! live state, samples, credentials or a tree that could replace execution.
use super::{
    ExpandArguments, PrepareModelRequest, Revision, browserless_expand, observed, publish,
    repeated, report,
};
use crate::{
    cli::expand::{ExecutionOutcome, ExpansionOutput, expand_statically},
    ports::{Reply, failure},
};
use dui_core::{
    source_model::SourceModel,
    state_machine::recorded::{Action, Trace},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, io::Read, path::Path};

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

fn read(
    path: &Path,
    id: &str,
    request: &PrepareModelRequest<'_>,
    revision: &mut Revision,
) -> Result<(PathRecord, Value), &'static str> {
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
    let graph: Graph = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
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
    let record = graph
        .replays
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(invalid)?;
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
    Ok((record, graph.environment))
}

pub(in crate::cli::expand) fn run(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    path: &Path,
    id: &str,
) -> Reply {
    let mut revision = Revision::open(request).map_err(|s| failure(3, s))?;
    let (record, environment) =
        read(path, id, request, &mut revision).map_err(|s| failure(2, s))?;
    let samples = super::samples::Samples::read(request).map_err(|s| failure(2, s))?;
    let supplied = samples
        .apply(request.inputs, record.variant)
        .map_err(|s| failure(2, s))?;
    let mut options = request.options.clone();
    options.keep_model = true;
    options.exploration = Some(
        record.trace.steps()[record.explicit_steps..]
            .iter()
            .map(Action::from)
            .collect(),
    );
    let run = browserless_expand::prepare_model(
        model,
        &PrepareModelRequest {
            inputs: supplied.as_ref().or(request.inputs),
            options: &options,
            ..*request
        },
    )?;
    if let Some(reason) = &run.failure {
        return Err(failure(3, reason));
    }
    let (trace, clock) = observed(&run)
        .filter(|_| repeated(&run))
        .ok_or_else(|| failure(3, MISMATCH))?;
    if let Some(index) = record.variant
        && !samples
            .matches(&run)
            .map_err(|s| failure(3, s))?
            .contains(&index)
    {
        return Err(failure(3, MISMATCH));
    }
    let consumed = revision
        .include(run.dependencies, run.served.inputs, run.cache_reads)
        .map_err(|s| failure(3, s))?;
    if trace != record.trace
        || record.artifacts_sha256 != consumed.digest
        || report::environment(request, &clock) != environment
    {
        return Err(failure(3, MISMATCH));
    }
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
    let mut summary = ExpansionOutput::new(prepared, args)?.write_with(
        request.component,
        request.model_path,
        (args.out, args),
        &execution,
        |out, document| publish(&revision, request, args, out, document),
    )?;
    summary["replay"] = json!({"id":id,"matched":true,"steps":trace.steps().len()});
    Ok(summary)
}
