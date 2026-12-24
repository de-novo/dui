//! Owns importing archived run directories into the database.

use super::{
    SqliteStore,
    archived_run::{ArchivedRun, ArchivedRunDir},
    query::db_err,
};
use dui_core::{
    model::RunId,
    storage::{ArtifactStore, RunRepository, StoreError, StoreResult, WorkspaceRepository},
};
use std::{fs, io::ErrorKind, path::Path};

/// An archived run whose files or records cannot be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnreadableRun {
    /// The names of the directories that hold the run.
    pub project_id: String,
    pub id: String,
    pub reason: String,
}

impl UnreadableRun {
    fn at(run_dir: &Path, error: &StoreError) -> Self {
        let name = |path: Option<&Path>| {
            path.and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        Self {
            project_id: name(run_dir.parent().and_then(Path::parent)),
            id: name(Some(run_dir)),
            reason: error.to_string(),
        }
    }
}

/// What an import of the whole archive found.
#[derive(Debug, Default)]
pub struct ArchiveImport {
    /// How many runs are new in the store.
    pub imported: usize,
    /// Runs the store does not have, because their files cannot be read.
    pub unreadable: Vec<UnreadableRun>,
}

impl SqliteStore {
    /// Imports one archived run directory (`snapshot.json`, `report.json`, optional `graph.json`)
    /// into SQLite and content-addressed blobs. Returns `true` if newly imported, `false` if already present.
    pub fn import_run_dir(&mut self, run_dir: &Path) -> StoreResult<bool> {
        let archive = ArchivedRunDir::open(run_dir)?;
        if self.has_run(archive.run_id())? {
            return Ok(false);
        }
        let run = archive.read()?;
        self.save_archived_run(&run)
    }

    fn save_archived_run(&mut self, run: &ArchivedRun) -> StoreResult<bool> {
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
    /// A run that cannot be read does not keep the others out.
    pub fn import_disk_archive(&mut self, projects_dir: &Path) -> StoreResult<ArchiveImport> {
        let entries = match fs::read_dir(projects_dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(ArchiveImport::default()),
            Err(err) => return Err(db_err(err)),
        };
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
                if path.join("snapshot.json").is_file() || path.join("report.json").is_file() {
                    run_dirs.push(path);
                }
            }
        }
        run_dirs.sort();
        let mut import = ArchiveImport::default();
        for dir in run_dirs {
            let run = match ArchivedRunDir::open(&dir) {
                Ok(archive) if self.has_run(archive.run_id())? => continue,
                Ok(archive) => archive.read(),
                Err(_) if self.has_run_named_like(&dir)? => continue,
                Err(error) => Err(error),
            };
            match run {
                Ok(run) => import.imported += usize::from(self.save_archived_run(&run)?),
                Err(error) => import.unreadable.push(UnreadableRun::at(&dir, &error)),
            }
        }
        Ok(import)
    }

    fn has_run_named_like(&self, run_dir: &Path) -> StoreResult<bool> {
        match run_dir.file_name().and_then(|name| name.to_str()) {
            Some(name) => RunId::parse(name).map_or(Ok(false), |id| self.has_run(&id)),
            None => Ok(false),
        }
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
        assert_eq!(store.import_disk_archive(&projects).unwrap().imported, 2);
        assert_eq!(store.import_disk_archive(&projects).unwrap().imported, 0);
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
        assert_eq!(restored.import_disk_archive(&projects).unwrap().imported, 2);
        let after = restored.list_runs(&RunFilter::default()).unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn a_run_that_cannot_be_read_does_not_keep_the_others_out() {
        let tmp = tempfile::tempdir().unwrap();
        let projects = tmp.path().join("projects");
        let add =
            |id: &str, at| write_sample_disk_run(&projects, "/repo/a", "a", Some("main"), id, at);
        let known = add("0001-known", 1000);
        let (mut store, _) = SqliteStore::open(tmp.path()).unwrap();
        assert_eq!(store.import_disk_archive(&projects).unwrap().imported, 1);

        fs::write(known.join("snapshot.json"), "").unwrap();
        fs::write(add("0002-cut", 2000).join("report.json"), "{").unwrap();
        fs::remove_file(add("0003-half", 3000).join("report.json")).unwrap();
        fs::write(add("0004-blank", 4000).join("snapshot.json"), "").unwrap();
        add("0005-good", 5000);

        let import = store.import_disk_archive(&projects).unwrap();
        assert_eq!(import.imported, 1);
        let ids: Vec<_> = import
            .unreadable
            .iter()
            .map(|run| run.id.as_str())
            .collect();
        assert_eq!(ids, ["0002-cut", "0003-half", "0004-blank"]);
        assert!(import.unreadable.iter().all(|run| !run.reason.is_empty()));

        // The store's own record of one run is damaged.
        store
            .conn
            .execute(
                "UPDATE cells SET status_json = '{}' WHERE run_id = '0001-known'",
                [],
            )
            .unwrap();
        let (listed, unreadable) = store.list_readable_runs(&RunFilter::default()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].run.id().as_str(), "0005-good");
        assert_eq!(unreadable.len(), 1);
        assert_eq!(unreadable[0].id, "0001-known");
        assert_eq!(unreadable[0].project_id, import.unreadable[0].project_id);
        assert!(store.list_runs(&RunFilter::default()).is_err());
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
