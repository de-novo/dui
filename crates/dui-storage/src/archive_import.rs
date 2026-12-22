//! Owns importing archived run directories into the database.

use super::{SqliteStore, archived_run::ArchivedRunDir, query::db_err};
use dui_core::storage::{
    ArtifactStore, RunRepository, StoreError, StoreResult, WorkspaceRepository,
};
use std::{fs, io::ErrorKind, path::Path};

impl SqliteStore {
    /// Imports one archived run directory (`snapshot.json`, `report.json`, optional `graph.json`)
    /// into SQLite and content-addressed blobs. Returns `true` if newly imported, `false` if already present.
    pub fn import_run_dir(&mut self, run_dir: &Path) -> StoreResult<bool> {
        let archive = ArchivedRunDir::open(run_dir)?;
        if self.has_run(archive.run_id())? {
            return Ok(false);
        }
        let run = archive.read()?;
        self.upsert_project(&run.project)?;
        self.upsert_worktree(&run.worktree)?;
        self.put_commit(&run.commit)?;
        for (blob, bytes) in &run.images {
            self.put_blob(blob, bytes)?;
        }
        for evidence in &run.evidence {
            self.put_evidence(evidence)?;
        }
        match self.save_run(&run.aggregate) {
            Ok(()) => Ok(true),
            Err(StoreError::Conflict(_)) => Ok(false),
            Err(err) => Err(err),
        }
    }

    /// Scans `~/.dui/projects/<project_id>/runs/<run_id>` and imports any runs not yet in SQLite.
    pub fn import_disk_archive(&mut self, projects_dir: &Path) -> StoreResult<usize> {
        let entries = match fs::read_dir(projects_dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(db_err(err)),
        };
        let mut imported = 0;
        let mut run_dirs = Vec::new();
        for project in entries {
            let project_dir = project.map_err(db_err)?.path();
            let runs_dir = project_dir.join("runs");
            if !runs_dir.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&runs_dir).map_err(db_err)? {
                let entry = entry.map_err(db_err)?;
                let name = entry.file_name();
                if name.to_string_lossy().starts_with('.')
                    || !entry.file_type().map_err(db_err)?.is_dir()
                {
                    continue;
                }
                let path = entry.path();
                if path.join("snapshot.json").is_file() && path.join("report.json").is_file() {
                    run_dirs.push(path);
                }
            }
        }
        run_dirs.sort();
        for dir in run_dirs {
            if self.import_run_dir(&dir)? {
                imported += 1;
            }
        }
        Ok(imported)
    }
}

#[cfg(test)]
mod tests {
    use crate::{SqliteStore, test_support::write_sample_disk_run};
    use dui_core::{
        model::{RunId, Screen, ScreenOrigin},
        storage::{RunFilter, RunRepository},
    };
    use serde_json::json;
    use std::{fs, thread};

    #[test]
    fn imports_disk_history_and_restores_losslessly_after_database_deletion() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        write_sample_disk_run(
            &projects,
            "/repo/alpha",
            "alpha",
            Some("main"),
            "0001-a",
            1000,
        );
        write_sample_disk_run(
            &projects,
            "/repo/alpha",
            "alpha",
            Some("feat/ui"),
            "0002-b",
            2000,
        );

        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(store.import_disk_archive(&projects).unwrap(), 2);
        assert_eq!(store.import_disk_archive(&projects).unwrap(), 0);
        let before = store.list_runs(&RunFilter::default()).unwrap();
        assert_eq!(before.len(), 2);
        assert_eq!(before[0].project_name, "alpha");
        assert_eq!(before[0].branch.as_deref(), Some("feat/ui"));
        drop(store);

        // Delete the SQLite database files and verify full restoration from disk files.
        for file in ["dui.db", "dui.db-wal", "dui.db-shm"] {
            let _ = fs::remove_file(tmp.path().join(file));
        }
        let (mut restored, applied) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(applied, vec!["0001_initial", "0002_run_branch"]);
        assert_eq!(restored.import_disk_archive(&projects).unwrap(), 2);
        let after = restored.list_runs(&RunFilter::default()).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn concurrent_runs_do_not_corrupt_sqlite_database() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let dir_a = write_sample_disk_run(
            &projects,
            "/repo/conc",
            "conc",
            Some("main"),
            "0001-t1",
            1000,
        );
        let dir_b = write_sample_disk_run(
            &projects,
            "/repo/conc",
            "conc",
            Some("feat"),
            "0002-t2",
            2000,
        );
        let home_a = tmp.path().to_path_buf();
        let home_b = tmp.path().to_path_buf();

        // Pre-initialize schema once, then write concurrently from two threads.
        let _ = SqliteStore::open(tmp.path()).unwrap();

        let t1 = thread::spawn(move || {
            let (mut s, _) = SqliteStore::open(&home_a).unwrap();
            s.import_run_dir(&dir_a).unwrap()
        });
        let t2 = thread::spawn(move || {
            let (mut s, _) = SqliteStore::open(&home_b).unwrap();
            s.import_run_dir(&dir_b).unwrap()
        });
        assert!(t1.join().unwrap());
        assert!(t2.join().unwrap());

        let (store, _) = SqliteStore::open(tmp.path()).unwrap();
        let runs = store.list_runs(&RunFilter::default()).unwrap();
        assert_eq!(runs.len(), 2);
        assert!(
            store
                .load_run(&RunId::parse("0001-t1").unwrap())
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .load_run(&RunId::parse("0002-t2").unwrap())
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn imports_native_source_map_edges_into_sqlite() {
        let tmp = tempfile::tempdir().unwrap();
        let run_dir = tmp.path().join("projects/p1/runs/0001-native");
        fs::create_dir_all(&run_dir).unwrap();
        let home_decl = dui_core::model::capture::NativeSource {
            name: "Home".into(),
            source: "src/Routes.tsx".into(),
            line: std::num::NonZeroU32::new(10),
            project_scope: None,
            condition: None,
            dynamic: false,
        };
        let settings_decl = dui_core::model::capture::NativeSource {
            name: "Settings".into(),
            source: "src/Routes.tsx".into(),
            line: std::num::NonZeroU32::new(20),
            project_scope: None,
            condition: None,
            dynamic: false,
        };
        let home = Screen::new(
            "/",
            ScreenOrigin::Native {
                declaration: home_decl.clone(),
            },
        )
        .unwrap();
        let settings = Screen::new(
            "/settings",
            ScreenOrigin::Native {
                declaration: settings_decl.clone(),
            },
        )
        .unwrap();
        let discovery = json!({
            "kind": "native-source",
            "declared": 2,
            "resolvedRelations": 1,
            "unresolvedRelations": [],
            "limitations": [],
        });
        fs::write(
            run_dir.join("snapshot.json"),
            serde_json::to_vec(&json!({
                "id": "0001-native",
                "projectRoot": "/repo/native-app",
                "projectName": "native-app",
                "timestampMs": 1000,
                "dirty": false,
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            run_dir.join("report.json"),
            serde_json::to_vec(&json!({
                "screenDiscovery": discovery,
                "sourceFiles": ["src/Routes.tsx", "src/Home.tsx"],
                "cells": [],
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            run_dir.join("graph.json"),
            serde_json::to_vec(&json!({
                "nodes": [
                    {"id": home.id(), "kind": "screen", "label": home.path(), "nativeSource": home_decl},
                    {"id": settings.id(), "kind": "screen", "label": settings.path(), "nativeSource": settings_decl},
                ],
                "overview": [],
                "cells": [],
                "edges": [{
                    "source": home.id(),
                    "target": settings.id(),
                    "kind": "linksTo",
                    "origin": "syntax",
                    "provenance": "extracted",
                    "navigationKind": "navigate",
                    "location": {"file": "src/Home.tsx", "line": 12},
                    "selector": "src/Home.tsx:12 · navigation.navigate(\"Settings\")",
                    "evidence": [{
                        "source": "src/Home.tsx",
                        "line": 12,
                        "call": "navigation.navigate(\"Settings\")",
                        "navigationKind": "navigate",
                        "target": "Settings",
                    }],
                }],
                "screenDiscovery": discovery,
            }))
            .unwrap(),
        )
        .unwrap();

        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        assert!(store.import_run_dir(&run_dir).unwrap());
        let loaded = store
            .load_run(&RunId::parse("0001-native").unwrap())
            .unwrap()
            .expect("loaded native run");
        assert_eq!(loaded.screens().len(), 2);
        assert_eq!(loaded.edges().len(), 1);
        let edge = &loaded.edges()[0];
        assert_eq!(edge.from().screen_id(), home.id());
        assert_eq!(edge.to().screen_id(), settings.id());
        assert_eq!(
            edge.selector(),
            Some("src/Home.tsx:12 · navigation.navigate(\"Settings\")")
        );
    }
}
