//! Owns writing the execution report file a caller asked for.

use super::super::observed_redirect::attach_observed_redirect_report;
use crate::failure;
use serde_json::Value;
use std::{fs, path::Path};

fn write_execution_report(path: Option<&Path>, report: &Value) -> Result<(), (u8, Value)> {
    let Some(path) = path else {
        return Ok(());
    };
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| failure(3, &error.to_string()))?;
    }
    fs::write(
        path,
        serde_json::to_vec_pretty(report).map_err(|error| failure(3, &error.to_string()))?,
    )
    .map_err(|error| failure(3, &error.to_string()))
}

pub(super) fn write_execution_report_augmented(
    path: Option<&Path>,
    report: &Value,
    observed_redirect: Option<&Value>,
) -> Result<(), (u8, Value)> {
    let Some(observed_redirect) = observed_redirect else {
        return write_execution_report(path, report);
    };
    if report.get("observedRedirect").is_some() {
        return write_execution_report(path, report);
    }
    let mut report = report.clone();
    attach_observed_redirect_report(&mut report, observed_redirect);
    write_execution_report(path, &report)
}
