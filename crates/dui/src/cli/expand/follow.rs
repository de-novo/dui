//! Owns `expand --server ORIGIN [--follow]`: the screen as the developer's running server has it.

use super::{
    arguments::ExpandArguments,
    output::{ExecutionOutcome, ExpansionOutput},
};
use crate::{
    browserless_expand::{self, PrepareModelRequest, ServedStep},
    cli::options::Failure,
    ports::{Reply, failure},
    served_page::{self, ServedPage},
};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Instant};

/// Selects the served page of the chosen route as the document to execute.
pub(super) fn open_page(
    arguments: &mut ExpandArguments<'_>,
) -> Result<Option<ServedPage>, Failure> {
    let Some(server) = &arguments.server else {
        return Ok(None);
    };
    let origin = served_page::local_origin(server).map_err(|reason| failure(2, &reason))?;
    let route = arguments.execute.route.as_deref().unwrap_or("/");
    let limits = (arguments.explore || arguments.replay.is_some())
        .then(|| super::explore::server_limits(arguments.execute.timeout_ms));
    let page = ServedPage::open_with_limits(&origin, route, limits)
        .map_err(|reason| failure(3, &reason))?;
    page.select(&mut arguments.execute);
    Ok(Some(page))
}

/// Writes every settled state of the served page and says so on one line each.
pub(super) fn follow(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    arguments: &ExpandArguments<'_>,
) -> Reply {
    let out = arguments
        .out
        .ok_or_else(|| failure(2, "--follow requires --out"))?;
    let mut number = 0;
    let end = browserless_expand::served_model(model, request, &mut |step| {
        let ServedStep::Settled(mut prepared, times, _) = step else {
            return true;
        };
        let started = Instant::now();
        let file = numbered(out, number);
        number += 1;
        let outcome = ExecutionOutcome {
            enabled: true,
            failure: prepared.failure,
            evidence: prepared.evidence,
            runtime_fonts: prepared.runtime_fonts,
        };
        let written = prepared.expanded.take().map(|expanded| {
            ExpansionOutput::new(expanded, arguments)?.write(
                request.component,
                request.model_path,
                (Some(&file), arguments),
                &outcome,
            )
        });
        let status: Value = match (&outcome.failure, written) {
            (Some(reason), _) => json!({"failed": reason, "evidence": outcome.evidence}),
            (None, Some(Ok(_))) => json!({"model": file}),
            (None, Some(Err((_, error)))) => error,
            (None, None) => json!({"failed": "no layout"}),
        };
        println!(
            "{}",
            json!({
                "number": number, "result": status, "times": times,
                "writeMs": started.elapsed().as_secs_f64() * 1000.0,
                "atMs": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0.0, |time| time.as_secs_f64() * 1000.0),
            })
        );
        true
    })
    .map_err(|reason| failure(3, &reason))?;
    Ok(json!({"status": "ok", "ended": format!("{end:?}"), "results": number}))
}

fn numbered(out: &std::path::Path, number: usize) -> PathBuf {
    out.with_extension(format!("{number}.json"))
}
