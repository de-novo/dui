//! Owns the `run` command: the manifest it captures and the screens a Git change affects.

use super::options::{Arguments, Failure};
use crate::{
    archive::{self, Capture},
    capture_manifest::manifest_has_explicit_target,
    diff,
    ports::{Reply, failure},
    replay, screen_map,
};
use serde_json::Value;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
struct RunArguments<'a> {
    force: bool,
    changed_since: Option<&'a str>,
    paths: Vec<&'a Path>,
}

impl<'a> RunArguments<'a> {
    fn parse(tail: &'a [OsString]) -> Result<Self, Failure> {
        let mut parsed = Self::default();
        let mut arguments = Arguments::new(tail);
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--force" | "--no-cache") => parsed.force = true,
                Some(option @ "--changed-since") => {
                    parsed.changed_since = Some(arguments.text(option)?);
                }
                _ => parsed.paths.push(Path::new(argument)),
            }
        }
        Ok(parsed)
    }

    /// Whether the project's own manifest decides what to capture, or its screens are discovered.
    fn uses_manifest(&self, manifest: &Path) -> bool {
        manifest.is_file()
            && (self.force
                || self.changed_since.is_some()
                || manifest_has_explicit_target(manifest))
    }
}

pub(super) fn run_command(tail: &[OsString]) -> Reply {
    let arguments = RunArguments::parse(tail)?;
    let (root, manifest, output): (&Path, PathBuf, Option<&Path>) = match arguments.paths.as_slice()
    {
        [] | [_] => {
            let root = arguments.paths.first().copied().unwrap_or(Path::new("."));
            let manifest = root.join("dui.json");
            if !arguments.uses_manifest(&manifest) {
                return screen_map::capture(root, true);
            }
            (root, manifest, None)
        }
        [root, manifest] => (root, manifest.to_path_buf(), None),
        [root, manifest, output] => (root, manifest.to_path_buf(), Some(output)),
        _ => {
            return Err(failure(
                2,
                "expected run [--force] [--changed-since REF] [PROJECT] [MANIFEST] [OUTPUT]",
            ));
        }
    };
    let mut result = archive::capture(
        root,
        &manifest,
        output,
        Capture::Run {
            force: arguments.force,
            inventory: None,
        },
    );
    if let Some(base_ref) = arguments.changed_since
        && let Ok(reply) | Err((5, reply)) = &mut result
    {
        report_changed_screens(reply, root, base_ref);
    }
    result
}

/// Adds the screens affected since `base_ref` to the reply and to the saved report.
fn report_changed_screens(reply: &mut Value, root: &Path, base_ref: &str) {
    let Some(run) = reply["output"].as_str().map(PathBuf::from) else {
        return;
    };
    let facts = replay::read(&run.join("facts.json")).unwrap_or(Value::Null);
    let summary = diff::changed_since_summary(root, base_ref, &facts["moduleGraph"]);
    if let Some(reply) = reply.as_object_mut() {
        reply.insert("changedSince".into(), summary.clone());
    }
    let report_path = run.join("report.json");
    if let Ok(mut report) = replay::read(&report_path)
        && let Some(fields) = report.as_object_mut()
    {
        fields.insert("changedSince".into(), summary);
        let _ = fs::write(
            &report_path,
            serde_json::to_vec(&report).unwrap_or_default(),
        );
    }
}
