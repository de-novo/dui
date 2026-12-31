//! Turns a saved run into the graph, trees and file list the viewer loads.

use super::{json_file::read_optional_json, screen_models::ScreenModels};
use serde_json::{Map, Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn read_png_dimensions(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    if &header[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    (width > 0 && height > 0).then_some((width, height))
}

pub(super) enum ArchiveGraph {
    Static(Vec<u8>),
    SourcePreviews(Value),
}

pub(super) struct OpenedArchive {
    pub(super) graph: ArchiveGraph,
    pub(super) images: BTreeSet<String>,
    pub(super) split_trees: BTreeSet<usize>,
    pub(super) render_trees: BTreeMap<usize, Vec<u8>>,
    pub(super) screen_models: ScreenModels,
}

impl ArchiveGraph {
    pub(super) fn response(&self) -> serde_json::Result<Cow<'_, [u8]>> {
        match self {
            Self::Static(bytes) => Ok(Cow::Borrowed(bytes)),
            Self::SourcePreviews(saved) => {
                let mut graph = saved.clone();
                crate::native_map::previews::check_local_sources(&mut graph);
                serde_json::to_vec(&graph).map(Cow::Owned)
            }
        }
    }
}

fn extract_link_anchors(tree: &[Value]) -> Vec<Value> {
    tree.iter()
        .filter_map(|node| {
            if !node["tag"]
                .as_str()
                .is_some_and(|tag| tag.eq_ignore_ascii_case("a"))
            {
                return None;
            }
            let href = node["attributes"]["href"]
                .as_str()
                .or_else(|| node["href"].as_str())
                .filter(|href| !href.is_empty())?;
            let rect = node.get("rect")?.as_object()?;
            let x = rect.get("x").and_then(Value::as_f64)?;
            let y = rect.get("y").and_then(Value::as_f64)?;
            let width = rect.get("width").and_then(Value::as_f64)?;
            let height = rect.get("height").and_then(Value::as_f64)?;
            if !x.is_finite()
                || !y.is_finite()
                || !width.is_finite()
                || !height.is_finite()
                || width <= 0.0
                || height <= 0.0
            {
                return None;
            }
            Some(json!({
                "href": href,
                "rect": { "x": x, "y": y, "width": width, "height": height },
            }))
        })
        .collect()
}

pub(super) fn parse_render_tree_index(archive_name: &str) -> Option<usize> {
    let index = archive_name
        .strip_prefix("render-trees/")?
        .strip_suffix(".json")?;
    if index.is_empty()
        || !index.bytes().all(|b| b.is_ascii_digit())
        || (index.len() > 1 && index.starts_with('0'))
    {
        return None;
    }
    index.parse().ok()
}

pub(super) fn open_archive(root: &Path) -> Result<OpenedArchive, String> {
    let mut graph: Value =
        serde_json::from_slice(&fs::read(root.join("graph.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let mut report = read_optional_json(&root.join("report.json"));
    let reflow = report.as_ref().map(reflow_by_capture).unwrap_or_default();
    // Take ownership of the observations before building the response. Only
    // legacy runs need a copy, since their overview also stays in the graph.
    let captures = report
        .as_mut()
        .and_then(|r| r.get_mut("cells"))
        .and_then(Value::as_array_mut)
        .map(std::mem::take);
    drop(report);
    let captures = captures.unwrap_or_else(|| {
        graph
            .get("cells")
            .and_then(Value::as_array)
            .or_else(|| graph.get("overview").and_then(Value::as_array))
            .cloned()
            .unwrap_or_default()
    });
    let mut files = ServedFiles::new(root);
    let mut trees = CellTrees::default();
    let mut cells = Vec::with_capacity(captures.len());
    for (index, mut capture) in captures.into_iter().enumerate() {
        let mut cell = labelled_cell(&mut capture);
        trees.take(index, &mut capture, &mut cell)?;
        if let Some(path) = capture["observation"]["redirectedTo"].as_str() {
            cell["redirectedTo"] = json!(path);
        }
        if let Some(image) = capture["image"].as_str() {
            files.add_image(image, &mut cell);
        }
        if let Some(mut snapshot) = files.add_snapshot(&capture["observation"]["htmlSnapshot"]) {
            if let Some(pairs) = reflow.get(&capture_key(&capture, &capture["width"])) {
                snapshot["reflow"] = json!(pairs);
            }
            cell["snapshot"] = snapshot;
        }
        cells.push(cell);
    }
    complete_overview(&mut graph, &cells, &mut files);
    if let Some(fields) = graph.as_object_mut() {
        fields.insert("cells".into(), Value::Array(cells));
        files.add_model_files(fields);
    }
    let screen_models = ScreenModels::name_in(&mut graph, root);
    let previews_ready = graph["nodes"].as_array().is_some_and(|nodes| {
        nodes
            .iter()
            .any(|n| n["sourcePreview"]["status"] == "ready")
    });
    Ok(OpenedArchive {
        graph: if previews_ready {
            ArchiveGraph::SourcePreviews(graph)
        } else {
            ArchiveGraph::Static(serde_json::to_vec(&graph).map_err(|e| e.to_string())?)
        },
        images: files.names,
        render_trees: trees.taken,
        split_trees: trees.split,
        screen_models,
    })
}

/// How each snapshot lays out at the screen's other captured widths (#323), by its capture.
fn reflow_by_capture(report: &Value) -> BTreeMap<String, Vec<Value>> {
    let mut reflow: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for pair in report["htmlReflow"]["pairs"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let (Some(to), Some(mismatch)) = (pair["to"].as_u64(), pair["mismatch"].as_f64()) {
            reflow
                .entry(capture_key(pair, &pair["from"]))
                .or_default()
                .push(json!({"width": to, "mismatch": mismatch}));
        }
    }
    reflow
}

fn capture_key(capture: &Value, width: &Value) -> String {
    json!([
        capture["path"],
        capture["state"],
        capture["scenario"],
        capture["locale"],
        width
    ])
    .to_string()
}

/// What a card says about its capture, without the observation it was judged by.
fn labelled_cell(capture: &mut Value) -> Value {
    let mut cell = json!({
        "path": capture["path"],
        "width": capture["width"],
        "image": capture["image"],
        "status": capture["status"],
        "reason": capture["reason"],
        "state": capture["state"],
        "scenario": capture["scenario"],
    });
    if let Some(locale) = capture.get("locale").filter(|v| v.is_string()) {
        cell["locale"] = locale.clone();
    }
    if let Some(audit) = capture.get_mut("localeAudit").filter(|v| v.is_object()) {
        cell["localeAudit"] = audit.take();
    }
    if let Some(observation) = capture.get_mut("observation")
        && let Some(evidence) = observation.get_mut("screenEvidence")
    {
        cell["screenEvidence"] = evidence.take();
    }
    cell
}

/// The element trees of the cells, which the viewer loads one at a time.
#[derive(Default)]
struct CellTrees {
    taken: BTreeMap<usize, Vec<u8>>,
    /// Cells whose tree the run already saved as a file of its own.
    split: BTreeSet<usize>,
}

impl CellTrees {
    /// Moves the capture's tree out of its observation and points the cell to it.
    fn take(&mut self, index: usize, capture: &mut Value, cell: &mut Value) -> Result<(), String> {
        let take_tree = |holder: &mut Value| {
            holder
                .get_mut("renderTree")
                .filter(|v| v.is_array())
                .map(Value::take)
        };
        let tree = capture
            .get_mut("observation")
            .and_then(take_tree)
            .or_else(|| take_tree(capture));
        if let Some(tree) = tree {
            let nodes = tree.as_array().map(Vec::as_slice).unwrap_or_default();
            let anchors = extract_link_anchors(nodes);
            if !anchors.is_empty() {
                cell["linkAnchors"] = Value::Array(anchors);
            }
            cell["renderTreePath"] = json!(format!("render-trees/{index}.json"));
            cell["renderTreeCount"] = json!(nodes.len());
            let bytes = serde_json::to_vec(&tree).map_err(|e| e.to_string())?;
            self.taken.insert(index, bytes);
        } else if let Some(path) = capture.get("renderTreePath").and_then(Value::as_str)
            && parse_render_tree_index(path) == Some(index)
        {
            self.split.insert(index);
            cell["renderTreePath"] = json!(path);
            if let Some(count) = capture.get("renderTreeCount").filter(|v| v.is_u64()) {
                cell["renderTreeCount"] = count.clone();
            }
        }
        if cell.get("linkAnchors").is_none()
            && let Some(anchors) = capture.get_mut("linkAnchors").filter(|v| v.is_array())
        {
            cell["linkAnchors"] = anchors.take();
        }
        Ok(())
    }
}

/// The files of the run that may be served, collected while the graph names them.
struct ServedFiles<'a> {
    root: &'a Path,
    names: BTreeSet<String>,
    dimensions: BTreeMap<String, Option<(u32, u32)>>,
}

impl<'a> ServedFiles<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            names: BTreeSet::new(),
            dimensions: BTreeMap::new(),
        }
    }

    fn exists(&self, name: &str) -> bool {
        self.root.join(name).is_file()
    }

    /// Adds a capture image and its thumbnail, and describes both on `card`.
    fn add_image(&mut self, name: &str, card: &mut Value) {
        if !is_safe_png_name(name) {
            return;
        }
        self.names.insert(name.to_owned());
        let dimensions = *self
            .dimensions
            .entry(name.to_owned())
            .or_insert_with(|| read_png_dimensions(&self.root.join(name)));
        if let Some((width, height)) = dimensions {
            card["imageWidth"] = json!(width);
            card["imageHeight"] = json!(height);
        }
        // The small copy map cards draw while they are small on screen (#350).
        let thumbnail = dui_app::thumbnail::name(name);
        if self.exists(&thumbnail) {
            card["thumbnail"] = json!(thumbnail);
            self.names.insert(thumbnail);
        }
    }

    /// Adds the HTML copy of a capture (docs/en/web-viewer.md#html-cards) with the fonts and
    /// images it shares with others of the run, and describes it.
    fn add_snapshot(&mut self, snapshot: &Value) -> Option<Value> {
        let file = snapshot["file"].as_str()?;
        if !is_safe_snapshot_name(file) || !self.exists(file) {
            return None;
        }
        self.names.insert(file.to_owned());
        self.names.extend(
            snapshot["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|name| crate::snapshot_assets::is_asset_name(name))
                .map(str::to_owned),
        );
        Some(json!({
            "file": file,
            "fidelity": snapshot["fidelity"],
            "omitted": snapshot["omitted"].as_array().map_or(0, Vec::len),
        }))
    }

    /// Adds the source model and what it needs, when the run saved one.
    fn add_model_files(&mut self, graph: &mut Map<String, Value>) {
        if graph.contains_key("replayView") {
            self.add_model_assets();
            return;
        }
        if !self.exists("source-model.json") {
            return;
        }
        self.add_model_file(graph, "sourceModel", "source-model.json");
        if self.exists(crate::expanded_archive::ARCHIVE_FILE) {
            self.add_model_file(
                graph,
                "expandedModel",
                crate::expanded_archive::ARCHIVE_FILE,
            );
        }
        self.add_model_assets();
        if self.exists(crate::source_inputs::ARCHIVE_FILE) {
            self.add_model_file(graph, "sourceInputs", crate::source_inputs::ARCHIVE_FILE);
        }
    }

    fn add_model_assets(&mut self) {
        // Fonts and other local media share the same flat, content-addressed
        // manifest. No model tree is needed to discover these files.
        for entry in fs::read_dir(self.root).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if crate::snapshot_assets::is_asset_name(&name) && entry.path().is_file() {
                self.names.insert(name);
            }
        }
    }

    fn add_model_file(&mut self, graph: &mut Map<String, Value>, field: &str, name: &str) {
        graph.insert(field.into(), json!(name));
        self.names.insert(name.to_owned());
    }
}

/// Overview entries are the map cards; they get the snapshot of the capture with their image.
fn complete_overview(graph: &mut Value, cells: &[Value], files: &mut ServedFiles<'_>) {
    let snapshots: BTreeMap<&str, &Value> = cells
        .iter()
        .filter_map(|c| Some((c["image"].as_str()?, c.get("snapshot")?)))
        .collect();
    for card in graph["overview"].as_array_mut().into_iter().flatten() {
        let Some(image) = card["image"].as_str().map(str::to_owned) else {
            continue;
        };
        if let Some(snapshot) = snapshots.get(image.as_str()) {
            card["snapshot"] = (*snapshot).clone();
        }
        files.add_image(&image, card);
    }
}

fn is_safe_png_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name.ends_with(".png")
}

pub(super) fn is_safe_snapshot_name(name: &str) -> bool {
    name.strip_suffix(".html")
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(hash, width)| {
            hash.len() == 64
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && !width.is_empty()
                && width.bytes().all(|b| b.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::{OpenedArchive, open_archive, parse_render_tree_index};
    use serde_json::{Value, json};
    use std::{collections::BTreeSet, fs};

    #[test]
    fn source_archive_exposes_only_present_flat_media_without_loading_the_model() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let font = format!("asset-{}.woff2", "a".repeat(64));
        let image = format!("asset-{}.png", "b".repeat(64));
        let missing = format!("asset-{}.woff2", "c".repeat(64));
        fs::write(root.join("graph.json"), b"{}").expect("graph");
        for name in [&font[..], &image, "private.woff2", "asset-bad.png"] {
            fs::write(root.join(name), b"data").expect("asset");
        }
        let model = json!({"documentStyle": {"fontFaces": [{"sources": [
            {"asset": font}, {"asset": missing}, {"asset": "private.woff2"}
        ]}]}});
        fs::write(root.join("source-model.json"), model.to_string()).expect("model");
        let OpenedArchive {
            graph,
            images: assets,
            ..
        } = open_archive(root).expect("open");
        let graph: Value = serde_json::from_slice(&graph.response().expect("body")).expect("json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert!(graph.get("expandedModel").is_none());
        assert_eq!(
            assets,
            BTreeSet::from([font.clone(), image.clone(), "source-model.json".into()])
        );

        fs::write(
            root.join(crate::expanded_archive::ARCHIVE_FILE),
            model.to_string(),
        )
        .expect("expanded model");
        let OpenedArchive {
            graph: graph_with_expanded,
            images: assets_with_expanded,
            ..
        } = open_archive(root).expect("open with expanded model");
        let graph_with_expanded: Value =
            serde_json::from_slice(&graph_with_expanded.response().expect("expanded body"))
                .expect("expanded json");
        assert_eq!(graph_with_expanded["sourceModel"], "source-model.json");
        assert_eq!(
            graph_with_expanded["expandedModel"],
            crate::expanded_archive::ARCHIVE_FILE
        );
        assert_eq!(
            assets_with_expanded,
            BTreeSet::from([
                font,
                image,
                "source-model.json".into(),
                crate::expanded_archive::ARCHIVE_FILE.into(),
            ])
        );
    }

    #[test]
    fn archive_projects_report_trees_and_preserves_snapshot_evidence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let file = format!("{}-390.html", "a".repeat(64));
        let font = format!("asset-{}.woff2", "b".repeat(64));
        fs::write(root.join(&file), "<p>content</p>").expect("snapshot");
        fs::write(root.join(&font), b"font").expect("font");
        fs::write(
            root.join("graph.json"),
            br#"{"overview":[{"image":"first.png"}]}"#,
        )
        .expect("graph");
        let mut tree: Vec<_> = (0..1024).map(|i| json!({"tag":"div", "id":i})).collect();
        tree.push(json!({
            "tag": "a",
            "id": "nav-pricing",
            "attributes": { "href": "/pricing" },
            "rect": { "x": 16, "y": 24, "width": 88, "height": 32 }
        }));
        tree.push(json!({
            "tag": "a",
            "id": "zero-size",
            "attributes": { "href": "/hidden" },
            "rect": { "x": 0, "y": 0, "width": 0, "height": 20 }
        }));
        let report = json!({
            "cells": [
                {
                    "path":"/home", "width":390, "locale":"ko", "image":"first.png",
                    "localeAudit":{"matched":true},
                    "observation":{
                        "renderTree":tree, "screenEvidence":{"ready":true},
                        "redirectedTo":"/next",
                        "htmlSnapshot":{"file":file, "assets":[font], "fidelity":"full", "omitted":[]},
                        "ignored":"internal"
                    }
                },
                {"path":"/empty", "observation":{"renderTree":[]}},
                {"path":"/invalid", "observation":{"renderTree":false}}
            ],
            "htmlReflow":{"pairs":[{"path":"/home", "locale":"ko", "from":390, "to":1440, "mismatch":0.25}]}
        });
        fs::write(root.join("report.json"), report.to_string()).expect("report");
        let OpenedArchive {
            graph: body,
            images,
            render_trees,
            ..
        } = open_archive(root).expect("open archive");
        let graph: Value =
            serde_json::from_slice(&body.response().expect("response")).expect("graph");
        let first = &graph["cells"][0];
        assert!(first.get("renderTree").is_none());
        assert_eq!(first["renderTreePath"], "render-trees/0.json");
        assert_eq!(first["renderTreeCount"], 1026);
        assert_eq!(
            first["linkAnchors"],
            json!([{"href":"/pricing","rect":{"x":16.0,"y":24.0,"width":88.0,"height":32.0}}])
        );
        assert_eq!(
            serde_json::from_slice::<Value>(render_trees.get(&0).expect("tree 0")).expect("json"),
            Value::Array(tree)
        );
        assert_eq!(first["screenEvidence"], json!({"ready":true}));
        assert_eq!(first["localeAudit"], json!({"matched":true}));
        assert_eq!(first["redirectedTo"], "/next");
        assert!(first.get("observation").is_none());
        assert!(graph["cells"][1].get("renderTree").is_none());
        assert_eq!(graph["cells"][1]["renderTreePath"], "render-trees/1.json");
        assert_eq!(graph["cells"][1]["renderTreeCount"], 0);
        assert_eq!(
            serde_json::from_slice::<Value>(render_trees.get(&1).expect("tree 1")).expect("json"),
            json!([])
        );
        assert!(graph["cells"][2].get("renderTree").is_none());
        assert!(graph["cells"][2].get("renderTreePath").is_none());
        assert!(!render_trees.contains_key(&2));
        assert_eq!(first["snapshot"], graph["overview"][0]["snapshot"]);
        assert_eq!(
            first["snapshot"]["reflow"],
            json!([{"width":1440,"mismatch":0.25}])
        );
        assert_eq!(images, BTreeSet::from(["first.png".into(), file, font]));
    }

    #[test]
    fn archive_keeps_legacy_overview_intact_and_respects_empty_report_cells() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let overview = json!([{"path":"/old", "observation":{"renderTree":[{"tag":"main"}]}}]);
        fs::write(
            root.join("graph.json"),
            json!({"overview":overview}).to_string(),
        )
        .expect("graph");
        let read_archive = || {
            let opened = open_archive(root).expect("open archive");
            let graph =
                serde_json::from_slice::<Value>(&opened.graph.response().expect("response"))
                    .expect("graph");
            (graph, opened.render_trees)
        };
        let (legacy, trees) = read_archive();
        assert_eq!(legacy["overview"], overview);
        assert!(legacy["cells"][0].get("renderTree").is_none());
        assert_eq!(legacy["cells"][0]["renderTreePath"], "render-trees/0.json");
        assert_eq!(legacy["cells"][0]["renderTreeCount"], 1);
        assert_eq!(
            serde_json::from_slice::<Value>(trees.get(&0).expect("legacy tree")).expect("json"),
            overview[0]["observation"]["renderTree"]
        );
        fs::write(root.join("report.json"), br#"{"cells":null}"#).expect("missing cells");
        assert_eq!(read_archive().0, legacy);
        fs::write(root.join("report.json"), br#"{"cells":[]}"#).expect("empty cells");
        let (empty, empty_trees) = read_archive();
        assert_eq!(empty["overview"], overview);
        assert_eq!(empty["cells"], json!([]));
        assert!(empty_trees.is_empty());
    }

    #[test]
    fn parse_render_tree_index_rejects_malformed_paths() {
        assert_eq!(parse_render_tree_index("render-trees/0.json"), Some(0));
        assert_eq!(parse_render_tree_index("render-trees/42.json"), Some(42));
        assert_eq!(parse_render_tree_index("render-trees/01.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/-1.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/.json"), None);
        assert_eq!(parse_render_tree_index("render-trees/0.txt"), None);
        assert_eq!(parse_render_tree_index("render-trees/../0.json"), None);
        assert_eq!(parse_render_tree_index("0.json"), None);
    }
}
