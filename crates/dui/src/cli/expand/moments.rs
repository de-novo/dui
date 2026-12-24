//! Owns `expand --at-time`: expanding the screen for its moments and writing each of them.

use super::arguments::ExpandArguments;
use super::output::{ExecutionOutcome, ExpansionOutput};
use crate::archive_text::FontSession;
use crate::browserless_expand::PreparedExpansion;
use crate::cli::options::Failure;
use crate::motion_frame::{Frame, Request, frames};
use crate::ports::{Reply, failure};
use dui_core::source_model::SourceModel;
use dui_expand::ExpandOptions;
use serde_json::{Value, json};
use std::path::Path;

/// The screen at the moments the options name.
pub(super) fn expand(
    (path, model): (&Path, &SourceModel),
    options: &ExpandOptions,
    inputs: Option<&Value>,
    request: &Request,
) -> Result<Vec<Frame>, Failure> {
    let before = request
        .before(inputs, options)
        .map_err(|reason| failure(2, &reason))?;
    let mut fonts = FontSession::executing(path);
    frames(&mut fonts, model, options, before, request).map_err(|e| failure(3, &e.to_string()))
}

/// One moment goes to the file `--out` names. Several go into a folder, each in the file of
/// its time, and the answer lists the answers of the single moments.
pub(super) fn write(
    frames: Vec<Frame>,
    component: &str,
    model_path: &Path,
    arguments: &ExpandArguments<'_>,
    execution: &ExecutionOutcome,
) -> Reply {
    let series = arguments.out.filter(|_| arguments.frame.is_series());
    let mut answers = Vec::new();
    for frame in frames {
        let file = series.map(|folder| folder.join(format!("{}.json", frame.time_ms)));
        let prepared = PreparedExpansion::Expanded(Box::new(frame.expanded));
        let answer = ExpansionOutput::new(prepared, arguments)?
            .at_moment(Some(frame.summary))
            .write(
                component,
                model_path,
                (file.as_deref().or(arguments.out), arguments),
                execution,
            )?;
        answers.push(answer);
    }
    match series {
        Some(folder) => Ok(json!({
            "status": "ok",
            "component": component,
            "output": folder,
            "frames": answers,
        })),
        None => Ok(answers.pop().unwrap_or_default()),
    }
}
