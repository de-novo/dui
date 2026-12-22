//! Owns the commands that repeat or extend an earlier capture.

use super::options::Failure;
use crate::{
    archive::{self, Capture},
    ports::{Reply, failure},
    recheck, transition,
};
use std::{
    ffi::{OsStr, OsString},
    path::Path,
};

pub(super) fn replay_command(
    project: &Path,
    manifest: &Path,
    plan: &Path,
    tail: &[OsString],
) -> Reply {
    let (out, port) = match tail {
        [] => (None, None),
        [out] => (Some(Path::new(out)), None),
        [out, port] => (Some(Path::new(out)), Some(parse_port(port)?)),
        _ => return Err(failure(2, "unexpected arguments")),
    };
    archive::capture(project, manifest, out, Capture::Replay(plan, port))
}

pub(super) fn exercise_command(project: &Path, manifest: &Path, tail: &[OsString]) -> Reply {
    let (out, port) = match tail {
        [port] => (None, port),
        [out, port] => (Some(Path::new(out)), port),
        _ => {
            return Err(failure(
                2,
                "expected exercise PROJECT MANIFEST [OUTPUT] PORT",
            ));
        }
    };
    let action = Capture::Exercise(parse_port(port)?);
    archive::capture(project, manifest, out, action)
}

fn parse_port(raw: &OsStr) -> Result<u16, Failure> {
    raw.to_str()
        .and_then(|port| port.parse().ok())
        .ok_or_else(|| failure(2, "invalid port"))
}

pub(super) fn recheck_command(tail: &[OsString]) -> Reply {
    let (run, project, manifest) = match tail {
        [run] => (run, Path::new("."), None),
        [run, project] => (run, Path::new(project), None),
        [run, project, manifest] => (run, Path::new(project), Some(Path::new(manifest))),
        _ => return Err(failure(2, "expected recheck RUN [PROJECT [MANIFEST]]")),
    };
    recheck::run(Path::new(run), project, manifest)
}

pub(super) fn transitions_command(tail: &[OsString]) -> Reply {
    let (project, manifest, run) = match tail {
        [project, manifest] => (project, manifest, None),
        [project, manifest, run] => (project, manifest, Some(Path::new(run))),
        _ => {
            return Err(failure(
                2,
                "expected transitions PROJECT MANIFEST [RUN_DIR]",
            ));
        }
    };
    transition::replay(Path::new(project), Path::new(manifest), run)
}
