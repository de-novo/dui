//! Shared archive resolution for the filesystem and the web. A graph can refer
//! to a single run model or to separate models for individual screens.
use super::{Archive, CommentList, DiffReport, Reader, SourceInputs, validate_relative_path};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn model_paths(index: &Value, screen: &Value) -> Vec<String> {
    let mut paths = Vec::new();
    let local = screen["sourceModel"].as_str();
    let source = index["sourceModel"].as_str();
    let expanded = screen["expandedModel"].as_str().or_else(|| {
        // A separate per-screen model must not be shadowed by the run default.
        index["expandedModel"]
            .as_str()
            .filter(|path| local.is_none() || local == source || local == Some(*path))
    });
    if let Some(path) = expanded {
        paths.push(path.to_owned());
    }
    if let Some(path) = local.or(source) {
        if let Some(dir) = path
            .strip_suffix("source-model.json")
            .filter(|s| s.is_empty() || s.ends_with('/'))
        {
            paths.push(format!("{dir}expanded-model.json"));
        }
        paths.push(path.to_owned());
    }
    // dui map also projects the expanded path into node.sourceModel.
    if local == expanded
        && let Some(path) = source
    {
        paths.push(path.to_owned());
    }
    paths.dedup();
    paths
}

impl Archive {
    /// Resolve paths relative to the selected JSON document. The caller owns
    /// the base directory or URL. Archive members are always relative JSON.
    pub async fn load(
        file: &str,
        read: impl AsyncFnMut(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        Self::load_at(file, None, read).await
    }

    /// Like [`Self::load_at`], but of a run it reads the index only; `reader` reads the models
    /// when [`Self::read_next`] asks for them.
    pub async fn load_in_turns(
        file: &str,
        viewport: Option<(u32, u32)>,
        mut read: impl AsyncFnMut(&str) -> Result<String, String>,
        reader: Reader,
    ) -> Result<Self, String> {
        if matches!(file, "graph.json" | "overview.json") {
            let index: Value =
                serde_json::from_str(&read(file).await?).map_err(|e| e.to_string())?;
            if index.get("replayView").is_some() {
                return Self::from_replay(index);
            }
            if index.get("viewportModels").is_none() {
                let mut archive = Self::unread_run(index.clone(), reader)?;
                archive.read_beside(&index, &mut read).await;
                return Ok(archive);
            }
        }
        Self::load_at(file, viewport, read).await
    }

    /// Reads the first of `files` that has a model.
    pub async fn read_first(
        files: &[String],
        mut read: impl AsyncFnMut(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        let mut result = Err("Missing source model".to_owned());
        for path in files {
            result = match member(path) {
                Ok(()) => read(path)
                    .await
                    .and_then(|text| Self::read_member(&text, path)),
                Err(reason) => Err(reason),
            };
            if result.is_ok() {
                break;
            }
        }
        result
    }

    pub async fn load_at(
        file: &str,
        viewport: Option<(u32, u32)>,
        mut read: impl AsyncFnMut(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        if file == "source-model.json"
            && let Ok(raw) = read("expanded-model.json").await
            && let Ok(model) = Self::read(&raw)
        {
            return Ok(model);
        }
        let text = read(file).await?;
        if !matches!(file, "graph.json" | "overview.json" | "report.json") {
            return Self::read(&text);
        }
        let index: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if index.get("replayView").is_some() {
            return Self::from_replay(index);
        }
        let requested = if let (Some((width, height)), Some(entries)) =
            (viewport, index.get("viewportModels"))
        {
            let entry = entries
                .as_array()
                .ok_or("Invalid viewport models")?
                .iter()
                .find(|e| e["width"] == width && e["height"] == height)
                .ok_or("Missing requested viewport")?;
            let path = entry["expandedModel"]
                .as_str()
                .ok_or("Missing viewport expansion")?;
            member(path)?;
            Some(path)
        } else {
            None
        };
        let mut models = BTreeMap::new();
        let report = file == "report.json";
        let screens = index.get("nodes").unwrap_or(&index["screens"]).as_array();
        let entries = screens
            .into_iter()
            .flatten()
            .filter(|s| s["kind"].is_null() || s["kind"] == "screen");
        for screen in entries.chain(report.then_some(&Value::Null)) {
            let paths = model_paths(&index, screen);
            if index.get("viewportModels").is_some() {
                let primary = index["expandedModel"]
                    .as_str()
                    .ok_or("Missing primary expansion")?;
                if paths.first().map(String::as_str) != Some(primary) {
                    return Err("Viewport graph must use a shared expansion".into());
                }
                member(primary)?;
                if !models.contains_key(primary) {
                    models.insert(primary.to_owned(), {
                        let path = requested.unwrap_or(primary);
                        Ok(Self::read_member(&read(path).await?, path)?)
                    });
                }
                continue;
            }
            for path in paths {
                if !models.contains_key(&path) {
                    member(&path)?;
                    let model = read(&path).await.and_then(|s| Self::read_member(&s, &path));
                    models.insert(path.clone(), model);
                }
                if models[&path].is_ok() {
                    break;
                }
            }
        }
        let mut archive = if report {
            model_paths(&index, &Value::Null)
                .iter()
                .find_map(|path| models.remove(path).and_then(Result::ok))
                .ok_or("Report has no readable model")?
        } else {
            Self::from_run(&index, &models)?
        };
        drop(models);
        if let Some(viewports) = index.get("viewportModels") {
            let entries = viewports.as_array().ok_or("Invalid viewport models")?;
            let primary = index["expandedModel"]
                .as_str()
                .ok_or("Missing primary expansion")?;
            let mut sizes = std::collections::BTreeSet::new();
            let mut paths = std::collections::BTreeSet::new();
            for entry in entries {
                let dimension = |key: &str| {
                    entry[key]
                        .as_u64()
                        .and_then(|v| u32::try_from(v).ok())
                        .filter(|v| *v > 0)
                        .ok_or("Invalid viewport dimension")
                };
                let size = (dimension("width")?, dimension("height")?);
                let path = entry["expandedModel"]
                    .as_str()
                    .ok_or("Missing viewport expansion")?;
                member(path)?;
                if !sizes.insert(size) || !paths.insert(path) {
                    return Err("Duplicate viewport model".into());
                }
                if requested.is_some_and(|selected| selected != path) {
                    archive.deferred.insert(size);
                    continue;
                }
                if requested.is_some()
                    && let Some(states) = entry.get("stateModels")
                {
                    archive.register_states(states)?;
                }
                let variant = if path == requested.unwrap_or(primary) {
                    None
                } else {
                    Some(Self::read_member(&read(path).await?, path)?)
                };
                archive.add_viewport(size, variant)?;
            }
            if !paths.contains(primary) {
                return Err("Missing primary viewport".into());
            }
        }
        archive.read_beside(&index, &mut read).await;
        Ok(archive)
    }

    /// Reads the states, the comparison and the comments that lie beside the run.
    async fn read_beside(
        &mut self,
        index: &Value,
        read: &mut impl AsyncFnMut(&str) -> Result<String, String>,
    ) {
        self.settings_unread = index["screenDiscovery"]["settingsUnread"]
            .as_str()
            .map(str::to_owned);
        self.routes_failed = index["screenDiscovery"]["routeExecution"]["reason"]
            .as_str()
            .map(str::to_owned);
        if let Some(path) = index["sourceInputs"].as_str()
            && member(path).is_ok()
            && let Ok(raw) = read(path).await
            && let Ok(inputs) = SourceInputs::parse(&raw)
        {
            self.attach_source_inputs(&inputs);
        }
        if let Some(path) = index["diff"].as_str()
            && member(path).is_ok()
            && let Ok(raw) = read(path).await
            && let Ok(diff) = DiffReport::parse(&raw)
        {
            self.attach_diff(diff);
        }
        if let Some(path) = index["comments"].as_str()
            && member(path).is_ok()
            && let Ok(raw) = read(path).await
            && let Ok(comments) = CommentList::parse(&raw)
        {
            self.attach_comments(comments);
        }
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        Self::open_scoped(path).map(|(archive, _)| archive)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn open_scoped(path: &std::path::Path) -> Result<(Self, String), String> {
        let path = if path.is_dir() {
            [
                "graph.json",
                "report.json",
                "source-model.json",
                "expanded-model.json",
            ]
            .into_iter()
            .map(|file| path.join(file))
            .find(|file| file.is_file())
            .ok_or("No archive found")?
        } else {
            path.to_owned()
        };
        let canonical = path.canonicalize().map_err(|e| e.to_string())?;
        let scope =
            super::value_sets::archive_scope("native", canonical.as_os_str().as_encoded_bytes());
        let file = path
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or("Invalid archive name")?;
        let mut archive = gpui::block_on(Self::load(file, async |name| {
            std::fs::read_to_string(path.with_file_name(name)).map_err(|e| e.to_string())
        }))?;
        let root = canonical.parent().ok_or("Missing archive directory")?;
        gpui::block_on(archive.load_images(async |name, limit| {
            use std::io::Read;
            let member = root.join(name).canonicalize().ok()?;
            if !member.starts_with(root) || !member.is_file() {
                return None;
            }
            let mut bytes = Vec::new();
            std::fs::File::open(member)
                .ok()?
                .take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            Some(bytes)
        }));
        Ok((archive, scope))
    }
}

pub(super) fn member(path: &str) -> Result<(), String> {
    validate_relative_path(path)?;
    if !path.ends_with(".json") {
        return Err("Expected JSON archive member".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const BASIC: &str = include_str!("../../fixtures/basic.json");

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn standalone_presets_follow_the_canonical_archive_and_not_just_the_route() {
        use crate::viewer::ValueSetStore;
        let root = std::env::temp_dir().join(format!("dui-scope-{}", std::process::id()));
        for name in ["first", "second"] {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).expect("fixture directory");
            std::fs::write(dir.join("source-model.json"), crate::viewer::demo()).expect("model");
        }
        let (a, first) = Archive::open_scoped(&root.join("first")).expect("first");
        let (b, second) = Archive::open_scoped(&root.join("second")).expect("second");
        let route = &a.cards[0].route;
        assert_eq!(route, &b.cards[0].route);
        let mut store = ValueSetStore::default();
        let id = store.save(&first, route, a.cards[0].capture_value_set(None, 1));
        let path = root.join("store.json");
        store.save_to_path(&path).expect("save");
        let mut loaded = ValueSetStore::load_from_path(&path).expect("reload");
        assert!(loaded.get(&second, route, &id).is_none());
        assert!(!loaded.delete(&second, route, &id));
        let (_, reopened) =
            Archive::open_scoped(&root.join("first/./source-model.json")).expect("reopen");
        assert!(loaded.get(&reopened, route, &id).is_some());
        std::fs::remove_dir_all(root).expect("cleanup fixture");
    }

    #[test]
    fn switches_exact_viewports_without_reading_again() {
        let index = json!({
            "expandedModel":"small.json",
            "viewportModels":[
                {"width":390,"height":844,"expandedModel":"small.json"},
                {"width":1440,"height":920,"expandedModel":"large.json"}
            ],
            "nodes":[{"kind":"screen","id":"screen:app","label":"/","component":"component:App"}],
            "edges":[]
        });
        for (size, expected, deferred) in [
            ((390, 844), "small.json", (1440, 920)),
            ((1440, 920), "large.json", (390, 844)),
        ] {
            let mut reads = Vec::new();
            let lazy = gpui::block_on(Archive::load_at("graph.json", Some(size), async |path| {
                reads.push(path.to_owned());
                if path == "graph.json" {
                    Ok(index.to_string())
                } else {
                    Ok(BASIC.to_owned())
                }
            }))
            .expect("requested viewport");
            assert_eq!(reads, ["graph.json", expected]);
            assert_eq!(lazy.active_viewport, Some(size));
            assert_eq!(
                lazy.deferred.iter().copied().collect::<Vec<_>>(),
                [deferred]
            );
        }
        let mut large: Value = serde_json::from_str(BASIC).expect("fixture");
        large["components"][0]["root"]["tag"] = json!("main");
        large["extractor"]["name"] = json!("large");
        let mut reads = Vec::new();
        let mut archive = gpui::block_on(Archive::load("graph.json", async |path| {
            reads.push(path.to_owned());
            match path {
                "graph.json" => Ok(index.to_string()),
                "small.json" => Ok(BASIC.to_owned()),
                "large.json" => Ok(large.to_string()),
                _ => panic!("unexpected read"),
            }
        }))
        .expect("responsive archive");
        let mut env = crate::RenderEnv::default();
        for (width, height, tag) in [
            (390., 844., "div"),
            (1440., 920., "main"),
            (390., 844., "div"),
        ] {
            env.width = width;
            env.height = height;
            archive.select_viewport(&env).expect("exact size");
            let model = archive.cards[0].model(&env);
            assert_eq!(model["components"][0]["root"]["tag"], tag);
            assert_eq!(model["extractor"]["name"] == "large", tag == "main");
        }
        env.height = 920.;
        assert!(archive.select_viewport(&env).is_err());
        assert_eq!(reads, ["graph.json", "small.json", "large.json"]);
    }

    #[test]
    fn prefers_explicit_and_sibling_expansion_without_reading_source() {
        for (file, expanded) in [
            ("graph.json", "nested/expanded-model.json"),
            ("report.json", "custom.json"),
            ("source-model.json", "expanded-model.json"),
        ] {
            let mut index = json!({
                "sourceModel":"nested/source-model.json",
                "nodes":[{"kind":"screen","label":"/","id":"a","component":"component:App"}],
                "edges":[]
            });
            if file == "report.json" {
                index["expandedModel"] = json!(expanded);
            }
            let archive = gpui::block_on(Archive::load(file, async |path| {
                if path == expanded {
                    Ok(BASIC.into())
                } else {
                    assert_eq!(path, file);
                    assert_ne!(path, "source-model.json");
                    Ok(index.to_string())
                }
            }))
            .expect("expanded model");
            assert_eq!(archive.cards[0].name, "App");
        }
    }

    #[test]
    fn missing_or_invalid_expansion_falls_back_to_run_source_once() {
        for invalid in [Err("404".into()), Ok("{}".into())] {
            let mut requests = Vec::new();
            let archive = gpui::block_on(Archive::load("graph.json", async |path| {
                requests.push(path.to_owned());
                match path {
                    "graph.json" => Ok(json!({
                        "sourceModel":"source-model.json","expandedModel":"expanded-model.json",
                        "nodes":[{"kind":"screen","label":"/","id":"a","component":"component:App","sourceModel":"expanded-model.json","expandedModel":"expanded-model.json"},
                            {"kind":"screen","label":"/b","id":"b","component":"component:App"}],
                        "edges":[]
                    }).to_string()),
                    "expanded-model.json" => invalid.clone(),
                    "source-model.json" => Ok(BASIC.into()),
                    _ => panic!("unexpected member {path}"),
                }
            })).expect("source fallback");
            assert_eq!(
                requests,
                ["graph.json", "expanded-model.json", "source-model.json"]
            );
            assert!(archive.cards.iter().all(|card| card.name == "App"));
        }
    }

    #[test]
    fn loads_graph_with_ondemand_render_tree_paths_without_eager_fetches() {
        let mut requests = Vec::new();
        let archive = gpui::block_on(Archive::load("graph.json", async |path| {
            requests.push(path.to_owned());
            match path {
                "graph.json" => Ok(json!({
                    "sourceModel": "source-model.json",
                    "nodes": [{"kind":"screen","label":"/","id":"a","component":"component:App"}],
                    "edges": [],
                    "cells": [{
                        "path": "/",
                        "width": 1440,
                        "status": "verified",
                        "renderTreePath": "render-trees/0.json",
                        "renderTreeCount": 64,
                        "linkAnchors": [{"href": "/pricing", "rect": {"x": 20, "y": 12, "width": 96, "height": 32}}]
                    }]
                })
                .to_string()),
                "expanded-model.json" => Err("404".into()),
                "source-model.json" => Ok(BASIC.into()),
                _ => panic!("unexpected member {path}"),
            }
        }))
        .expect("graph with on-demand render tree paths");
        assert_eq!(
            requests,
            ["graph.json", "expanded-model.json", "source-model.json"]
        );
        assert_eq!(archive.cards[0].name, "App");
    }
}
