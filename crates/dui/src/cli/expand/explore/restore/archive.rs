//! Build a separate local archive. The viewer receives only exact, replayed
//! prefixes, never the inputs or a plan that could execute application code.
use super::{
    ExecutionPreparation, ExpandArguments, Graph, GraphView, MISMATCH, PrepareModelRequest,
    Revision, Samples, SourceModel, VisitKey, check_plan, output, publish, source, verify,
};
use crate::ports::{Reply, failure};
use dui_core::state_machine::viewer::{
    Address, MAX_ARCHIVE_BYTES, MAX_PREVIEWS, Preview, ReplayArchive, SourceProof,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

fn destination(out: Option<&Path>) -> Result<&Path, &'static str> {
    let path = out.ok_or("missing replay archive output")?;
    let dir = path.parent().ok_or("missing replay archive directory")?;
    if !path.file_name().is_some_and(|name| name == "graph.json")
        || [
            "snapshot.json",
            "report.json",
            "source-model.json",
            "expanded-model.json",
        ]
        .iter()
        .any(|name| dir.join(name).exists())
        || (path.exists()
            && !fs::symlink_metadata(path).is_ok_and(|m| {
                m.is_file()
                    && m.len() <= MAX_ARCHIVE_BYTES as u64
                    && fs::read(path)
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                        .is_some_and(|doc| ReplayArchive::open(doc).is_ok())
            }))
    {
        return Err("save the replay in a separate directory as DIR/graph.json");
    }
    Ok(path)
}

fn dimension(value: Option<f64>) -> Result<u32, (u8, Value)> {
    value
        .filter(|v| v.fract() == 0. && (1.0..=f64::from(u32::MAX)).contains(v))
        .map(|v| v as u32)
        .ok_or_else(|| failure(2, "the replay viewer needs whole CSS pixel dimensions"))
}

/// Materialize the same fonts, images, expansion and evidence as --replay.
/// Keep every intermediate model private until the complete archive checks out.
fn picture(
    run: ExecutionPreparation<'_>,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
) -> Reply {
    let (expanded, execution) = output(run, request, args)?;
    let mut picture = None;
    expanded.write_with(
        request.component,
        request.model_path,
        (args.out, args),
        &execution,
        |_, document| {
            picture = Some(
                serde_json::to_value(document)
                    .map_err(|_| failure(3, "could not save a replay preview"))?,
            );
            Ok(())
        },
    )?;
    picture.ok_or_else(|| failure(3, "missing replay preview"))
}

pub(super) fn write(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    args: &ExpandArguments<'_>,
    mut revision: Revision,
    graph: Graph,
    (view, initial): (GraphView, &VisitKey),
    samples: Samples,
) -> Reply {
    let out = destination(args.out).map_err(|s| failure(2, s))?;
    let viewport = [dimension(args.width)?, dimension(args.height)?];
    if view.configurations.len() > MAX_PREVIEWS {
        return Err(failure(
            2,
            "more than 32 previews. Reduce --explore-runs or --explore-depth",
        ));
    }
    let explicit_steps = graph
        .replays
        .first()
        .ok_or_else(|| failure(2, MISMATCH))?
        .explicit_steps;
    let mut remaining = MAX_ARCHIVE_BYTES;
    let mut previews = Vec::new();
    let mut traces = Vec::new();
    for record in graph.replays {
        check_plan(&record, request).map_err(|s| failure(2, s))?;
        let (full, proof) = verify(
            model,
            request,
            &mut revision,
            &record,
            &graph.environment,
            &samples,
            None,
        )?;
        let mut complete = Some(full);
        for visit in 0..record.trace.pages.len() {
            let selected = record
                .trace
                .through_visit(visit)
                .map_err(|s| failure(2, s))?;
            let run = if selected == record.trace {
                complete.take().ok_or_else(|| failure(3, MISMATCH))?
            } else {
                let (run, observed) = verify(
                    model,
                    request,
                    &mut revision,
                    &record,
                    &graph.environment,
                    &samples,
                    Some(&selected),
                )?;
                if !proof.covers(&observed) {
                    return Err(failure(3, MISMATCH));
                }
                run
            };
            let model = picture(run, request, args)?;
            let size = serde_json::to_vec(&model)
                .map_err(|_| failure(3, MISMATCH))?
                .len();
            remaining = remaining
                .checked_sub(size)
                .ok_or_else(|| failure(3, "replay archive exceeds 64 MiB"))?;
            previews.push(Preview {
                address: Address {
                    replay: record.id.clone(),
                    visit,
                },
                model,
            });
        }
        traces.push(record.trace);
    }
    let source = source::check(model, request.component, &mut revision);
    let source_excerpt = if args.replay_source
        && let SourceProof::Verified { location, sha256 } = &source
    {
        Some(
            source::excerpt(location, sha256, &revision)
                .ok_or_else(|| failure(3, "could not read verified source line"))?,
        )
    } else {
        None
    };
    let summary = json!({"status":"ok","output":out,"selection":initial,"source":source,
        "paths":traces.len(),"previews":previews.len(),"sourceIncluded": source_excerpt.is_some()});
    let archive = ReplayArchive {
        schema_version: 1,
        initial: initial.clone(),
        viewport,
        graph: view,
        source,
        source_excerpt,
        traces,
        explicit_steps,
        previews,
    };
    let document = archive.document().map_err(|s| failure(3, s))?;
    if serde_json::to_vec_pretty(&document)
        .map_err(|_| failure(3, MISMATCH))?
        .len()
        > MAX_ARCHIVE_BYTES
    {
        return Err(failure(3, "replay archive exceeds 64 MiB"));
    }
    publish(&revision, request, args, out, &document)?;
    Ok(summary)
}
