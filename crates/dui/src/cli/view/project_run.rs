//! The run that `dui open` starts with in the folder of a project: its screens as the sources
//! are now, without a `dui map` before.

use crate::{archive, screen_map, viewer};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The run of the project in the current folder. None in any other folder; the viewer lists the
/// saved runs there.
pub(super) fn here() -> Option<PathBuf> {
    let folder = std::env::current_dir().ok()?.canonicalize().ok()?;
    if !is_project(&folder) {
        return None;
    }
    let home = archive::home_dir().ok()?;
    of(&home, &folder, |folder| screen_map::capture(folder, false))
}

/// The newest saved run of the project in `folder`. When there is none, or a file is newer than
/// it, `map` reads the project first.
fn of(
    home: &Path,
    folder: &Path,
    map: impl FnOnce(&Path) -> crate::ports::Reply,
) -> Option<PathBuf> {
    let saved = viewer::newest_run_of(home, folder);
    if let Some(saved) = saved.as_ref().filter(|saved| !saved.is_outdated) {
        return Some(saved.folder.clone());
    }
    eprintln!("dui: reading the screens of {}", folder.display());
    // Screens that cannot be verified are a result as well, with the exit code 5.
    let made = match map(folder) {
        Ok(report) | Err((5, report)) => report["output"].as_str().map(PathBuf::from),
        Err((_, report)) => {
            let reason = report["reason"].as_str().unwrap_or("unknown reason");
            eprintln!("dui: the screens cannot be read from the sources: {reason}");
            None
        }
    };
    made.or_else(|| saved.map(|saved| saved.folder))
}

/// Whether to read `folder` unasked: a kind of project that dui knows, or a repository.
fn is_project(folder: &Path) -> bool {
    let has_surface = crate::surface::detect_map_surface(folder)
        .is_ok_and(|surface| surface.is_some_and(|surface| surface != Value::Null));
    has_surface || folder.join(".git").exists()
}

#[cfg(test)]
mod tests {
    use super::{is_project, of};
    use serde_json::json;
    use std::{
        cell::Cell,
        fs,
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn save(home: &Path, project: &Path, run: &str, time: u128) -> std::path::PathBuf {
        let folder = home.join("projects/p/runs").join(run);
        fs::create_dir_all(&folder).expect("run");
        fs::write(folder.join("graph.json"), "{}").expect("graph");
        let snapshot =
            json!({"projectId": "p", "projectRoot": project, "app": "", "timestampMs": time});
        fs::write(folder.join("snapshot.json"), snapshot.to_string()).expect("snapshot");
        folder
    }

    #[test]
    fn a_project_is_read_when_no_saved_run_is_as_new_as_its_files() {
        let (home, project) = (tempfile::tempdir(), tempfile::tempdir());
        let (home, project) = (home.expect("home"), project.expect("project"));
        let project = project.path().canonicalize().expect("project");
        fs::write(project.join("app.tsx"), "").expect("source");
        let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("time");
        let asked = Cell::new(0);
        let map = |_: &Path| {
            asked.set(asked.get() + 1);
            Ok(json!({"output": "/made"}))
        };
        let made = Some("/made".into());
        assert_eq!(of(home.path(), &project, map), made);
        let old = save(home.path(), &project, "old", now.as_millis() - 60_000);
        assert_eq!(of(home.path(), &project, map), made);
        assert_eq!(asked.get(), 2);
        // One that cannot be read shows its last run.
        let broken = |_: &Path| Err((2, json!({"reason": "no screens"})));
        assert_eq!(of(home.path(), &project, broken), Some(old));

        let new = save(home.path(), &project, "new", now.as_millis() + 60_000);
        assert_eq!(of(home.path(), &project, map), Some(new));
        let other = tempfile::tempdir().expect("project");
        assert_eq!(of(home.path(), other.path(), map), made);
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn a_folder_of_anything_else_is_not_read() {
        let folder = tempfile::tempdir().expect("folder");
        fs::write(folder.path().join("notes.txt"), "").expect("file");
        assert!(!is_project(folder.path()));
        fs::create_dir(folder.path().join(".git")).expect("repository");
        assert!(is_project(folder.path()));
    }
}
