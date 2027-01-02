//! Lists saved runs with their labels and default comparisons.

use super::{
    json_file::read_optional_json,
    sessions::{cannot_follow, resolve_project_path},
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

/// Only a run saved by this home can supply executable inputs. The watch
/// session and the artifact reader must agree on the same local app directory.
pub(super) fn built_project(root: &Path, meta: &Value, home: Option<&Path>) -> Option<PathBuf> {
    use dui_core::model::ProjectId;

    let projects = home
        .map(Path::to_path_buf)
        .or_else(|| archive::home_dir().ok())?
        .join("projects")
        .canonicalize()
        .ok()?;
    project_record(&projects, root, Some(meta))?;
    let project_root = meta["projectRoot"].as_str()?;
    let project = Path::new(project_root);
    if !project.is_absolute() || project.canonicalize().ok()? != project {
        return None;
    }
    let id = ProjectId::from_primary_root_bytes(project_root.as_bytes());
    if meta["projectId"].as_str()? != id.as_str()
        || root.file_name()?.to_str()? != meta["id"].as_str()?
    {
        return None;
    }
    let app = Path::new(meta["app"].as_str().unwrap_or_default());
    if app.components().any(|c| {
        !matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return None;
    }
    let tree = archive::snapshot_tree(project, meta)?;
    let local = tree.join(app).canonicalize().ok()?;
    (local.is_dir()
        && local.starts_with(tree)
        && resolve_project_path(Some(meta))?.canonicalize().ok()? == local)
        .then_some(local)
}

/// The desktop viewer can still open a detached archive, without a local executor.
pub(crate) fn built_run(root: &Path, home: Option<&Path>) -> bool {
    let Some(meta) = read_optional_json(&root.join("snapshot.json")) else {
        return false;
    };
    if built_project(root, &meta, home).is_none() {
        return false;
    }
    let Some(model) = read_optional_json(&root.join("source-model.json")) else {
        return false;
    };
    matches!(
        model["extractor"]["name"].as_str(),
        Some("dui-lang-html" | "dui-lang-typescript")
    )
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
    if state.execution_enabled
        && state.live.is_none()
        && meta
            .as_ref()
            .and_then(|meta| built_project(&root, meta, state.archive_home.as_deref()))
            .is_some()
    {
        run["builtExecution"] = json!(true);
    }
    let mut report_time = None;
    if let Some(meta) = meta.filter(|m| m["projectId"].is_string()) {
        run["comments"] = json!(format!("{key}/comments.json"));
        // Static Pages manifests never carry this flag, so the GPUI viewer
        // only offers comment writes and live polling on this server.
        run["writableComments"] = json!(true);
        if root.join("report.json").is_file() {
            report_time = meta["timestampMs"].as_u64();
        }
    }
    ArchiveEntry {
        root,
        run,
        report_time,
    }
}

pub(super) fn list_archives(state: &ViewerState) -> Vec<ArchiveEntry> {
    let mut paths: Vec<PathBuf> = state.cli_paths.clone();
    paths.extend(state.extra_saved_paths.iter().cloned());
    if state.cli_paths.is_empty()
        && let Ok(home) = archive::home_dir()
    {
        paths.extend(saved_run_dirs(&home));
    }
    let projects = state
        .archive_home
        .clone()
        .or_else(|| archive::home_dir().ok())
        .map(|home| home.join("projects"));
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
        if !has_model {
            continue;
        }
        let obstacle = (state.live.is_some())
            .then(|| cannot_follow(&entry.root))
            .flatten();
        if let Some(obstacle) = obstacle {
            entry.run["liveAvailable"] = json!(false);
            entry.run["cannotFollow"] = json!(obstacle);
        } else if state.live.is_some() || has_project {
            entry.run["followsServer"] = json!(true);
        }
    }
    entries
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

/// The run a member names, if it does, and the member's name within the run.
pub(super) fn split_run_key(member: &str) -> (Option<&str>, &str) {
    member
        .strip_prefix("r/")
        .unwrap_or(member)
        .split_once('/')
        .filter(|(key, _)| is_run_key(key))
        .map_or((None, member), |(key, name)| (Some(key), name))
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
