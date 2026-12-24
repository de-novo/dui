//! Owns removing old map runs and the blobs nothing refers to.

use super::{
    SqliteStore,
    query::{column, db_err, exists, json_column, rows},
};
use dui_core::{
    model::{BlobId, RunKind},
    storage::{ArtifactStore, StoreResult},
};
use rusqlite::{TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

/// How many blobs were removed, and the bytes they took.
#[derive(Default)]
struct Freed {
    blobs: u64,
    bytes: u64,
}

struct PrunedMapRuns {
    removed: u64,
    removed_bytes: u64,
    /// Old map runs that stay because something refers to them.
    protected: u64,
}

/// An evidence-free run directory that is no longer retained.
struct ExpiredRun {
    id: String,
    dir: PathBuf,
    bytes: u64,
}

impl SqliteStore {
    /// Applies evidence-free map-run retention, then removes unreferenced blobs. When
    /// `max_bytes` is specified, evicts oldest cache-only entries until total blob storage is
    /// within `max_bytes` while keeping every blob referenced by a listed run intact.
    pub fn prune(&mut self, max_bytes: Option<u64>, map_run_keep: usize) -> StoreResult<Value> {
        let runs = self.prune_archived_map_runs(map_run_keep)?;
        let mut freed = Freed::default();
        self.delete_unreferenced_blobs(&mut freed)?;
        self.delete_untracked_blob_files(&mut freed)?;
        if let Some(limit) = max_bytes {
            self.evict_cache_entries(limit, &mut freed)?;
        }

        let remaining_blobs: u64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM image_blobs", [], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(db_err)? as u64;
        let remaining_bytes = self.total_blob_bytes()?;
        Ok(json!({
            "removedBlobs": freed.blobs,
            "removedRuns": runs.removed,
            "removedRunBytes": runs.removed_bytes,
            "protectedMapRuns": runs.protected,
            "mapRunKeepPerBranch": map_run_keep,
            "freedBytes": runs.removed_bytes + freed.bytes,
            "remainingBlobs": remaining_blobs,
            "remainingBytes": remaining_bytes,
        }))
    }

    fn delete_unreferenced_blobs(&mut self, freed: &mut Freed) -> StoreResult<()> {
        for id in self.unreferenced_blobs()? {
            let size = file_size(&self.blob_path(&id));
            self.delete_blob(&id)?;
            freed.blobs += 1;
            freed.bytes += size;
        }
        Ok(())
    }

    /// Removes images in the blob directory that the database does not know.
    fn delete_untracked_blob_files(&self, freed: &mut Freed) -> StoreResult<()> {
        let Ok(entries) = fs::read_dir(&self.blobs_dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("png") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let tracked = "SELECT 1 FROM image_blobs WHERE id = ?1";
            if exists(&self.conn, tracked, params![stem])? {
                continue;
            }
            let size = file_size(&path);
            if fs::remove_file(&path).is_ok() {
                freed.blobs += 1;
                freed.bytes += size;
            }
        }
        Ok(())
    }

    fn evict_cache_entries(&mut self, limit: u64, freed: &mut Freed) -> StoreResult<()> {
        let total = self.total_blob_bytes()?;
        if total <= limit {
            return Ok(());
        }
        let oldest_first: Vec<String> = rows(
            &self.conn,
            "SELECT cache_key FROM cache_entries
             WHERE image_blob_id IS NOT NULL
               AND image_blob_id NOT IN (SELECT image_blob_id FROM cells WHERE image_blob_id IS NOT NULL)
             ORDER BY last_hit_at_ms ASC",
            [],
            |row| column(row, 0),
        )?;
        let freed_before = freed.bytes;
        for cache_key in oldest_first {
            if total.saturating_sub(freed.bytes - freed_before) <= limit {
                break;
            }
            self.conn
                .execute(
                    "DELETE FROM cache_entries WHERE cache_key = ?1",
                    params![cache_key],
                )
                .map_err(db_err)?;
            self.delete_unreferenced_blobs(freed)?;
        }
        Ok(())
    }

    pub(crate) fn total_blob_bytes(&self) -> StoreResult<u64> {
        let ids = rows(&self.conn, "SELECT id FROM image_blobs", [], |row| {
            BlobId::parse(column::<String>(row, 0)?).map_err(db_err)
        })?;
        let mut total = 0u64;
        for id in ids {
            total += file_size(&self.blob_path(&id));
        }
        Ok(total)
    }

    /// Deletes evidence-free capture rows and archive directories beyond the newest
    /// `keep` runs in each project/branch group. Runs referenced by comments, live saves,
    /// or any imported cell are never candidates.
    fn prune_archived_map_runs(&mut self, keep: usize) -> StoreResult<PrunedMapRuns> {
        let (expired, protected) = self.expired_map_runs(keep)?;
        self.delete_run_records(&expired)?;
        let mut pruned = PrunedMapRuns {
            removed: 0,
            removed_bytes: 0,
            protected,
        };
        for run in expired {
            if run.dir.exists() {
                fs::remove_dir_all(&run.dir).map_err(db_err)?;
            }
            pruned.removed += 1;
            pruned.removed_bytes += run.bytes;
        }
        Ok(pruned)
    }

    /// Returns the runs to remove, and how many old map runs something still refers to.
    fn expired_map_runs(&self, keep: usize) -> StoreResult<(Vec<ExpiredRun>, u64)> {
        let runs: Vec<(String, String, RunKind, Option<String>)> = rows(
            &self.conn,
            "SELECT r.id, r.project_id, r.kind_json, COALESCE(r.branch, w.branch)
             FROM runs r
             INNER JOIN worktrees w ON w.id = r.worktree_id
             ORDER BY r.project_id ASC, COALESCE(r.branch, w.branch) ASC,
                      r.created_at_ms DESC, r.id DESC",
            [],
            |row| {
                Ok((
                    column(row, 0)?,
                    column(row, 1)?,
                    json_column(row, 2)?,
                    column(row, 3)?,
                ))
            },
        )?;
        let commented: Vec<String> = rows(
            &self.conn,
            "SELECT DISTINCT run_id FROM comments",
            [],
            |row| column(row, 0),
        )?;
        let mut referenced = BTreeSet::from_iter(commented);
        let mut groups: BTreeMap<(String, String), Vec<(String, RunKind)>> = BTreeMap::new();
        for (run_id, project_id, kind, branch) in runs {
            if let RunKind::LiveSave { source_run, .. } = &kind {
                referenced.insert(source_run.as_str().to_owned());
            }
            groups
                .entry((project_id, branch.unwrap_or_default()))
                .or_default()
                .push((run_id, kind));
        }

        let mut expired = Vec::new();
        let mut protected = 0;
        for ((project_id, _branch), runs) in groups {
            for (run_id, kind) in runs.into_iter().skip(keep) {
                if kind != RunKind::Capture {
                    continue;
                }
                let has_cells = "SELECT 1 FROM cells WHERE run_id = ?1 LIMIT 1";
                if referenced.contains(&run_id) || exists(&self.conn, has_cells, params![run_id])? {
                    protected += 1;
                } else {
                    expired.extend(self.evidence_free_run(&project_id, run_id)?);
                }
            }
        }
        Ok((expired, protected))
    }

    /// Finds the archive directory of a run, unless it holds evidence or cannot be named safely.
    fn evidence_free_run(&self, project_id: &str, id: String) -> StoreResult<Option<ExpiredRun>> {
        let home = self
            .blobs_dir
            .parent()
            .ok_or_else(|| db_err("dui home has no parent"))?;
        let safe_name =
            !id.is_empty() && id != "." && id != ".." && !id.contains(['/', '\\', '\0']);
        if !safe_name {
            return Ok(None);
        }
        let dir = home
            .join("projects")
            .join(project_id)
            .join("runs")
            .join(&id);
        if !archived_evidence_free_map(&dir) {
            return Ok(None);
        }
        let bytes = if dir.is_dir() {
            directory_size(&dir)?
        } else {
            0
        };
        Ok(Some(ExpiredRun { id, dir, bytes }))
    }

    fn delete_run_records(&mut self, runs: &[ExpiredRun]) -> StoreResult<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_err)?;
        for run in runs {
            for table in ["run_states", "run_screens", "edges", "cells"] {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE run_id = ?1"),
                    params![run.id],
                )
                .map_err(db_err)?;
            }
            tx.execute("DELETE FROM runs WHERE id = ?1", params![run.id])
                .map_err(db_err)?;
        }
        tx.commit().map_err(db_err)
    }
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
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
        assert_eq!(store.import_disk_archive(&projects).unwrap().imported, 6);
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
        assert_eq!(store.import_disk_archive(&projects).unwrap().imported, 2);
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
