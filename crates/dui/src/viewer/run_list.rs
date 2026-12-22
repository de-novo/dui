//! Lists saved runs with their labels and default comparisons.

use super::{
    json_file::read_optional_json, responsive, sessions::resolve_project_path, state::ViewerState,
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

pub(super) fn list_archives(state: &ViewerState) -> Vec<ArchiveEntry> {
    let mut paths: Vec<PathBuf> = state.cli_paths.clone();
    paths.extend(state.extra_saved_paths.iter().cloned());

    if state.cli_paths.is_empty()
        && let Ok(home) = archive::home_dir()
    {
        if let Ok((store, _)) = SqliteStore::open(&home)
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
    }

    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for path in paths {
        if let Ok(canon) = path.canonicalize()
            && seen.insert(canon.clone())
        {
            unique.push(canon);
        }
    }

    let dui_projects = archive::home_dir().ok().map(|h| h.join("projects"));

    unique
        .into_iter()
        .map(|root| {
            let meta = read_optional_json(&root.join("snapshot.json"));
            let root_str = root.to_string_lossy();
            let key = sha256_hex(&root_str);

            let project_record = dui_projects.as_deref().and_then(|projects_root| {
                let runs_dir = root.parent()?;
                let proj_dir = runs_dir.parent()?;
                let proj_name = proj_dir.file_name()?.to_str()?;
                let expected = projects_root.join(proj_name).join("runs");
                let same_id = meta
                    .as_ref()
                    .and_then(|m| m["projectId"].as_str())
                    .is_some_and(|id| id == proj_name);
                if runs_dir == expected && same_id {
                    read_optional_json(&proj_dir.join("project.json"))
                } else {
                    None
                }
            });

            let project_path = resolve_project_path(meta.as_ref());
            let project_id = meta
                .as_ref()
                .and_then(|m| m["projectId"].as_str())
                .unwrap_or(&key)
                .to_owned();
            let project_name = project_record
                .as_ref()
                .and_then(|r| r["name"].as_str())
                .or_else(|| meta.as_ref().and_then(|m| m["projectName"].as_str()))
                .or_else(|| {
                    meta.as_ref()
                        .and_then(|m| m["projectRoot"].as_str())
                        .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
                })
                .or_else(|| root.file_name().and_then(|n| n.to_str()))
                .unwrap_or("Unnamed project")
                .to_owned();
            let branch = meta
                .as_ref()
                .and_then(|m| m["branch"].as_str())
                .map(str::to_owned);
            let version = meta
                .as_ref()
                .and_then(|m| m["id"].as_str())
                .or_else(|| root.file_name().and_then(|n| n.to_str()))
                .unwrap_or("")
                .to_owned();

            let mut run = json!({
                "key": key,
                "archive": format!("{key}/graph.json"),
                "projectId": project_id,
                "project": project_name,
                "branch": branch,
                "version": version,
                "liveAvailable": project_path.is_some(),
                "responsiveAvailable": responsive::available(state, project_path.as_deref(), &root),
            });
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
        })
        .collect()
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
