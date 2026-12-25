//! Lists saved runs with their labels and default comparisons.

use super::{
    hot_reload::changed_since, json_file::read_optional_json, sessions::resolve_project_path,
    state::ViewerState,
};
use crate::{archive, sqlite_store::SqliteStore};
use dui_core::storage::{RunFilter, RunRepository};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub(super) struct ArchiveEntry {
    pub(super) root: PathBuf,
    pub(super) run: Value,
    report_time: Option<u64>,
    /// The folder of the project, when it is on this computer.
    project: Option<PathBuf>,
    saved: Option<u64>,
}

pub(super) fn sha256_hex(input: &str) -> String {
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            (!s.starts_with('.') && e.file_type().ok().is_some_and(|t| t.is_dir()))
                .then(|| e.path())
        })
        .collect()
}

/// Only the Vite project in which the viewer was started may be mounted live.
fn can_open_live(state: &ViewerState, project: Option<&Path>, root: &Path) -> bool {
    let Some(project) = project.and_then(|p| p.canonicalize().ok()) else {
        return false;
    };
    if Some(&project) != state.live_project.as_ref() {
        return false;
    }
    let manifest = read_optional_json(&root.join("manifest.json")).unwrap_or_default();
    let app = project.join(manifest["appRoot"].as_str().unwrap_or("."));
    matches!(manifest["host"].as_str(), None | Some("vite"))
        && app.join("node_modules/vite/package.json").is_file()
}

/// The saved runs of dui's own home: the indexed ones first, then what is only on disk.
pub fn saved_run_dirs(home: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok((store, _)) = SqliteStore::open(home)
        && let Ok(summaries) = store.list_runs(&RunFilter::default())
    {
        for summary in summaries {
            let run_dir = home
                .join("projects")
                .join(summary.run.project_id().as_str())
                .join("runs")
                .join(summary.run.id().as_str());
            if run_dir.join("graph.json").is_file() {
                paths.push(run_dir);
            }
        }
    }
    // Include any unindexed disk run directories not yet present in SQLite.
    let mut discovered = Vec::new();
    for project in list_subdirs(&home.join("projects")) {
        for run in list_subdirs(&project.join("runs")) {
            if run.join("graph.json").is_file() {
                discovered.push(run);
            }
        }
    }
    discovered.sort_by(|a, b| {
        let an = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let bn = b.file_name().and_then(|n| n.to_str()).unwrap_or("");
        bn.cmp(an)
    });
    paths.extend(discovered);
    paths
}

/// The project record of a run saved under dui's own home, and none for a run elsewhere.
fn project_record(projects: &Path, root: &Path, meta: Option<&Value>) -> Option<Value> {
    let runs_dir = root.parent()?;
    let project_dir = runs_dir.parent()?;
    let name = project_dir.file_name()?.to_str()?;
    let same_id = meta
        .and_then(|m| m["projectId"].as_str())
        .is_some_and(|id| id == name);
    (runs_dir == projects.join(name).join("runs") && same_id)
        .then(|| read_optional_json(&project_dir.join("project.json")))?
}

fn archive_entry(state: &ViewerState, projects: Option<&Path>, root: PathBuf) -> ArchiveEntry {
    let meta = read_optional_json(&root.join("snapshot.json"));
    let text = |key: &str| meta.as_ref().and_then(|m| m[key].as_str());
    let key = sha256_hex(&root.to_string_lossy());
    let record = projects.and_then(|projects| project_record(projects, &root, meta.as_ref()));
    let project_path = resolve_project_path(meta.as_ref());
    let folder = root.file_name().and_then(|n| n.to_str());
    let project_name = record
        .as_ref()
        .and_then(|r| r["name"].as_str())
        .or_else(|| text("projectName"))
        .or_else(|| {
            text("projectRoot").and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
        })
        .or(folder)
        .unwrap_or("Unnamed project");
    let mut run = json!({
        "key": key,
        "archive": format!("{key}/graph.json"),
        "projectId": text("projectId").unwrap_or(&key),
        "project": project_name,
        "branch": text("branch"),
        "version": text("id").or(folder).unwrap_or(""),
        "liveAvailable": project_path.is_some(),
        // This server can read the fonts of the computer (`/api/glyph-fonts`).
        "glyphFonts": true,
        "responsiveAvailable": can_open_live(state, project_path.as_deref(), &root),
    });
    let saved = meta.as_ref().and_then(|m| m["timestampMs"].as_u64());
    let mut report_time = None;
    if meta.is_some_and(|m| m["projectId"].is_string()) {
        run["comments"] = json!(format!("{key}/comments.json"));
        // Static Pages manifests never carry this flag, so the GPUI viewer
        // only offers comment writes and live polling on this server.
        run["writableComments"] = json!(true);
        if root.join("report.json").is_file() {
            report_time = saved;
        }
    }
    ArchiveEntry {
        root,
        run,
        report_time,
        project: project_path,
        saved,
    }
}

pub(super) fn list_archives(state: &ViewerState) -> Vec<ArchiveEntry> {
    let mut paths: Vec<PathBuf> = state.cli_paths.clone();
    paths.extend(state.first_run.clone());
    if state.cli_paths.is_empty()
        && let Ok(home) = archive::home_dir()
    {
        paths.extend(saved_run_dirs(&home));
    }
    let projects = archive::home_dir().ok().map(|home| home.join("projects"));
    let mut seen = BTreeSet::new();
    let mut entries: Vec<_> = paths
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .filter(|path| seen.insert(path.clone()))
        .map(|root| archive_entry(state, projects.as_deref(), root))
        .collect();
    // The server given to `dui open` runs the project of its first run. Without one, each run
    // whose project is here hears when its sources are newer than its pictures. Both need the
    // model of the run; one of captures alone has none.
    let followed = if state.live.is_some() {
        1
    } else {
        entries.len()
    };
    for entry in entries.iter_mut().take(followed) {
        let has_project = entry.run["liveAvailable"] == true;
        let has_model = entry.root.join("source-model.json").is_file();
        if has_model && (state.live.is_some() || has_project) {
            entry.run["followsServer"] = json!(true);
        }
    }
    entries
}

/// The newest saved run of a project.
pub struct NewestRun {
    pub folder: PathBuf,
    /// Whether a file of the project is newer.
    pub is_outdated: bool,
}

/// The newest run of the project in `project` that is saved under `home`.
pub fn newest_run_of(home: &Path, project: &Path) -> Option<NewestRun> {
    let saved = |folder: PathBuf| {
        let meta = read_optional_json(&folder.join("snapshot.json"))?;
        let path = resolve_project_path(Some(&meta))?.canonicalize().ok()?;
        (path == project).then_some((meta["timestampMs"].as_u64()?, folder))
    };
    let (time, folder) = saved_run_dirs(home).into_iter().filter_map(saved).max()?;
    Some(NewestRun {
        folder,
        is_outdated: changed_since(project, u128::from(time) * 1_000_000),
    })
}

/// The project of the run `key`, when no other listed run of that project is newer.
pub(super) fn project_of_latest(state: &ViewerState, key: &str) -> Option<PathBuf> {
    let entries = list_archives(state);
    let entry = entries.iter().find(|entry| entry.run["key"] == key)?;
    // An archive can name any folder. Only the project the developer opened here
    // can authorize local requests, even when another project has a newer saved run.
    let project = entry.project.as_ref()?.canonicalize().ok()?;
    if state.live_project.as_ref() != Some(&project) {
        return None;
    }
    let is_newer = |other: &ArchiveEntry| {
        other.saved > entry.saved
            && other
                .project
                .as_ref()
                .and_then(|p| p.canonicalize().ok())
                .as_ref()
                == Some(&project)
    };
    (!entries.iter().any(is_newer)).then_some(project)
}

// Keep the requested order, using the preceding saved report in each
// project for the GPUI inspector's default comparison.
pub(super) fn run_manifest(mut archives: Vec<ArchiveEntry>) -> Vec<Value> {
    let mut reports = BTreeMap::new();
    let mut names = BTreeMap::new();
    for (i, archive) in archives.iter().enumerate() {
        if let Some(name) = archive.run["project"].as_str() {
            names
                .entry(name.to_owned())
                .or_insert_with(Vec::new)
                .push(i);
        }
        if let Some(time) = archive.report_time
            && let Some(project) = archive.run["projectId"].as_str()
        {
            reports
                .entry(project.to_owned())
                .or_insert_with(Vec::new)
                .push((time, i));
        }
    }
    // The narrow project bar displays only the text before the separator.
    for (name, indices) in names {
        if indices.len() > 1 {
            for i in indices {
                archives[i].run["name"] = json!(format!("Run {} · {name}", i + 1));
            }
        }
    }
    for group in reports.values_mut() {
        group.sort();
        for [(_, before), (_, after)] in group.array_windows() {
            archives[*after].run["diffWith"] = json!([archives[*before].run["key"]]);
        }
    }
    archives.into_iter().map(|archive| archive.run).collect()
}

// GPUI loads review evidence for every listed run. Reuse the manifest's
// root index instead of rescanning all saved projects for each request.
pub(super) fn review_root(state: &ViewerState, key: &str) -> Option<PathBuf> {
    state.run_roots.get(key).cloned().or_else(|| {
        list_archives(state)
            .into_iter()
            .find(|a| a.run["key"].as_str() == Some(key))
            .map(|a| a.root)
    })
}

pub(super) fn is_run_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

// Keep the manifest parser's relative-only URL policy. Redirect only fixed
// archive shapes containing server-generated hex keys to the read APIs.
pub(super) fn review_api(member: &str) -> Option<String> {
    if let Some(key) = member
        .strip_suffix("/comments.json")
        .filter(|key| is_run_key(key))
    {
        return Some(format!("/api/comments?run={key}"));
    }
    let (before, after) = member
        .strip_prefix("diffs/")?
        .strip_suffix(".json")?
        .split_once("__")?;
    (is_run_key(before) && is_run_key(after))
        .then(|| format!("/api/diff?before={before}&after={after}&pixels=0"))
}

/// Lists the saved runs and remembers where each one is and which comes first.
pub(super) fn index_runs(state: &mut ViewerState) -> Vec<ArchiveEntry> {
    let listed = list_archives(state);
    state.default_run_key = listed
        .first()
        .and_then(|archive| archive.run["key"].as_str())
        .map(str::to_owned);
    for archive in &listed {
        if let Some(key) = archive.run["key"].as_str() {
            state.run_roots.insert(key.to_owned(), archive.root.clone());
        }
    }
    listed
}

/// The key and directory of the requested run, or of the default one. Runs are listed again only
/// when the run is not known yet.
pub(super) fn find_run(
    state: &mut ViewerState,
    requested: Option<&str>,
) -> Option<(String, PathBuf)> {
    let known = requested
        .map(str::to_owned)
        .or_else(|| state.default_run_key.clone())
        .and_then(|key| {
            let root = state.run_roots.get(&key)?.clone();
            Some((key, root))
        });
    known.or_else(|| {
        let picked = index_runs(state)
            .into_iter()
            .find(|archive| requested.is_none_or(|key| archive.run["key"].as_str() == Some(key)))?;
        Some((picked.run["key"].as_str()?.to_owned(), picked.root))
    })
}

#[cfg(test)]
mod tests {
    use super::{project_of_latest, sha256_hex};
    use crate::viewer::test_support::state;
    use serde_json::json;
    use std::{fs, path::Path};

    #[test]
    fn saved_paths_cannot_select_a_different_project_for_discovery() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let project = root.join("app");
        let other = root.join("app-next");
        let save = |name: &str, app: &Path, time: u64| {
            let run = root.join(name);
            fs::create_dir_all(app).expect("app");
            fs::create_dir(&run).expect("run");
            let meta = json!({"worktree":app,"timestampMs":time});
            fs::write(run.join("snapshot.json"), meta.to_string()).expect("snapshot");
            fs::write(run.join("graph.json"), "{}").expect("graph");
            run
        };
        let old = save("old", &project, 10);
        let new = save("new", &project, 20);
        let unrelated = save("other", &other, 30);
        let shared = state(vec![old.clone(), new.clone(), unrelated.clone()]);
        let mut state = shared.lock().expect("state");
        let key = |path: &Path| sha256_hex(&path.to_string_lossy());
        state.live_project = Some(project.clone());
        assert_eq!(project_of_latest(&state, &key(&old)), None);
        assert_eq!(project_of_latest(&state, &key(&unrelated)), None);
        assert_eq!(project_of_latest(&state, &key(&new)), Some(project));
        state.live_project = None;
        assert_eq!(project_of_latest(&state, &key(&new)), None);
    }
}
