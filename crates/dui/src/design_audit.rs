//! Explicit CLI opt-in to running project-owned checkers on archived evidence.
use crate::{Reply, audit, failure};
use std::{ffi::OsString, path::Path};

mod checker;
mod manifest;
mod report;

#[cfg(test)]
mod tests;

pub fn command(args: &[OsString]) -> Reply {
    let usage = || {
        failure(
            2,
            "expected audit RUN_DIR [--goal PERCENT] [--design MANIFEST]",
        )
    };
    let (run, options) = args.split_first().ok_or_else(usage)?;
    let mut goal = None;
    let mut manifest = None;
    let (pairs, remainder) = options.as_chunks::<2>();
    for pair in pairs {
        match pair[0].to_str() {
            Some("--goal") if goal.is_none() => {
                goal = Some(
                    pair[1]
                        .to_str()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| failure(2, "invalid --goal percentage"))?,
                );
            }
            Some("--design") if manifest.is_none() => manifest = Some(&pair[1]),
            _ => return Err(usage()),
        }
    }
    if !remainder.is_empty() {
        return Err(usage());
    }
    let run = Path::new(run);
    let mut report = audit::audit_run(run, goal)?;
    let Some(manifest) = manifest else {
        return Ok(report);
    };
    let config = manifest::load(Path::new(manifest)).map_err(|reason| failure(2, &reason))?;
    let captured =
        manifest::read_json(&run.join("report.json")).map_err(|reason| failure(3, &reason))?;
    let design = report::check(&captured, &config).map_err(|reason| failure(3, &reason))?;
    let clean = design["status"] == "passed";
    report["designAudit"] = design;
    if clean { Ok(report) } else { Err((5, report)) }
}
