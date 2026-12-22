//! Turns a saved run into the graph, trees and file list the viewer loads.

use super::json_file::read_optional_json;
use serde_json::{Value, json};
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

    // How each snapshot lays out at the screen's other captured widths (#323), by its capture.
    let mut reflow: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for pair in report
        .as_ref()
        .and_then(|r| r["htmlReflow"]["pairs"].as_array())
        .into_iter()
        .flatten()
    {
        if let (Some(to), Some(mismatch)) = (pair["to"].as_u64(), pair["mismatch"].as_f64()) {
            let key = json!([
                pair["path"],
                pair["state"],
                pair["scenario"],
                pair["locale"],
                pair["from"]
            ]);
            reflow
                .entry(key.to_string())
                .or_default()
                .push(json!({"width": to, "mismatch": mismatch}));
        }
    }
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
    let mut cells = Vec::with_capacity(captures.len());
    let mut images = BTreeSet::new();
    let mut split_trees = BTreeSet::new();
    let mut render_trees = BTreeMap::new();
    let mut dims_cache: BTreeMap<String, Option<(u32, u32)>> = BTreeMap::new();
    let mut png_dims = |img: &str| -> Option<(u32, u32)> {
        if let Some(cached) = dims_cache.get(img) {
            return *cached;
        }
        let found = read_png_dimensions(&root.join(img));
        dims_cache.insert(img.to_owned(), found);
        found
    };
    for (cell_index, mut item) in captures.into_iter().enumerate() {
        let mut cell = json!({
            "path": item["path"],
            "width": item["width"],
            "image": item["image"],
            "status": item["status"],
            "reason": item["reason"],
            "state": item["state"],
            "scenario": item["scenario"],
        });
        if let Some(loc) = item.get("locale").filter(|v| v.is_string()) {
            cell["locale"] = loc.clone();
        }
        if let Some(audit) = item.get_mut("localeAudit").filter(|v| v.is_object()) {
            cell["localeAudit"] = audit.take();
        }
        if let Some(observation) = item.get_mut("observation")
            && let Some(evidence) = observation.get_mut("screenEvidence")
        {
            cell["screenEvidence"] = evidence.take();
        }
        let raw_tree = item
            .get_mut("observation")
            .and_then(|obs| obs.get_mut("renderTree"))
            .filter(|v| v.is_array())
            .map(Value::take)
            .or_else(|| {
                item.get_mut("renderTree")
                    .filter(|v| v.is_array())
                    .map(Value::take)
            });
        if let Some(tree) = raw_tree {
            if let Some(nodes) = tree.as_array() {
                let anchors = extract_link_anchors(nodes);
                if !anchors.is_empty() {
                    cell["linkAnchors"] = Value::Array(anchors);
                }
                cell["renderTreePath"] = json!(format!("render-trees/{cell_index}.json"));
                cell["renderTreeCount"] = json!(nodes.len());
                render_trees.insert(
                    cell_index,
                    serde_json::to_vec(&tree).map_err(|e| e.to_string())?,
                );
            }
        } else if let Some(path) = item.get("renderTreePath").and_then(Value::as_str)
            && parse_render_tree_index(path) == Some(cell_index)
        {
            split_trees.insert(cell_index);
            cell["renderTreePath"] = json!(path);
            if let Some(count) = item.get("renderTreeCount").filter(|v| v.is_u64()) {
                cell["renderTreeCount"] = count.clone();
            }
        }
        if cell.get("linkAnchors").is_none()
            && let Some(anchors) = item.get_mut("linkAnchors").filter(|v| v.is_array())
        {
            cell["linkAnchors"] = anchors.take();
        }
        if let Some(path) = item["observation"]["redirectedTo"].as_str() {
            cell["redirectedTo"] = json!(path);
        }
        if let Some(img) = item["image"].as_str()
            && is_safe_png_name(img)
        {
            images.insert(img.to_owned());
            if let Some((iw, ih)) = png_dims(img) {
                cell["imageWidth"] = json!(iw);
                cell["imageHeight"] = json!(ih);
            }
            // The small copy map cards draw while they are small on screen (#350).
            let thumbnail = dui_app::thumbnail::name(img);
            if root.join(&thumbnail).is_file() {
                images.insert(thumbnail.clone());
                cell["thumbnail"] = json!(thumbnail);
            }
        }
        // The HTML copy of the capture (docs/en/web-viewer.md#html-cards).
        let snapshot = &item["observation"]["htmlSnapshot"];
        if let Some(file) = snapshot["file"].as_str()
            && is_safe_snapshot_name(file)
            && root.join(file).is_file()
        {
            images.insert(file.to_owned());
            // Fonts and images the snapshot shares with others of the run.
            for asset in snapshot["assets"].as_array().into_iter().flatten() {
                if let Some(name) = asset.as_str()
                    && crate::snapshot_assets::is_asset_name(name)
                {
                    images.insert(name.to_owned());
                }
            }
            cell["snapshot"] = json!({
                "file": file,
                "fidelity": snapshot["fidelity"],
                "omitted": snapshot["omitted"].as_array().map_or(0, Vec::len),
            });
            let key = json!([
                item["path"],
                item["state"],
                item["scenario"],
                item["locale"],
                item["width"]
            ]);
            if let Some(pairs) = reflow.get(&key.to_string()) {
                cell["snapshot"]["reflow"] = json!(pairs);
            }
        }
        cells.push(cell);
    }
    // Overview entries are the map cards; they get the snapshot of the capture with their image.
    let snapshots: BTreeMap<String, Value> = cells
        .iter()
        .filter_map(|c| Some((c["image"].as_str()?.to_owned(), c.get("snapshot")?.clone())))
        .collect();
    if let Some(overview) = graph["overview"].as_array_mut() {
        for item in overview {
            if let Some(snapshot) = item["image"].as_str().and_then(|img| snapshots.get(img)) {
                item["snapshot"] = snapshot.clone();
            }
            if let Some(img) = item["image"].as_str().map(str::to_owned)
                && is_safe_png_name(&img)
            {
                images.insert(img.clone());
                if let Some((iw, ih)) = png_dims(&img) {
                    item["imageWidth"] = json!(iw);
                    item["imageHeight"] = json!(ih);
                }
                let thumbnail = dui_app::thumbnail::name(&img);
                if root.join(&thumbnail).is_file() {
                    images.insert(thumbnail.clone());
                    item["thumbnail"] = json!(thumbnail);
                }
            }
        }
    }
    if let Some(obj) = graph.as_object_mut() {
        obj.insert("cells".into(), Value::Array(cells));
        if root.join("source-model.json").is_file() {
            obj.insert("sourceModel".into(), json!("source-model.json"));
            images.insert("source-model.json".into());
            if root.join(crate::expanded_archive::ARCHIVE_FILE).is_file() {
                obj.insert(
                    "expandedModel".into(),
                    json!(crate::expanded_archive::ARCHIVE_FILE),
                );
                images.insert(crate::expanded_archive::ARCHIVE_FILE.into());
            }
            // Fonts and other local media share the same flat, content-addressed
            // manifest. No model tree is needed to discover these files.
            for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if crate::snapshot_assets::is_asset_name(&name) && entry.path().is_file() {
                    images.insert(name);
                }
            }
            if root.join(crate::source_inputs::ARCHIVE_FILE).is_file() {
                obj.insert(
                    "sourceInputs".into(),
                    json!(crate::source_inputs::ARCHIVE_FILE),
                );
                images.insert(crate::source_inputs::ARCHIVE_FILE.into());
            }
        }
    }
    let body = if graph["nodes"].as_array().is_some_and(|nodes| {
        nodes
            .iter()
            .any(|n| n["sourcePreview"]["status"] == "ready")
    }) {
        ArchiveGraph::SourcePreviews(graph)
    } else {
        ArchiveGraph::Static(serde_json::to_vec(&graph).map_err(|e| e.to_string())?)
    };
    Ok(OpenedArchive {
        graph: body,
        images,
        render_trees,
        split_trees,
    })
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
