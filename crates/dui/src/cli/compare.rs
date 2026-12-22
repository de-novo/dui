//! Owns the `diff` command: the runs it compares, its report format and its exit code.

use super::options::{Arguments, Failure};
use crate::{
    diff,
    ports::{Reply, failure},
};
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path};

#[derive(Default)]
struct DiffArguments<'a> {
    runs: Vec<&'a OsString>,
    base_branch: Option<&'a str>,
    head_branch: Option<&'a str>,
    project: Option<&'a Path>,
    overlay_dir: Option<&'a Path>,
    regressions_only: bool,
    markdown: bool,
}

impl<'a> DiffArguments<'a> {
    fn parse(tail: &'a [OsString]) -> Result<Self, Failure> {
        let mut parsed = Self::default();
        let mut arguments = Arguments::new(tail);
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some(option @ "--overlay-dir") => {
                    parsed.overlay_dir = Some(arguments.path(option)?);
                }
                Some(option @ "--base") => parsed.base_branch = Some(arguments.text(option)?),
                Some(option @ "--head") => parsed.head_branch = Some(arguments.text(option)?),
                Some(option @ "--project") => parsed.project = Some(arguments.path(option)?),
                Some("--regressions-only") => parsed.regressions_only = true,
                Some("--markdown") => parsed.markdown = true,
                Some(option @ "--format") => {
                    parsed.markdown = match arguments.text(option)? {
                        "markdown" | "md" => true,
                        "json" => false,
                        _ => return Err(failure(2, "expected --format json|markdown")),
                    }
                }
                _ => parsed.runs.push(argument),
            }
        }
        Ok(parsed)
    }

    fn compare(&self) -> Reply {
        let mode = diff::mode(self.regressions_only, self.overlay_dir);
        if let Some(base) = self.base_branch {
            let project = self.project.unwrap_or_else(|| Path::new("."));
            return diff::compare_branches(project, base, self.head_branch, mode);
        }
        let [before, after] = self.runs.as_slice() else {
            return Err(failure(
                2,
                "expected diff BEFORE AFTER [--overlay-dir DIR] [--markdown] | diff --base BRANCH [--head BRANCH] [--project DIR] [--markdown]",
            ));
        };
        diff::compare(Path::new(before), Path::new(after), mode)
    }

    fn markdown(&self, comparison: &Value) -> String {
        if self.regressions_only {
            dui_core::diff::regressions::markdown(comparison)
        } else {
            dui_core::diff::format_diff_markdown(comparison)
        }
    }
}

pub(super) fn diff_command(tail: &[OsString]) -> Reply {
    let arguments = DiffArguments::parse(tail)?;
    let comparison = arguments.compare()?;
    let verdict = comparison["verification"]["verdict"].as_str();
    let exit_code = match (arguments.regressions_only, verdict) {
        (true, Some("regressions")) => 5,
        (true, Some("inconclusive")) => 2,
        _ => 0,
    };
    let output = if arguments.markdown {
        json!({"__rawStdout": arguments.markdown(&comparison)})
    } else {
        comparison
    };
    if exit_code == 0 {
        Ok(output)
    } else {
        Err((exit_code, output))
    }
}
