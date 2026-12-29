//! Capture storage shared by the CLI and MCP server.
use crate::{Reply, analysis, failure, host, replay};
use dui_core::model::ProjectId;
use replay::{Error, io, read};
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, symlink},
    },
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) enum Capture<'a> {
    Run {
        force: bool,
        inventory: Option<&'a crate::route_inventory::RouteInventory>,
    },
    Replay(&'a Path, Option<u16>),
    Exercise(u16),
}

pub(crate) fn home_dir() -> Result<PathBuf, Error> {
    root()
}

pub(crate) const DEFAULT_MAP_RUNS_TO_KEEP: usize = 20;
pub(crate) const MAP_RUNS_TO_KEEP_ENV: &str = "DUI_MAP_RUNS_TO_KEEP";

fn configured_map_runs_to_keep() -> Result<usize, Error> {
    let Some(raw) = env::var_os(MAP_RUNS_TO_KEEP_ENV) else {
        return Ok(DEFAULT_MAP_RUNS_TO_KEEP);
    };
    raw.to_str()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| {
            failure(
                2,
                &format!("{MAP_RUNS_TO_KEEP_ENV} must be a non-negative integer"),
            )
        })
}

pub(crate) fn prune(max_bytes: Option<u64>) -> Reply {
    let home = root()?;
    let keep = configured_map_runs_to_keep()?;
    let (mut store, _) = crate::sqlite_store::SqliteStore::open(&home).map_err(io)?;
    store.prune(max_bytes, keep).map_err(io)
}

fn root() -> Result<PathBuf, Error> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| failure(3, "HOME must be an absolute path"))?;
    let dir = home.join(".dui");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(io)?;
    dir.canonicalize().map_err(io)
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim_end_matches('\n')
            .to_owned()
    })
}

/// A saved linked checkout may still execute only while the primary project
/// names that checkout. Never substitute the primary tree for a missing one.
pub(crate) fn snapshot_tree<'a>(primary: &'a Path, snapshot: &'a Value) -> Option<&'a Path> {
    let tree = match snapshot.get("worktree") {
        None | Some(Value::Null) => return Some(primary),
        Some(value) => Path::new(value.as_str()?),
    };
    if tree.as_os_str().is_empty() || tree == primary {
        return Some(primary);
    }
    if !tree.is_absolute() || tree.canonicalize().ok()? != tree || !tree.is_dir() {
        return None;
    }
    registered_worktree(primary, tree).then_some(tree)
}

/// Source file paths in a mapped application are relative to the selected
/// app directory. The archived repository can contain several applications.
pub(crate) fn snapshot_app_root(project_root: &Path, snapshot: &Value) -> Option<PathBuf> {
    let app = match snapshot.get("app") {
        None | Some(Value::Null) => return Some(project_root.to_path_buf()),
        Some(value) => value.as_str()?,
    };
    if app.is_empty() || app == "." {
        return Some(project_root.to_path_buf());
    }
    if app.contains('\\')
        || !Path::new(app)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    let root = project_root.canonicalize().ok()?;
    let candidate = root.join(app);
    (candidate.is_dir() && candidate.canonicalize().ok()? == candidate).then_some(candidate)
}

fn registered_worktree(primary: &Path, tree: &Path) -> bool {
    // Ask the linked checkout, not just the primary. Its registration can
    // outlive the .git file or the directory can now belong to another repo.
    if !tree.join(".git").is_file() {
        return false;
    }
    git(tree, &["worktree", "list", "--porcelain", "-z"])
        .is_some_and(|listing| lists_checkout(&listing, primary, tree))
}

fn lists_checkout(listing: &str, primary: &Path, tree: &Path) -> bool {
    let mut entries = listing.split("\0\0");
    fn path(field: &str) -> Option<&Path> {
        field.strip_prefix("worktree ").map(Path::new)
    }
    let first = entries.next().and_then(|entry| entry.split('\0').next());
    first.and_then(path) == Some(primary)
        && entries.any(|entry| {
            let mut fields = entry.split('\0');
            fields.next().and_then(path) == Some(tree)
                && !fields.any(|field| field == "prunable" || field.starts_with("prunable "))
        })
}

pub(crate) fn provenance(project: &Path) -> Result<Value, Error> {
    let app = project
        .canonicalize()
        .map_err(|_| failure(2, "project directory does not exist"))?;
    if !app.is_dir() {
        return Err(failure(2, "project is not a directory"));
    }
    let worktree = git(&app, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    let mut repo = app.clone();
    let mut branch = None;
    let mut commit = None;
    let mut dirty = None;
    if let Some(dir) = &worktree {
        let trees = git(dir, &["worktree", "list", "--porcelain", "-z"])
            .ok_or_else(|| failure(3, "cannot identify primary worktree"))?;
        repo = trees
            .split('\0')
            .next()
            .and_then(|s| s.strip_prefix("worktree "))
            .map(PathBuf::from)
            .ok_or_else(|| failure(3, "invalid worktree list"))?;
        branch = git(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
        commit = git(dir, &["rev-parse", "--verify", "HEAD"]);
        dirty =
            git(dir, &["status", "--porcelain", "--untracked-files=normal"]).map(|s| !s.is_empty());
    }
    let project_id = ProjectId::from_primary_root_bytes(repo.as_os_str().as_bytes());
    let relative = app
        .strip_prefix(worktree.as_ref().unwrap_or(&app))
        .map_err(io)?;
    Ok(
        json!({"projectId":project_id,"projectRoot":repo,"app":relative,"worktree":worktree,
        "branch":branch,"commit":commit,"dirty":dirty}),
    )
}

// A project owns one display name. Concurrent first captures use the same winner.
fn project_name(directory: &Path, repo: &Path) -> Result<String, Error> {
    let record = directory.join("project.json");
    let load = || -> Result<String, Error> {
        read(&record)?["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| failure(3, "invalid archived project name"))
    };
    if record.try_exists().map_err(io)? {
        return load();
    }
    let manifest = read(&repo.join("package.json")).ok();
    let name = manifest
        .as_ref()
        .and_then(|m| m["name"].as_str())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .or_else(|| repo.file_name().and_then(|n| n.to_str()))
        .unwrap_or("Unnamed project");
    let staged = tempfile::NamedTempFile::new_in(directory).map_err(io)?;
    serde_json::to_writer(staged.as_file(), &json!({ "name": name })).map_err(io)?;
    match staged.persist_noclobber(&record) {
        Ok(_) => Ok(name.to_owned()),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => load(),
        Err(e) => Err(io(e)),
    }
}

// A legacy OUTPUT is a live pointer. Completed runs stay in the home archive.
fn link_to(source: &Path, dest: &Path) -> Result<(), Error> {
    let parent = dest
        .parent()
        .ok_or_else(|| failure(2, "invalid output path"))?;
    let stage = tempfile::tempdir_in(parent).map_err(io)?;
    let link = stage.path().join("link");
    symlink(source, &link).map_err(io)?;
    fs::rename(link, dest).map_err(io)
}

fn expose(out: &Path, dest: &Path, archive: &Path) -> Result<(), Error> {
    let parent = dest
        .parent()
        .ok_or_else(|| failure(2, "invalid output path"))?;
    fs::create_dir_all(parent).map_err(io)?;
    if dest.is_symlink() && fs::read_link(dest).map_err(io)?.starts_with(archive) || !dest.exists()
    {
        return link_to(out, dest);
    }
    // Older versions created real directories. Preserve unrelated files.
    for entry in fs::read_dir(out).map_err(io)? {
        let entry = entry.map_err(io)?;
        link_to(&entry.path(), &dest.join(entry.file_name()))?;
    }
    Ok(())
}

pub(crate) fn capture(
    project: &Path,
    manifest: &Path,
    alias: Option<&Path>,
    action: Capture<'_>,
) -> Reply {
    let metadata = provenance(project)?;
    let home = root()?;
    let archive = home.join("projects");
    let alias = alias.map(std::path::absolute).transpose().map_err(io)?;
    if let Some(dest) = &alias {
        let parent = dest
            .parent()
            .ok_or_else(|| failure(2, "invalid output path"))?;
        fs::create_dir_all(parent).map_err(io)?;
        let parent = parent.canonicalize().map_err(io)?;
        let name = dest
            .file_name()
            .ok_or_else(|| failure(2, "invalid output path"))?;
        let resolved = parent.join(name);
        if resolved.starts_with(&home)
            || home.starts_with(&resolved)
            || project.canonicalize().map_err(io)?.starts_with(&resolved)
        {
            return Err(failure(2, "use a separate output directory or omit OUTPUT"));
        }
        if matches!(action, Capture::Replay(..)) && dest.symlink_metadata().is_ok() {
            return Err(failure(2, "use a new output directory"));
        }
        if dest.is_symlink() && !fs::read_link(dest).map_err(io)?.starts_with(&archive) {
            return Err(failure(2, "output symlink does not belong to dui"));
        }
        if dest.exists() && !dest.is_dir() {
            return Err(failure(2, "output must be a directory"));
        }
    }
    let result = publish(metadata, |staged| match action {
        Capture::Run { force, inventory } => {
            let reply = host::run_with_options(project, manifest, staged, force);
            match (reply, inventory) {
                (Ok(mut report), Some(inventory)) => {
                    crate::route_inventory::attach_to_runtime_archive(
                        staged,
                        inventory,
                        &mut report,
                    )?;
                    Ok(report)
                }
                (Err((5, mut report)), Some(inventory)) => {
                    crate::route_inventory::attach_to_runtime_archive(
                        staged,
                        inventory,
                        &mut report,
                    )?;
                    Err((5, report))
                }
                (reply, _) => reply,
            }
        }
        Capture::Replay(plan, port) => replay::run(project, manifest, plan, staged, port),
        Capture::Exercise(port) => analysis::exercise(project, manifest, staged, port),
    });
    let report = match &result {
        Ok(body) | Err((5, body)) => body,
        Err(_) => return result,
    };
    if let Some(dest) = alias {
        let out = Path::new(
            report["output"]
                .as_str()
                .ok_or_else(|| failure(3, "missing archive path"))?,
        );
        expose(out, &dest, &archive).map_err(|(_, err)| (3, json!({"error":err,"output":out})))?;
    }
    result
}

/// The file in a staging directory that names the process writing it.
const OWNER: &str = ".owner";
/// A staging directory without an owner file is left alone for this long (a run may have
/// just created it).
const UNOWNED_GRACE: std::time::Duration = std::time::Duration::from_secs(3600);

fn process_alive(pid: u32) -> bool {
    pid == std::process::id()
        || Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
}

/// Remove `.pending-*` directories left by runs that were killed: their owner process is gone,
/// or they have no owner file and are older than an hour. Returns how many were removed.
pub(crate) fn remove_abandoned_staging(runs: &Path) -> usize {
    let Ok(entries) = fs::read_dir(runs) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_name().to_string_lossy().starts_with(".pending-") || !path.is_dir() {
            continue;
        }
        let abandoned = match fs::read_to_string(path.join(OWNER)) {
            Ok(owner) => owner.trim().parse().is_ok_and(|pid| !process_alive(pid)),
            Err(_) => entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > UNOWNED_GRACE),
        };
        if abandoned && fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub(crate) fn publish(mut metadata: Value, write: impl FnOnce(&Path) -> Reply) -> Reply {
    let home = root()?;
    let archive = home.join("projects");
    let id = metadata["projectId"]
        .as_str()
        .ok_or_else(|| failure(3, "missing project id"))?;
    let directory = archive.join(id);
    let runs = directory.join("runs");
    fs::create_dir_all(&runs).map_err(io)?;
    remove_abandoned_staging(&runs);
    let stage = tempfile::Builder::new()
        .prefix(".pending-")
        .tempdir_in(&runs)
        .map_err(io)?;
    fs::write(stage.path().join(OWNER), std::process::id().to_string()).map_err(io)?;
    let _staged = crate::interrupt::remove_on_interrupt(stage.path());
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io)?
        .as_millis();
    let suffix = stage
        .path()
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix(".pending-"))
        .ok_or_else(|| failure(3, "invalid temporary directory"))?;
    let snapshot = format!("{stamp:016}-{suffix}");
    let out = runs.join(&snapshot);
    let staged = stage.path().join("artifacts");
    let result = write(&staged);
    let (mut report, partial) = match result {
        Ok(report) => (report, false),
        Err((5, report)) => (report, true),
        Err(e) => return Err(e),
    };
    let repo = Path::new(
        metadata["projectRoot"]
            .as_str()
            .ok_or_else(|| failure(3, "missing project root"))?,
    );
    metadata["projectName"] = json!(project_name(&directory, repo)?);
    metadata["id"] = json!(snapshot);
    metadata["timestampMs"] = json!(stamp as u64);
    metadata["duiVersion"] = json!(crate::update::VERSION);
    analysis::store(&staged.join("snapshot.json"), &metadata)?;
    fs::rename(&staged, &out).map_err(io)?;
    let (mut store, _) = crate::sqlite_store::SqliteStore::open(&home).map_err(io)?;
    store.import_run_dir(&out).map_err(io)?;
    report["snapshot"] = metadata;
    report["output"] = json!(out);
    if partial {
        Err((5, report))
    } else {
        Ok(report)
    }
}

/// Records the name of each archived project whose directory is that of its root.
fn name_projects(archive: &Path) -> Result<(), (u8, Value)> {
    for project in fs::read_dir(archive).map_err(io)? {
        let directory = project.map_err(io)?.path();
        let path = directory.join("runs");
        if !path.is_dir() {
            continue;
        }
        for entry in fs::read_dir(path).map_err(io)? {
            let entry = entry.map_err(io)?;
            if entry.file_name().as_bytes().starts_with(b".")
                || !entry.file_type().map_err(io)?.is_dir()
            {
                continue;
            }
            if let Ok(meta) = read(&entry.path().join("snapshot.json"))
                && let Some(root_path) = meta["projectRoot"].as_str()
            {
                let id = ProjectId::from_primary_root_bytes(root_path.as_bytes());
                if directory.file_name().and_then(|n| n.to_str()) == Some(id.as_str())
                    && !directory.join("project.json").try_exists().map_err(io)?
                {
                    project_name(&directory, Path::new(root_path))?;
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn history() -> Reply {
    history_in(&root()?)
}

fn history_in(home: &Path) -> Reply {
    use dui_core::storage::{RunFilter, RunRepository, WorkspaceRepository};

    let archive = home.join("projects");
    fs::create_dir_all(&archive).map_err(io)?;
    name_projects(&archive)?;

    let (mut store, _) = crate::sqlite_store::SqliteStore::open(home).map_err(io)?;
    let import = store.import_disk_archive(&archive).map_err(io)?;

    let (summaries, damaged) = store
        .list_readable_runs(&RunFilter::default())
        .map_err(io)?;
    let mut runs = Vec::with_capacity(summaries.len());
    for summary in summaries {
        let run = &summary.run;
        let project = store
            .get_project(run.project_id())
            .map_err(io)?
            .ok_or_else(|| failure(3, "missing project in sqlite store"))?;
        let worktree = store
            .get_worktree(run.worktree_id())
            .map_err(io)?
            .ok_or_else(|| failure(3, "missing worktree in sqlite store"))?;
        let out = archive
            .join(run.project_id().as_str())
            .join("runs")
            .join(run.id().as_str());
        let mut entry = json!({
            "projectId": run.project_id().as_str(),
            "projectName": project.display_name(),
            "projectRoot": project.primary_root(),
            "app": worktree.app_relative(),
            "worktree": worktree.path(),
            "branch": summary.branch,
            "commit": summary.commit_sha,
            "dirty": summary.dirty,
            "id": run.id().as_str(),
            "timestampMs": run.created_at_ms(),
            "output": out,
        });
        // A run whose report cannot be read must at least load from the store.
        if !read(&out.join("report.json")).is_ok_and(|report| report["cells"].is_array())
            && let Err(error) = store.load_run(run.id())
        {
            entry["unreadable"] = json!(error.to_string());
        }
        runs.push(entry);
    }
    runs.extend(damaged.into_iter().chain(import.unreadable).map(|run| {
        json!({
            "projectId": run.project_id,
            "id": run.id,
            "output": archive.join(&run.project_id).join("runs").join(&run.id),
            "unreadable": run.reason,
        })
    }));
    Ok(json!({"snapshots": runs}))
}

/// Imports one run as the store does, from the files an archive holds.
#[cfg(test)]
pub(crate) fn import_run(
    store: &mut dui_storage::SqliteStore,
    snapshot: &Value,
    report: &Value,
    graph: &Value,
) -> dui_core::model::RunId {
    let dir = tempfile::tempdir().expect("run directory");
    for (name, document) in [("snapshot", snapshot), ("report", report), ("graph", graph)] {
        fs::write(
            dir.path().join(format!("{name}.json")),
            document.to_string(),
        )
        .expect(name);
    }
    assert!(store.import_run_dir(dir.path()).expect("import"));
    dui_core::model::RunId::parse(snapshot["id"].as_str().expect("run id")).expect("run id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::storage::{RunFilter, RunRepository};

    #[test]
    fn abandoned_staging_is_removed_and_live_staging_is_kept() {
        let runs = tempfile::tempdir().expect("runs");
        let stage = |name: &str, owner: Option<String>| {
            let dir = runs.path().join(name);
            fs::create_dir_all(dir.join("artifacts")).expect("stage");
            if let Some(owner) = owner {
                fs::write(dir.join(OWNER), owner).expect("owner");
            }
            dir
        };
        // A process id that is not running: one past the highest id the system has handed out
        // is not guaranteed, so pick an id far above any default pid_max.
        let dead = stage(".pending-dead", Some("4194302".into()));
        let live = stage(".pending-live", Some(std::process::id().to_string()));
        let fresh = stage(".pending-fresh", None);
        let published = runs.path().join("0001-run");
        fs::create_dir_all(&published).expect("run");
        assert_eq!(remove_abandoned_staging(runs.path()), 1);
        assert!(!dead.exists());
        assert!(live.exists() && fresh.exists() && published.exists());
    }

    /// Archives a run as a capture leaves it on disk; the answer is its directory.
    fn archived_run(home: &Path, project_root: &str, id: &str, timestamp: i64) -> PathBuf {
        let project = ProjectId::from_primary_root_bytes(project_root.as_bytes());
        let directory = home.join("projects").join(project.as_str());
        let run = directory.join("runs").join(id);
        fs::create_dir_all(&run).expect("run");
        let snapshot = json!({
            "id": id, "projectId": project.as_str(), "projectName": "demo",
            "projectRoot": project_root, "worktree": project_root, "app": "", "branch": "main",
            "commit": "abcdef123456", "dirty": false, "timestampMs": timestamp,
        });
        let report = json!({"os": "macos", "cells": [{
            "path": "/", "scenario": "default", "state": "s0", "width": 1280, "planIndex": 0,
            "status": "unverified", "reason": "not captured",
        }]});
        fs::write(run.join("snapshot.json"), snapshot.to_string()).expect("snapshot");
        fs::write(run.join("report.json"), report.to_string()).expect("report");
        run
    }

    #[test]
    fn history_shows_the_other_runs_beside_an_unreadable_one() {
        let home = tempfile::tempdir().expect("home");
        let home = home.path();
        let lost = archived_run(home, "/repo/a", "0001-lost", 1000);
        archived_run(home, "/repo/a", "0002-good", 2000);
        let listed = |body: &Value| -> Vec<(String, bool)> {
            body["snapshots"]
                .as_array()
                .expect("snapshots")
                .iter()
                .map(|run| {
                    let unreadable = run["unreadable"].as_str().is_some_and(|r| !r.is_empty());
                    (run["id"].as_str().expect("id").to_owned(), unreadable)
                })
                .collect()
        };
        assert_eq!(
            listed(&history_in(home).expect("history")),
            [("0002-good".into(), false), ("0001-lost".into(), false)]
        );

        // The store's copy of one run is damaged and its report is gone.
        fs::remove_file(lost.join("report.json")).expect("remove");
        let database = rusqlite::Connection::open(home.join("dui.db")).expect("database");
        database
            .execute("UPDATE screens SET origin_json = '{}'", [])
            .expect("damage");
        drop(database);
        // Two runs the store never read: a cut-off report and a cut-off snapshot.
        let cut = archived_run(home, "/repo/b", "0003-cut", 3000);
        fs::write(cut.join("report.json"), "{\"cells\": [").expect("cut");
        let blank = archived_run(home, "/repo/b", "0004-blank", 4000);
        fs::write(blank.join("snapshot.json"), "").expect("blank");
        archived_run(home, "/repo/b", "0005-good", 5000);

        let body = history_in(home).expect("history");
        assert_eq!(
            listed(&body),
            [
                ("0005-good".into(), false),
                ("0002-good".into(), false),
                ("0001-lost".into(), true),
                ("0003-cut".into(), true),
                ("0004-blank".into(), true),
            ]
        );
        assert_eq!(body["snapshots"][3]["output"], json!(cut));
    }

    #[test]
    fn history_shows_the_runs_of_a_project_with_a_damaged_name() {
        let home = tempfile::tempdir().expect("home");
        let run = archived_run(home.path(), "/repo/a", "0001-good", 1000);
        let record = run
            .ancestors()
            .nth(2)
            .expect("project")
            .join("project.json");
        fs::write(record, "{").expect("damage");
        let body = history_in(home.path()).expect("history");
        assert_eq!(body["snapshots"][0]["projectName"], "demo");
    }

    #[test]
    fn project_name_survives_manifest_and_branch_changes() {
        let repo = tempfile::tempdir().unwrap();
        let archive = tempfile::tempdir().unwrap();
        let manifest = repo.path().join("package.json");
        fs::write(&manifest, r#"{"name":"@team/editor"}"#).unwrap();
        assert_eq!(
            project_name(archive.path(), repo.path()).unwrap(),
            "@team/editor"
        );
        fs::write(&manifest, r#"{"name":"another-branch"}"#).unwrap();
        assert_eq!(
            project_name(archive.path(), repo.path()).unwrap(),
            "@team/editor"
        );
    }

    #[test]
    fn linked_builds_require_a_live_entry_in_the_same_repository() {
        let listing = concat!(
            "worktree /primary\0HEAD a\0\0",
            "worktree /missing\0HEAD b\0prunable missing gitdir\0\0",
            "worktree /linked name\0HEAD c\0detached\0\0",
        );
        let primary = Path::new("/primary");
        let linked = Path::new("/linked name");
        assert!(lists_checkout(listing, primary, linked));
        assert!(!lists_checkout(listing, primary, Path::new("/missing")));
        assert!(!lists_checkout(listing, Path::new("/other"), linked));
    }

    #[test]
    fn captures_share_project_identity_across_worktrees_and_branch_switches() {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        fs::create_dir(&main).unwrap();
        let no_git = provenance(&main).unwrap();
        assert!(no_git["worktree"].is_null());
        git(&main, &["init", "-b", "main"]).unwrap();
        git(
            &main,
            &[
                "-c",
                "user.name=dui test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--allow-empty",
                "-m",
                "baseline",
            ],
        )
        .unwrap();
        let linked = tmp.path().join("feature");
        git(
            &main,
            &[
                "worktree",
                "add",
                "-b",
                "layout/new",
                linked.to_str().unwrap(),
            ],
        )
        .unwrap();
        let baseline = provenance(&main).unwrap();
        fs::write(linked.join("local.txt"), "uncommitted").unwrap();
        let feature = provenance(&linked).unwrap();
        assert_eq!(feature["projectId"], baseline["projectId"]);
        assert_ne!(feature["worktree"], baseline["worktree"]);
        assert_eq!(feature["commit"], baseline["commit"]);
        assert_eq!(feature["branch"], "layout/new");
        assert_eq!(feature["dirty"], true);
        git(&linked, &["checkout", "--detach"]).unwrap();
        let detached = provenance(&linked).unwrap();
        assert!(detached["branch"].is_null());
        assert_eq!(detached["projectId"], baseline["projectId"]);

        let home = tempfile::tempdir().unwrap();
        let (mut store, _) = dui_storage::SqliteStore::open(home.path()).unwrap();
        let mut snap_main = baseline.clone();
        snap_main["id"] = json!("0001-main");
        snap_main["projectName"] = json!("demo");
        snap_main["timestampMs"] = json!(1000);
        let mut snap_feat = feature.clone();
        snap_feat["id"] = json!("0002-feat");
        snap_feat["projectName"] = json!("demo");
        snap_feat["timestampMs"] = json!(2000);
        let report = json!({"os":"macos","cells":[{"path":"/","scenario":"default","state":"s0","width":1280,"planIndex":0,"status":"verified","image":"a.png"}]});
        let graph = json!({"nodes":[],"edges":[]});
        for snapshot in [&snap_main, &snap_feat] {
            import_run(&mut store, snapshot, &report, &graph);
        }
        let runs = store.list_runs(&RunFilter::default()).unwrap();
        let [feature_run, main_run] = runs.as_slice() else {
            panic!("two runs: {runs:?}");
        };
        assert_eq!(feature_run.run.project_id(), main_run.run.project_id());
        assert_ne!(feature_run.run.worktree_id(), main_run.run.worktree_id());
        let listed = store
            .list_runs(&RunFilter {
                project_id: Some(main_run.run.project_id().clone()),
                branch: Some("layout/new".into()),
                ..RunFilter::default()
            })
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].run.id().as_str(), "0002-feat");
    }
}
