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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PathRecord {
    id: String,
    verification: String,
    explicit_steps: usize,
    artifacts_sha256: String,
    trace: Trace,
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
    let mut revision = Revision::new(request.model_path, request.model_sha256.unwrap_or_default())
        .map_err(|s| failure(3, s))?;
    let (record, environment) =
        read(path, id, request, &mut revision).map_err(|s| failure(2, s))?;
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
    let consumed = revision
        .include(run.dependencies)
        .map_err(|s| failure(3, s))?;
    if trace != record.trace
        || record.artifacts_sha256 != consumed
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
