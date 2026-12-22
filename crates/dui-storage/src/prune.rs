//! Owns removing old map runs and the blobs nothing refers to.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::RunKind,
    storage::{ArtifactStore, StoreResult},
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

impl SqliteStore {
    /// Applies evidence-free map-run retention, then removes unreferenced blobs. When
    /// `max_bytes` is specified, evicts oldest cache-only entries until total blob storage is
    /// within `max_bytes` while keeping every blob referenced by a listed run intact.
    pub fn prune(&mut self, max_bytes: Option<u64>, map_run_keep: usize) -> StoreResult<Value> {
        let (removed_runs, removed_run_bytes, protected_map_runs) =
            self.prune_archived_map_runs(map_run_keep)?;
        let mut removed_blobs: u64 = 0;
        let mut freed_bytes: u64 = removed_run_bytes;

        let unreferenced = self.unreferenced_blobs()?;
        for id in unreferenced {
            let size = fs::metadata(self.blob_path(&id))
                .map(|m| m.len())
                .unwrap_or(0);
            self.delete_blob(&id)?;
            removed_blobs += 1;
            freed_bytes += size;
        }

        // Also remove any stray files in `blobs_dir` not tracked in `image_blobs`.
        if let Ok(entries) = fs::read_dir(&self.blobs_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("png") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let tracked: Option<i64> = self
                    .conn
                    .query_row(
                        "SELECT 1 FROM image_blobs WHERE id = ?1",
                        params![stem],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(db_err)?;
                if tracked.is_none() {
                    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    if fs::remove_file(&path).is_ok() {
                        removed_blobs += 1;
                        freed_bytes += size;
                    }
                }
            }
        }

        if let Some(limit) = max_bytes {
            let mut total = self.total_blob_bytes()?;
            if total > limit {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT cache_key, image_blob_id FROM cache_entries
                         WHERE image_blob_id IS NOT NULL
                           AND image_blob_id NOT IN (SELECT image_blob_id FROM cells WHERE image_blob_id IS NOT NULL)
                         ORDER BY last_hit_at_ms ASC",
                    )
                    .map_err(db_err)?;
                let candidates: Vec<(String, String)> = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(db_err)?
                    .collect::<Result<_, _>>()
                    .map_err(db_err)?;
                drop(stmt);

                for (cache_key, _blob_id) in candidates {
                    if total <= limit {
                        break;
                    }
                    self.conn
                        .execute(
                            "DELETE FROM cache_entries WHERE cache_key = ?1",
                            params![cache_key],
                        )
                        .map_err(db_err)?;
                    for id in self.unreferenced_blobs()? {
                        let size = fs::metadata(self.blob_path(&id))
                            .map(|m| m.len())
                            .unwrap_or(0);
                        self.delete_blob(&id)?;
                        removed_blobs += 1;
                        freed_bytes += size;
                        total = total.saturating_sub(size);
                    }
                }
            }
        }

        let remaining_blobs: u64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM image_blobs", [], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(db_err)? as u64;
        let remaining_bytes = self.total_blob_bytes()?;
        Ok(json!({
            "removedBlobs": removed_blobs,
            "removedRuns": removed_runs,
            "removedRunBytes": removed_run_bytes,
            "protectedMapRuns": protected_map_runs,
            "mapRunKeepPerBranch": map_run_keep,
            "freedBytes": freed_bytes,
            "remainingBlobs": remaining_blobs,
            "remainingBytes": remaining_bytes,
        }))
    }

    /// Deletes evidence-free capture rows and archive directories beyond the newest
    /// `keep` runs in each project/branch group. Runs referenced by comments, live saves,
    /// or any imported cell are never candidates.
    fn prune_archived_map_runs(&mut self, keep: usize) -> StoreResult<(u64, u64, u64)> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT r.id, r.project_id, r.kind_json, r.created_at_ms,
                        COALESCE(r.branch, w.branch)
                 FROM runs r
                 INNER JOIN worktrees w ON w.id = r.worktree_id
                 ORDER BY r.project_id ASC, COALESCE(r.branch, w.branch) ASC,
                          r.created_at_ms DESC, r.id DESC",
            )
            .map_err(db_err)?;
        let rows: Vec<(String, String, String, i64, Option<String>)> = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(db_err)?
            .collect::<Result<_, _>>()
            .map_err(db_err)?;
        drop(stmt);

        let mut protected = BTreeSet::new();
        let mut comment_stmt = self
            .conn
            .prepare("SELECT DISTINCT run_id FROM comments")
            .map_err(db_err)?;
        let commented: Vec<String> = comment_stmt
            .query_map([], |r| r.get(0))
            .map_err(db_err)?
            .collect::<Result<_, _>>()
            .map_err(db_err)?;
        drop(comment_stmt);
        protected.extend(commented);

        let mut groups: BTreeMap<(String, String), Vec<(String, RunKind)>> = BTreeMap::new();
        for (run_id, project_id, kind_json, _created, branch) in rows {
            let kind: RunKind = serde_json::from_str(&kind_json).map_err(db_err)?;
            if let RunKind::LiveSave { source_run, .. } = &kind {
                protected.insert(source_run.as_str().to_owned());
            }
            groups
                .entry((project_id, branch.unwrap_or_default()))
                .or_default()
                .push((run_id, kind));
        }

        let mut candidates = Vec::new();
        let mut protected_map_runs = 0u64;
        for ((project, _branch), runs) in groups {
            for (index, (run_id, kind)) in runs.into_iter().enumerate() {
                if kind != RunKind::Capture {
                    continue;
                }
                let has_cells: Option<i64> = self
                    .conn
                    .query_row(
                        "SELECT 1 FROM cells WHERE run_id = ?1 LIMIT 1",
                        params![run_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(db_err)?;
                let referenced = protected.contains(&run_id) || has_cells.is_some();
                if referenced {
                    if index >= keep {
                        protected_map_runs += 1;
                    }
                    continue;
                }
                if index >= keep {
                    candidates.push((project.clone(), run_id));
                }
            }
        }

        let home = self
            .blobs_dir
            .parent()
            .ok_or_else(|| db_err("dui home has no parent"))?
            .to_path_buf();
        let mut removals = Vec::new();
        for (project_id, run_id) in candidates {
            let safe_name = !run_id.is_empty()
                && run_id != "."
                && run_id != ".."
                && !run_id.contains('/')
                && !run_id.contains('\\')
                && !run_id.contains('\0');
            let dir = safe_name.then(|| {
                home.join("projects")
                    .join(project_id)
                    .join("runs")
                    .join(&run_id)
            });
            let Some(dir) = dir else {
                continue;
            };
            if !archived_evidence_free_map(&dir) {
                continue;
            }
            let bytes = if dir.is_dir() {
                directory_size(&dir)?
            } else {
                0
            };
            removals.push((run_id, Some(dir), bytes));
        }

        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err)?;
        for (run_id, _, _) in &removals {
            for table in ["run_states", "run_screens", "edges", "cells"] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE run_id = ?1"),
                    params![run_id],
                )
                .map_err(db_err)?;
            }
            tx.execute("DELETE FROM runs WHERE id = ?1", params![run_id])
                .map_err(db_err)?;
        }
        tx.commit().map_err(db_err)?;

        let mut removed_runs = 0u64;
        let mut removed_run_bytes = 0u64;
        for (_run_id, dir, bytes) in removals {
            if let Some(path) = dir
                && path.exists()
            {
                fs::remove_dir_all(&path).map_err(db_err)?;
            }
            removed_runs += 1;
            removed_run_bytes += bytes;
        }
        Ok((removed_runs, removed_run_bytes, protected_map_runs))
    }
}

fn archived_evidence_free_map(dir: &Path) -> bool {
    let Ok(bytes) = fs::read(dir.join("report.json")) else {
        return false;
    };
    let Ok(report) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    let no_browser = matches!(report.get("browser"), None | Some(Value::Null));
    let no_cells = report["cells"].as_array().is_some_and(Vec::is_empty);
    no_browser && no_cells
}

fn directory_size(path: &Path) -> StoreResult<u64> {
    let metadata = fs::symlink_metadata(path).map_err(db_err)?;
    if !metadata.is_dir() {
        return Ok(metadata.len());
    }
    let mut total = 0u64;
    for entry in fs::read_dir(path).map_err(db_err)? {
        let entry = entry.map_err(db_err)?;
        total = total.saturating_add(directory_size(&entry.path())?);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::directory_size;
    use crate::{SqliteStore, test_support::write_sample_disk_run};
    use dui_core::{
        model::{Comment, CommentTarget, ProjectId, RunId, Screen, ScreenOrigin},
        storage::{CommentRepository, RunRepository},
    };
    use serde_json::json;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn write_sample_map_run(
        projects_dir: &Path,
        project_root: &str,
        branch: Option<&str>,
        run_id: &str,
        ts: i64,
        live_source: Option<&str>,
    ) -> PathBuf {
        let pid = ProjectId::from_primary_root_bytes(project_root.as_bytes());
        let project_dir = projects_dir.join(pid.as_str());
        let run_dir = project_dir.join("runs").join(run_id);
        fs::create_dir_all(&run_dir).unwrap();
        fs::write(
            project_dir.join("project.json"),
            json!({"name": "map-project"}).to_string(),
        )
        .unwrap();
        fs::write(
            run_dir.join("snapshot.json"),
            json!({
                "id": run_id,
                "projectId": pid.as_str(),
                "projectName": "map-project",
                "projectRoot": project_root,
                "worktree": project_root,
                "app": "",
                "branch": branch,
                "commit": "abcdef123456",
                "dirty": false,
                "timestampMs": ts
            })
            .to_string(),
        )
        .unwrap();
        let mut report = json!({
            "os": "macos",
            "sourceFiles": ["src/App.tsx"],
            "cells": []
        });
        if let Some(source) = live_source {
            report["live"] = json!({
                "sourceRun": source,
                "sourceCell": {"state": "state-0", "width": 1280},
                "revision": 1
            });
        }
        fs::write(run_dir.join("report.json"), report.to_string()).unwrap();
        fs::write(
            run_dir.join("graph.json"),
            json!({"nodes": [], "edges": []}).to_string(),
        )
        .unwrap();
        fs::write(
            run_dir.join("source-model.json"),
            json!({"files": []}).to_string(),
        )
        .unwrap();
        run_dir
    }

    #[test]
    fn prune_keeps_referenced_and_listed_runs_while_removing_old_map_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let root = "/repo/retention";
        let commented =
            write_sample_map_run(&projects, root, Some("main"), "0001-commented", 1000, None);
        let captured = write_sample_disk_run(
            &projects,
            root,
            "map-project",
            Some("main"),
            "0002-captured",
            2000,
        );
        let live_source = write_sample_map_run(
            &projects,
            root,
            Some("main"),
            "0003-live-source",
            3000,
            None,
        );
        let old = write_sample_map_run(&projects, root, Some("main"), "0004-old-map", 4000, None);
        let _live = write_sample_map_run(
            &projects,
            root,
            Some("main"),
            "0005-live",
            5000,
            Some("0003-live-source"),
        );
        let newest = write_sample_map_run(&projects, root, Some("main"), "0006-newest", 6000, None);

        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(store.import_disk_archive(&projects).unwrap(), 6);
        let project_id = ProjectId::from_primary_root_bytes(root.as_bytes());
        let screen = Screen::new("/", ScreenOrigin::Entry).unwrap();
        let comment = Comment::open(
            project_id,
            RunId::parse("0001-commented").unwrap(),
            CommentTarget::Screen {
                screen_id: screen.id().clone(),
            },
            "tester",
            "keep this run",
            7000,
        )
        .unwrap();
        store.upsert_comment(&comment).unwrap();

        let old_bytes = directory_size(&old).unwrap();
        let result = store.prune(None, 1).unwrap();
        assert_eq!(result["removedRuns"], 1);
        assert_eq!(result["removedRunBytes"], old_bytes);
        assert_eq!(result["freedBytes"], old_bytes);
        assert!(result["protectedMapRuns"].as_u64().unwrap() >= 2);

        assert!(commented.is_dir(), "comment-referenced run must remain");
        assert!(captured.is_dir(), "run with listed cells must remain");
        assert!(live_source.is_dir(), "live-save source run must remain");
        assert!(!old.exists(), "unreferenced old map run is removed");
        assert!(newest.is_dir(), "newest run in the branch is retained");
        assert!(
            store
                .load_run(&RunId::parse("0004-old-map").unwrap())
                .unwrap()
                .is_none(),
            "removed run metadata must not remain listed"
        );
    }

    #[test]
    fn prune_reports_zero_bytes_when_every_old_map_run_is_protected() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let root = "/repo/protected-retention";
        let kept = write_sample_map_run(&projects, root, Some("main"), "0001-kept", 1000, None);
        let newest = write_sample_map_run(&projects, root, Some("main"), "0002-newest", 2000, None);
        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(store.import_disk_archive(&projects).unwrap(), 2);
        let project_id = ProjectId::from_primary_root_bytes(root.as_bytes());
        let screen = Screen::new("/", ScreenOrigin::Entry).unwrap();
        let comment = Comment::open(
            project_id,
            RunId::parse("0001-kept").unwrap(),
            CommentTarget::Screen {
                screen_id: screen.id().clone(),
            },
            "tester",
            "protect",
            3000,
        )
        .unwrap();
        store.upsert_comment(&comment).unwrap();

        let result = store.prune(None, 1).unwrap();
        assert_eq!(result["removedRuns"], 0);
        assert_eq!(result["removedRunBytes"], 0);
        assert_eq!(result["freedBytes"], 0);
        assert!(kept.is_dir());
        assert!(newest.is_dir());
    }
}
