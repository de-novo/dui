//! Owns `expand --server ORIGIN [--follow]`: the screen as the developer's running server has it.

use super::{
    arguments::ExpandArguments,
    output::{ExecutionOutcome, ExpansionOutput},
};
use crate::{
    browserless_expand::{self, PrepareModelRequest},
    cli::options::Failure,
    ports::{Reply, failure},
};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, time::Instant};

/// Selects the served page of the chosen route as the document to execute. The folder keeps what
/// the server answers as long as the result is alive.
pub(super) fn open_page(
    arguments: &mut ExpandArguments<'_>,
) -> Result<Option<tempfile::TempDir>, Failure> {
    let Some(server) = &arguments.server else {
        return Ok(None);
    };
    let origin = url::Url::parse(server).map_err(|error| failure(2, &error.to_string()))?;
    let local = matches!(origin.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if origin.scheme() != "http" || !local {
        return Err(failure(
            2,
            "--server takes the http origin of a server on this computer",
        ));
    }
    let route = arguments.execute.route.as_deref().unwrap_or("/");
    let page = origin
        .join(route)
        .map_err(|error| failure(2, &error.to_string()))?;
    let html = crate::html_map::page(origin.port().unwrap_or(80), page.path())
        .map_err(|error| failure(3, &error.to_string()))?;
    let directory = tempfile::tempdir().map_err(|error| failure(3, &error.to_string()))?;
    let file = directory.path().join("index.html");
    fs::write(&file, html).map_err(|error| failure(3, &error.to_string()))?;
    arguments.execute.enabled = true;
    arguments.execute.served = true;
    arguments.execute.artifact_root = Some(directory.path().to_owned());
    arguments.execute.html = Some(file);
    arguments.execute.base_url = Some(page.to_string());
    Ok(Some(directory))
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
    let end = browserless_expand::follow_model(model, request, &mut |mut prepared, times| {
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
