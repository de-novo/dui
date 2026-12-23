//! Captures every state of a GPUI manifest at every width and archives the result.

use super::{
    GpuiRenderer,
    toolchain::{build_fixture, cargo_version, lockfile_versions, rustc_version, select_toolchain},
};
use crate::{Reply, failure, ports::Renderer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

fn state_hash(path: &str, name: &str, input: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(json!(["gpui", path, name, input]).to_string().as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(crate) fn run(project: &Path, manifest: &Path, out: &Path) -> Reply {
    let spec: Value =
        serde_json::from_slice(&fs::read(manifest).map_err(|_| failure(2, "missing spec"))?)
            .map_err(|_| failure(2, "invalid spec"))?;
    let path = spec["path"].as_str().unwrap_or("/").to_owned();
    let mut widths: Vec<u32> = spec["widths"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
        .filter(|&w| w > 0)
        .collect();
    if widths.is_empty() {
        return Err(failure(2, "positive widths required"));
    }
    let states = spec["states"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| failure(2, "states array required for gpui-kit fixture"))?;

    fs::create_dir_all(out).map_err(|e| failure(3, &e.to_string()))?;
    fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(&spec).map_err(|e| failure(3, &e.to_string()))?,
    )
    .map_err(|e| failure(3, &e.to_string()))?;

    if spec["capture"] == false {
        let mut cells = Vec::new();
        for (index, state_def) in states.iter().enumerate() {
            let name = state_def["name"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("state-{index}"));
            let input = &state_def["input"];
            let state_id = state_hash(&path, &name, input);
            for &width in &widths {
                cells.push(json!({
                    "scenario": name,
                    "path": path,
                    "width": width,
                    "input": input,
                    "state": state_id,
                    "planIndex": index,
                    "status": "unverified",
                    "reason": "not-rendered",
                    "elementTreeAvailable": false,
                }));
            }
        }
        let mut coverage = crate::coverage::base(&cells);
        coverage["branchOutcomes"] = json!(0);
        coverage["observedBranchOutcomes"] = json!(0);
        let report = json!({
            "runtime": "gpui-kit",
            "os": env::consts::OS,
            "arch": env::consts::ARCH,
            "versions": lockfile_versions(project),
            "renderPath": "not-rendered",
            "elementTreeAvailable": false,
            "browser": null,
            "path": path,
            "widths": widths,
            "coverage": coverage,
            "cells": cells,
        });
        let base_graph = json!({
            "nodes": [{
                "id": format!("route:{path}"),
                "kind": "screen",
                "path": path,
                "label": path,
            }],
            "edges": [],
        });
        let graph = crate::graph_view::with_cells(base_graph, &report)?;
        fs::write(
            out.join("report.json"),
            serde_json::to_vec(&report).map_err(|e| failure(3, &e.to_string()))?,
        )
        .map_err(|e| failure(3, &e.to_string()))?;
        fs::write(
            out.join("graph.json"),
            serde_json::to_vec(&graph).map_err(|e| failure(3, &e.to_string()))?,
        )
        .map_err(|e| failure(3, &e.to_string()))?;
        return Ok(report);
    }

    let toolchain = select_toolchain();
    let binary = build_fixture(project, toolchain.as_deref())?;
    let versions = lockfile_versions(project);
    let rustc = rustc_version(toolchain.as_deref());
    let cargo = cargo_version(toolchain.as_deref());

    let mut renderer = GpuiRenderer::new(binary);
    let mut cells = Vec::new();
    let mut verified = 0usize;
    let mut unrenderable = 0usize;
    let mut render_path = String::new();
    let mut element_tree_available = false;

    let selected = crate::recheck::targets(out)?;
    if let Some(targets) = &selected {
        widths = targets.iter().map(|t| t.width).collect();
        widths.sort_unstable();
        widths.dedup();
    }
    for (index, state_def) in states.iter().enumerate() {
        let name = state_def["name"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("state-{index}"));
        let input = &state_def["input"];
        let state_id = state_hash(&path, &name, input);

        let mut cell_spec = spec.clone();
        cell_spec["expect"] = state_def["expect"].clone();

        for &width in &widths {
            if selected.as_ref().is_some_and(|targets| {
                !targets
                    .iter()
                    .any(|t| t.width == width && t.state == state_id && t.path == path)
            }) {
                continue;
            }
            let staged =
                tempfile::NamedTempFile::new_in(out).map_err(|e| failure(3, &e.to_string()))?;
            let mut obs = renderer
                .capture(&cell_spec, input, width, staged.path())
                .map_err(|e| failure(3, &e.to_string()))?;

            if let Some(elements) = obs["elements"].as_array() {
                let render_tree = dui_core::diff::accesskit_elements_to_render_tree(elements);
                if !render_tree.is_empty() {
                    obs["renderTree"] = json!(render_tree);
                }
            }

            if render_path.is_empty()
                && let Some(rp) = obs["renderPath"].as_str()
            {
                render_path = rp.to_owned();
            }
            if obs["elementTreeAvailable"] == json!(true) {
                element_tree_available = true;
            }

            let status = obs["status"].as_str().unwrap_or("unverified");
            let reason = obs.get("reason").cloned().unwrap_or(Value::Null);

            if status == "unrenderable" {
                unrenderable += 1;
                cells.push(json!({
                    "scenario": name,
                    "path": path,
                    "width": width,
                    "input": input,
                    "state": state_id,
                    "planIndex": index,
                    "status": "unrenderable",
                    "reason": reason,
                    "elementTreeAvailable": obs["elementTreeAvailable"],
                    "observation": obs,
                }));
                continue;
            }

            let bytes = fs::read(staged.path()).map_err(|e| failure(3, &e.to_string()))?;
            let image_name = format!("{:x}-{width}.png", Sha256::digest(&bytes));
            staged
                .persist(out.join(&image_name))
                .map_err(|e| failure(3, &e.to_string()))?;

            if status == "verified" {
                verified += 1;
            }
            cells.push(json!({
                "scenario": name,
                "path": path,
                "width": width,
                "input": input,
                "state": state_id,
                "planIndex": index,
                "image": image_name,
                "status": status,
                "reason": reason,
                "elementTreeAvailable": obs["elementTreeAvailable"],
                "observation": obs,
            }));
        }
    }

    let renderable = cells.len() - unrenderable;
    let mut coverage = crate::coverage::base(&cells);
    coverage["branchOutcomes"] = json!(0);
    coverage["observedBranchOutcomes"] = json!(0);
    let report = json!({
        "runtime": "gpui-kit",
        "os": env::consts::OS,
        "arch": env::consts::ARCH,
        "toolchain": {
            "rustc": rustc,
            "cargo": cargo,
        },
        "versions": versions,
        "renderPath": if render_path.is_empty() { "unknown" } else { &render_path },
        "elementTreeAvailable": element_tree_available,
        "path": path,
        "widths": widths,
        "coverage": coverage,
        "cells": cells,
    });

    let base_graph = json!({
        "nodes": [{
            "id": format!("route:{path}"),
            "kind": "screen",
            "path": path,
            "label": path,
        }],
        "edges": [],
    });
    let graph = crate::graph_view::with_cells(base_graph, &report)?;
    fs::write(
        out.join("report.json"),
        serde_json::to_vec(&report).map_err(|e| failure(3, &e.to_string()))?,
    )
    .map_err(|e| failure(3, &e.to_string()))?;
    fs::write(
        out.join("graph.json"),
        serde_json::to_vec(&graph).map_err(|e| failure(3, &e.to_string()))?,
    )
    .map_err(|e| failure(3, &e.to_string()))?;

    if verified == renderable && unrenderable == 0 {
        Ok(report)
    } else {
        Err((5, report))
    }
}
