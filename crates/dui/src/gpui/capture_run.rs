//! Captures every state of a GPUI manifest at every width and archives the result.

use super::{
    GpuiRenderer,
    toolchain::{build_fixture, cargo_version, lockfile_versions, rustc_version, select_toolchain},
};
use crate::{Reply, failure, ports::Renderer, recheck};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

/// Captures the states of a manifest, or only lists them when it says `"capture": false`.
pub(crate) fn run(project: &Path, manifest: &Path, out: &Path) -> Reply {
    let mut plan = CapturePlan::read(manifest)?;
    fs::create_dir_all(out).map_err(io_failure)?;
    fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(&plan.spec).map_err(io_failure)?,
    )
    .map_err(io_failure)?;
    if plan.spec["capture"] == false {
        let report = not_rendered_report(project, &plan);
        archive_report(out, &plan.path, &report)?;
        return Ok(report);
    }

    let toolchain = select_toolchain();
    let binary = build_fixture(project, toolchain.as_deref())?;
    let versions = lockfile_versions(project);
    let rustc = rustc_version(toolchain.as_deref());
    let cargo = cargo_version(toolchain.as_deref());

    let selected = recheck::targets(out)?;
    if let Some(targets) = &selected {
        plan.widths = targets.iter().map(|target| target.width).collect();
        plan.widths.sort_unstable();
        plan.widths.dedup();
    }
    let mut captures = Captures::default();
    let mut renderer = GpuiRenderer::new(binary);
    captures.capture_all(&mut renderer, &plan, selected.as_deref(), out)?;

    let report = json!({
        "runtime": "gpui-kit",
        "os": env::consts::OS,
        "arch": env::consts::ARCH,
        "toolchain": {
            "rustc": rustc,
            "cargo": cargo,
        },
        "versions": versions,
        "renderPath": captures.render_path.as_deref().unwrap_or("unknown"),
        "elementTreeAvailable": captures.element_tree_available,
        "path": plan.path,
        "widths": plan.widths,
        "coverage": coverage(&captures.cells),
        "cells": captures.cells,
    });
    archive_report(out, &plan.path, &report)?;
    if captures.all_verified {
        Ok(report)
    } else {
        Err((5, report))
    }
}

fn io_failure(error: impl std::fmt::Display) -> (u8, Value) {
    failure(3, &error.to_string())
}

/// What a manifest asks for.
struct CapturePlan {
    spec: Value,
    path: String,
    widths: Vec<u32>,
    states: Vec<PlannedState>,
}

struct PlannedState {
    index: usize,
    name: String,
    input: Value,
    expect: Value,
    id: String,
}

impl CapturePlan {
    fn read(manifest: &Path) -> Result<Self, (u8, Value)> {
        let bytes = fs::read(manifest).map_err(|_| failure(2, "missing spec"))?;
        let spec: Value = serde_json::from_slice(&bytes).map_err(|_| failure(2, "invalid spec"))?;
        let path = spec["path"].as_str().unwrap_or("/").to_owned();
        let widths: Vec<u32> = spec["widths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|width| u32::try_from(width.as_u64()?).ok())
            .filter(|&width| width > 0)
            .collect();
        if widths.is_empty() {
            return Err(failure(2, "positive widths required"));
        }
        let states = spec["states"]
            .as_array()
            .filter(|states| !states.is_empty())
            .ok_or_else(|| failure(2, "states array required for gpui-kit fixture"))?
            .iter()
            .enumerate()
            .map(|(index, state)| PlannedState::new(&path, index, state))
            .collect();
        Ok(Self {
            path,
            widths,
            states,
            spec,
        })
    }
}

impl PlannedState {
    fn new(path: &str, index: usize, state: &Value) -> Self {
        let name = state["name"]
            .as_str()
            .map_or_else(|| format!("state-{index}"), str::to_owned);
        let input = state["input"].clone();
        Self {
            index,
            id: state_hash(path, &name, &input),
            name,
            input,
            expect: state["expect"].clone(),
        }
    }

    /// The part of a report cell that is known before the state is captured.
    fn cell(&self, path: &str, width: u32) -> Value {
        json!({
            "scenario": self.name,
            "path": path,
            "width": width,
            "input": self.input,
            "state": self.id,
            "planIndex": self.index,
        })
    }
}

fn state_hash(path: &str, name: &str, input: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(json!(["gpui", path, name, input]).to_string().as_bytes());
    format!("{:x}", hasher.finalize())
}

fn not_rendered_report(project: &Path, plan: &CapturePlan) -> Value {
    let mut cells = Vec::new();
    for state in &plan.states {
        for &width in &plan.widths {
            let mut cell = state.cell(&plan.path, width);
            cell["status"] = json!("unverified");
            cell["reason"] = json!("not-rendered");
            cell["elementTreeAvailable"] = json!(false);
            cells.push(cell);
        }
    }
    json!({
        "runtime": "gpui-kit",
        "os": env::consts::OS,
        "arch": env::consts::ARCH,
        "versions": lockfile_versions(project),
        "renderPath": "not-rendered",
        "elementTreeAvailable": false,
        "browser": null,
        "path": plan.path,
        "widths": plan.widths,
        "coverage": coverage(&cells),
        "cells": cells,
    })
}

/// A GPUI manifest declares its states, so no branch outcomes are counted.
fn coverage(cells: &[Value]) -> Value {
    let mut coverage = crate::coverage::base(cells);
    coverage["branchOutcomes"] = json!(0);
    coverage["observedBranchOutcomes"] = json!(0);
    coverage
}

/// Writes `report.json` and the graph of its one screen and cells.
fn archive_report(out: &Path, path: &str, report: &Value) -> Result<(), (u8, Value)> {
    let screen = json!({
        "nodes": [{
            "id": format!("route:{path}"),
            "kind": "screen",
            "path": path,
            "label": path,
        }],
        "edges": [],
    });
    let graph = crate::graph_view::with_cells(screen, report)?;
    for (name, document) in [("report.json", report), ("graph.json", &graph)] {
        let bytes = serde_json::to_vec(document).map_err(io_failure)?;
        fs::write(out.join(name), bytes).map_err(io_failure)?;
    }
    Ok(())
}

/// The captured cells and what the renderer said about itself.
struct Captures {
    cells: Vec<Value>,
    all_verified: bool,
    /// The first render path that a capture names.
    render_path: Option<String>,
    element_tree_available: bool,
}

impl Default for Captures {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            all_verified: true,
            render_path: None,
            element_tree_available: false,
        }
    }
}

impl Captures {
    fn capture_all(
        &mut self,
        renderer: &mut GpuiRenderer,
        plan: &CapturePlan,
        selected: Option<&[recheck::Target]>,
        out: &Path,
    ) -> Result<(), (u8, Value)> {
        for state in &plan.states {
            let mut spec = plan.spec.clone();
            spec["expect"] = state.expect.clone();
            for &width in &plan.widths {
                let wanted = selected.is_none_or(|targets| {
                    targets.iter().any(|target| {
                        target.width == width
                            && target.state == state.id
                            && target.path == plan.path
                    })
                });
                if wanted {
                    let cell = state.cell(&plan.path, width);
                    self.capture(renderer, &spec, width, cell, out)?;
                }
            }
        }
        Ok(())
    }

    fn capture(
        &mut self,
        renderer: &mut GpuiRenderer,
        spec: &Value,
        width: u32,
        mut cell: Value,
        out: &Path,
    ) -> Result<(), (u8, Value)> {
        let staged = tempfile::NamedTempFile::new_in(out).map_err(io_failure)?;
        let mut observation = renderer
            .capture(spec, &cell["input"], width, staged.path())
            .map_err(io_failure)?;
        self.observe(&mut observation);
        let status = observation["status"].as_str().unwrap_or("unverified");
        self.all_verified &= status == "verified";
        if status != "unrenderable" {
            let bytes = fs::read(staged.path()).map_err(io_failure)?;
            let image = format!("{:x}-{width}.png", Sha256::digest(&bytes));
            staged.persist(out.join(&image)).map_err(io_failure)?;
            cell["image"] = json!(image);
        }
        cell["status"] = json!(status);
        cell["reason"] = observation["reason"].clone();
        cell["elementTreeAvailable"] = observation["elementTreeAvailable"].clone();
        cell["observation"] = observation;
        self.cells.push(cell);
        Ok(())
    }

    fn observe(&mut self, observation: &mut Value) {
        if let Some(elements) = observation["elements"].as_array() {
            let render_tree = dui_core::diff::accesskit_elements_to_render_tree(elements);
            if !render_tree.is_empty() {
                observation["renderTree"] = json!(render_tree);
            }
        }
        if self.render_path.is_none() {
            self.render_path = observation["renderPath"]
                .as_str()
                .filter(|path| !path.is_empty())
                .map(str::to_owned);
        }
        self.element_tree_available |= observation["elementTreeAvailable"] == true;
    }
}
