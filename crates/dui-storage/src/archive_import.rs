//! Owns importing archived run directories into the database.

use super::{SqliteStore, query::db_err};
use dui_core::{
    model::{
        Cell, CellStatus, Commit, Edge, EdgeEndpoint, Evidence, ImageBlob, Project, ProjectId, Run,
        RunAggregate, RunEnvironment, RunId, RunKind, Screen, ScreenId, ScreenOrigin, State,
        StateId, Width, Worktree,
    },
    storage::{ArtifactStore, RunRepository, StoreError, StoreResult, WorkspaceRepository},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::Path,
};

fn png_dimensions(bytes: &[u8]) -> (u32, u32) {
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        (w, h)
    } else {
        (0, 0)
    }
}

impl SqliteStore {
    /// Imports one archived run directory (`snapshot.json`, `report.json`, optional `graph.json`)
    /// into SQLite and content-addressed blobs. Returns `true` if newly imported, `false` if already present.
    pub fn import_run_dir(&mut self, run_dir: &Path) -> StoreResult<bool> {
        let snapshot_bytes = fs::read(run_dir.join("snapshot.json")).map_err(db_err)?;
        let snapshot: Value = serde_json::from_slice(&snapshot_bytes).map_err(db_err)?;
        let run_id_raw = snapshot["id"]
            .as_str()
            .or_else(|| run_dir.file_name().and_then(|n| n.to_str()))
            .unwrap_or("run");
        let run_id = RunId::parse(run_id_raw).map_err(db_err)?;
        if self.has_run(&run_id)? {
            return Ok(false);
        }

        let report_bytes = fs::read(run_dir.join("report.json")).map_err(db_err)?;
        let report: Value = serde_json::from_slice(&report_bytes).map_err(db_err)?;
        let graph: Value = fs::read(run_dir.join("graph.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_else(|| json!({"nodes": [], "edges": []}));

        let project_root = snapshot["projectRoot"].as_str().unwrap_or("/project");
        let project_id = match snapshot["projectId"].as_str() {
            Some(raw) => ProjectId::parse(raw).map_err(db_err)?,
            None => ProjectId::from_primary_root_bytes(project_root.as_bytes()),
        };

        let project_record_name = run_dir
            .parent()
            .and_then(Path::parent)
            .map(|p| p.join("project.json"))
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v["name"].as_str().map(str::to_owned))
            .filter(|s| !s.trim().is_empty());

        let fallback_name = Path::new(project_root)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Unnamed project");
        let display_name = project_record_name
            .as_deref()
            .or_else(|| {
                snapshot["projectName"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
            })
            .unwrap_or(fallback_name);

        let project =
            Project::with_id(project_id.clone(), project_root, display_name).map_err(db_err)?;
        let worktree_path = snapshot["worktree"].as_str().unwrap_or(project_root);
        let app_relative = snapshot["app"].as_str().unwrap_or_default();
        let branch = snapshot["branch"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let worktree = Worktree::new(project_id.clone(), worktree_path, app_relative, branch)
            .map_err(db_err)?;
        let commit = Commit::new(
            project_id.clone(),
            snapshot["commit"].as_str().map(str::to_owned),
            snapshot["dirty"].as_bool().unwrap_or(false),
            None,
        );

        let kind = if let Some(live) = report.get("live").filter(|v| v.is_object()) {
            let source_run =
                RunId::parse(live["sourceRun"].as_str().unwrap_or("source")).map_err(db_err)?;
            let source_state =
                StateId::parse(live["sourceCell"]["state"].as_str().unwrap_or_default())
                    .unwrap_or_else(|_| StateId::derive(&live["sourceCell"]["state"]));
            let source_width = Width::new(live["sourceCell"]["width"].as_u64().unwrap_or(1) as u32)
                .map_err(db_err)?;
            RunKind::LiveSave {
                source_run,
                source_state,
                source_width,
                revision: live["revision"].as_u64().unwrap_or(0),
            }
        } else {
            RunKind::Capture
        };

        let mut versions = BTreeMap::new();
        if let Some(map) = report["versions"].as_object() {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    versions.insert(k.clone(), s.to_owned());
                }
            }
        }
        let source_files = report["sourceFiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let run = Run::new(
            run_id.clone(),
            project_id,
            worktree.id().clone(),
            commit.id().clone(),
            kind,
            snapshot["timestampMs"].as_i64().unwrap_or(0),
            RunEnvironment {
                os: report["os"].as_str().unwrap_or_default().to_owned(),
                compiler: report["compiler"].as_str().map(str::to_owned),
                renderer: report["browser"]["product"].as_str().map(str::to_owned),
                dui_version: snapshot["duiVersion"]
                    .as_str()
                    .unwrap_or(env!("CARGO_PKG_VERSION"))
                    .to_owned(),
                versions,
                language: report["language"].as_str().map(str::to_owned),
                language_source: serde_json::from_value(
                    report
                        .get("languageSource")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!("unknown")),
                )
                .ok(),
            },
            source_files,
        );

        let mut native_screens = BTreeMap::new();
        let mut screens_by_path: BTreeMap<String, Screen> = BTreeMap::new();
        let mut source_paths = BTreeMap::new();
        for node in graph["nodes"].as_array().into_iter().flatten() {
            if node["kind"] == "screen"
                && let Some(source) = node.get("nativeSource")
            {
                let declaration = serde_json::from_value(source.clone()).map_err(db_err)?;
                let path = node["label"]
                    .as_str()
                    .ok_or_else(|| db_err("missing native route"))?;
                let screen =
                    Screen::new(path, ScreenOrigin::Native { declaration }).map_err(db_err)?;
                native_screens.insert(screen.id().clone(), screen);
            } else if node["kind"] == "screen" && graph["screenDiscovery"]["kind"] == "tsx-source" {
                let id = node["id"]
                    .as_str()
                    .ok_or_else(|| db_err("missing source screen id"))?;
                let path = node["label"]
                    .as_str()
                    .ok_or_else(|| db_err("missing source screen label"))?;
                let origin = if id.starts_with("route:") {
                    ScreenOrigin::Router {
                        file: node["location"]["file"]
                            .as_str()
                            .ok_or_else(|| db_err("missing route location"))?
                            .to_owned(),
                    }
                } else {
                    ScreenOrigin::Entry
                };
                source_paths.insert(id, path);
                screens_by_path.insert(path.to_owned(), Screen::new(path, origin).map_err(db_err)?);
            }
        }

        let mut states_by_id: BTreeMap<StateId, State> = BTreeMap::new();
        let mut cells = Vec::new();
        let mut seen_cell_ids = BTreeSet::new();
        let mut evidence_list: Vec<Evidence> = Vec::new();
        let mut blob_items: Vec<(ImageBlob, Vec<u8>)> = Vec::new();

        for raw in report["cells"].as_array().into_iter().flatten() {
            let path = raw["path"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("/");
            let screen = if !native_screens.is_empty()
                && let Some(raw_id) = raw["screenId"].as_str()
            {
                let id = ScreenId::parse(raw_id).map_err(db_err)?;
                native_screens
                    .get(&id)
                    .filter(|s| s.path() == path)
                    .ok_or_else(|| db_err("cell references an unknown native declaration"))?
                    .clone()
            } else if let Some(existing) = screens_by_path.get(path) {
                existing.clone()
            } else {
                let origin = match report["screenDiscovery"]["sources"].get(path) {
                    Some(Value::String(file)) => ScreenOrigin::Router { file: file.clone() },
                    Some(obj) if obj["kind"] == "anchor" => ScreenOrigin::Anchor {
                        from: obj["from"].as_str().unwrap_or("/").to_owned(),
                        selector: obj["selector"].as_str().map(str::to_owned),
                    },
                    _ => ScreenOrigin::Entry,
                };
                let created = Screen::new(path, origin).map_err(db_err)?;
                screens_by_path.insert(path.to_owned(), created.clone());
                created
            };

            let scenario = raw["scenario"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("default");
            let mut inputs = BTreeMap::new();
            if let Some(obj) = raw["input"].as_object() {
                for (k, v) in obj {
                    inputs.insert(k.clone(), v.clone());
                }
            }
            let plan_index = raw["planIndex"].as_u64().unwrap_or(0) as u32;
            let locale = raw["locale"].as_str().map(str::to_owned);
            let state = match raw["state"].as_str().and_then(|s| StateId::parse(s).ok()) {
                Some(id) => State::with_id(
                    id,
                    screen.id().clone(),
                    scenario,
                    locale.clone(),
                    inputs,
                    plan_index,
                )
                .map_err(db_err)?,
                None => State::new(
                    screen.id().clone(),
                    scenario,
                    locale.clone(),
                    inputs,
                    plan_index,
                )
                .map_err(db_err)?,
            };
            let state_id = state.id().clone();
            states_by_id.entry(state_id.clone()).or_insert(state);

            let width = Width::new(raw["width"].as_u64().unwrap_or(1) as u32).map_err(db_err)?;
            let status_raw = raw["status"].as_str().unwrap_or("unverified");
            let reason = raw["reason"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| (status_raw != "verified").then(|| "unknown".to_owned()));
            let status = CellStatus::from_wire(status_raw, reason).map_err(db_err)?;

            let image_blob = if status.is_unrenderable() {
                None
            } else if let Some(name) = raw["image"].as_str() {
                let candidate = run_dir.join(name);
                if let Ok(bytes) = fs::read(&candidate) {
                    let (w, h) = png_dimensions(&bytes);
                    let blob = ImageBlob::from_bytes("image/png", &bytes, w, h).map_err(db_err)?;
                    let id = blob.id().clone();
                    blob_items.push((blob, bytes));
                    Some(id)
                } else {
                    None
                }
            } else {
                None
            };

            let evidence_id = raw["observation"].as_object().map(|obs| {
                let slots = obs
                    .get("slots")
                    .and_then(Value::as_object)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                let hits = obs
                    .get("hits")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                let links = obs
                    .get("links")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                let responses = obs
                    .get("responses")
                    .and_then(Value::as_object)
                    .map(|m| {
                        m.iter()
                            .filter_map(|(k, v)| v.as_u64().map(|code| (k.clone(), code as u16)))
                            .collect()
                    })
                    .unwrap_or_default();
                let live_edits = report["live"]["edits"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                let ev = Evidence::new(
                    obs.get("path").and_then(Value::as_str).map(str::to_owned),
                    obs.get("width").and_then(Value::as_u64).map(|w| w as u32),
                    obs.get("ready").and_then(Value::as_bool),
                    obs.get("settled").and_then(Value::as_bool),
                    slots,
                    BTreeMap::new(),
                    hits,
                    links,
                    responses,
                    raw["checks"].as_array().cloned().unwrap_or_default(),
                    live_edits,
                )
                .with_screen_evidence(obs.get("screenEvidence"))
                .with_api_responses(
                    dui_core::model::ApiResponseEvidence::parse_map(obs.get("apiResponses")),
                );
                let id = ev.id().clone();
                evidence_list.push(ev);
                id
            });

            let cell = Cell::new(
                run_id.clone(),
                screen.id().clone(),
                state_id,
                width,
                locale,
                status,
                image_blob,
                evidence_id,
                None,
            )
            .map_err(db_err)?;
            if seen_cell_ids.insert(cell.id().clone()) {
                cells.push(cell);
            }
        }

        let mut edges = Vec::new();
        let mut seen_edges = BTreeSet::new();
        for raw in graph["edges"].as_array().into_iter().flatten() {
            if raw["kind"] != "linksTo" {
                continue;
            }
            let endpoints = if let (Some(from_id), Some(to_id)) = (
                raw["source"].as_str().and_then(|s| ScreenId::parse(s).ok()),
                raw["target"].as_str().and_then(|s| ScreenId::parse(s).ok()),
            ) && native_screens.contains_key(&from_id)
                && native_screens.contains_key(&to_id)
            {
                Some((from_id, to_id))
            } else if let (Some(from_path), Some(to_path)) = (
                raw["source"].as_str().and_then(|id| {
                    source_paths
                        .get(id)
                        .copied()
                        .or_else(|| id.strip_prefix("route:"))
                }),
                raw["target"].as_str().and_then(|id| {
                    source_paths
                        .get(id)
                        .copied()
                        .or_else(|| id.strip_prefix("route:"))
                }),
            ) && screens_by_path.contains_key(from_path)
                && screens_by_path.contains_key(to_path)
            {
                Some((Screen::derive_id(from_path), Screen::derive_id(to_path)))
            } else {
                None
            };
            let Some((from_id, to_id)) = endpoints else {
                continue;
            };
            // SQLite stores one extracted relation per pair. The archive keeps each trigger.
            if !seen_edges.insert((from_id.clone(), to_id.clone())) {
                continue;
            }
            let mut observed_widths = BTreeSet::new();
            for w in raw["observedWidths"].as_array().into_iter().flatten() {
                if let Some(px) = w.as_u64().and_then(|n| Width::new(n as u32).ok()) {
                    observed_widths.insert(px);
                }
            }
            edges.push(Edge::discovered(
                run_id.clone(),
                EdgeEndpoint::Screen { screen_id: from_id },
                EdgeEndpoint::Screen { screen_id: to_id },
                raw["selector"].as_str().map(str::to_owned),
                observed_widths,
            ));
        }

        let mut screens: Vec<_> = screens_by_path.into_values().collect();
        screens.extend(native_screens.into_values());

        let aggregate = RunAggregate::publish(
            run,
            screens,
            states_by_id.into_values().collect(),
            cells,
            edges,
        )
        .map_err(db_err)?;

        self.upsert_project(&project)?;
        self.upsert_worktree(&worktree)?;
        self.put_commit(&commit)?;
        for (blob, bytes) in &blob_items {
            self.put_blob(blob, bytes)?;
        }
        for ev in &evidence_list {
            self.put_evidence(ev)?;
        }
        match self.save_run(&aggregate) {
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
