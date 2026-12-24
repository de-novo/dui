//! Owns the `scan` command: compiler facts and controls without a browser.

use crate::{
    analysis,
    ports::{Reply, failure},
    replay, screen_map,
};
use std::{ffi::OsString, path::Path};

pub(super) fn scan_command(tail: &[OsString]) -> Reply {
    match tail {
        [] => scan_project(Path::new(".")),
        [project] => scan_project(Path::new(project)),
        [project, manifest] => analysis::analyze(Path::new(project), Path::new(manifest)),
        _ => Err(failure(2, "expected scan [PROJECT] [MANIFEST]")),
    }
}

/// Uses the project's own manifest, or one with the screens that discovery finds.
fn scan_project(project: &Path) -> Reply {
    let manifest = project.join("dui.json");
    if manifest.is_file() {
        return analysis::analyze(project, &manifest);
    }
    let project = project.canonicalize().map_err(replay::io)?;
    let work = tempfile::tempdir().map_err(replay::io)?;
    let discovered = work.path().join("scan.json");
    screen_map::discover(&project, &discovered)?;
    analysis::analyze(&project, &discovered)
}
