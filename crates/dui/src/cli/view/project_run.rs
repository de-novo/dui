//! The run that `dui open` starts with in the folder of a project: its screens as the sources
//! are now, without a `dui map` before.

use crate::{archive, failure, screen_map, surface, viewer};
use std::path::{Path, PathBuf};

/// The run of the project in the current folder. None in any other folder; the viewer lists the
/// saved runs there.
pub(super) fn here() -> Option<PathBuf> {
    let folder = std::env::current_dir().ok()?.canonicalize().ok()?;
    let map = project_map(&folder)?;
    let home = archive::home_dir().ok()?;
    of(&home, &folder, map)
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

/// A Vite app and a directory without a known surface both resolve to None. Use the
/// same manifest and config signals as map, without treating any package as an app.
fn project_map(folder: &Path) -> Option<fn(&Path) -> crate::ports::Reply> {
    if folder.join(".git").exists() || surface::detect_map_surface(folder).ok()?.is_some() {
        return Some(|folder| screen_map::capture(folder, false));
    }
    let profile = surface::read_project_profile(folder).ok()?;
    let signals = surface::probe_project_surface_signals(folder, &profile);
    if signals.has_vite || (signals.has_package_json && signals.has_static_html) {
        return Some(|folder| {
            screen_map::web_sources(folder)?
                .ok_or_else(|| failure(2, "no source entry for this project"))
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{of, project_map};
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
    fn a_web_export_without_git_uses_sources_and_never_falls_through_to_host_discovery() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path();
        fs::write(
            root.join("package.json"),
            r#"{"devDependencies":{"vite":"*"},"scripts":{"dev":"touch launched"}}"#,
        )
        .expect("manifest");
        let read = project_map(root).expect("Vite project");
        let (_, reason) = read(root).expect_err("no source entry");
        assert_eq!(reason["reason"], "no source entry for this project");
        assert!(!root.join("launched").exists());
        fs::create_dir(root.join("src")).expect("sources");
        fs::write(
            root.join("src/App.tsx"),
            "export default function App(){return <main>Hello</main>}",
        )
        .expect("entry");
        assert!(project_map(root).is_some());
        assert!(!root.join(".git").exists());
    }

    #[test]
    fn a_folder_of_anything_else_is_not_read() {
        let folder = tempfile::tempdir().expect("folder");
        fs::write(folder.path().join("notes.txt"), "").expect("file");
        assert!(project_map(folder.path()).is_none());
        fs::write(
            folder.path().join("package.json"),
            r#"{"scripts":{"dev":"echo unused"}}"#,
        )
        .expect("manifest");
        assert!(project_map(folder.path()).is_none());
        fs::create_dir(folder.path().join(".git")).expect("repository");
        assert!(project_map(folder.path()).is_some());
    }
}
