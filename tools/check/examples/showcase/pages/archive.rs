//! Validate the published files before the viewer loads any project.
use super::{
    MODELS, evidence, export, list, projection, required,
    screens::{self, Card},
    string, text,
};
use crate::{Result, canvas, catalog, files, json_schema::Schema, pack, pixels, repository};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// The map of a run, which must exist, and the reports that may.
const REPORTS: [&str; 4] = ["graph.json", "capture.json", "audit.json", "overview.json"];

pub(super) struct Archive {
    pub runs: Vec<Value>,
    pub summary: Vec<Value>,
    pub plans: BTreeMap<(String, u32), Vec<Card>>,
    pub oss: BTreeSet<String>,
}

pub(super) fn manifest(dir: &Path) -> Result<Vec<Value>> {
    let runs: Vec<Value> = files::json(&dir.join("runs.json"))?;
    ensure!(!runs.is_empty(), "runs.json is empty");
    ensure!(
        !runs.iter().any(|r| r["key"] == "locale-products"),
        "Local fixture in public runs"
    );
    ensure!(
        dir.join("locale-products")
            .symlink_metadata()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
        "Stale local fixture in public archive"
    );
    let mut seen = BTreeSet::new();
    for run in &runs {
        let key = string(run, "key")?;
        ensure!(
            catalog::is_relative(key) && key != "." && !key.contains('/'),
            "Invalid run key"
        );
        ensure!(seen.insert(key), "Duplicate run keys");
    }
    Ok(runs)
}

/// Reads a published file that holds no private path and no script.
pub(super) fn public(dir: &Path, file: &str, private: &[String]) -> Result<Value> {
    let value = files::json(&dir.join(file))?;
    projection::check_file(file, &value, private)?;
    Ok(value)
}

/// Checks the published files that [`verify`] does not read itself, such as state models and
/// comparison results.
pub(super) fn others(dir: &Path, key: &str, read: &[&str], private: &[String]) -> Result {
    for entry in fs::read_dir(dir.join(key))? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name.ends_with(".json") && !read.contains(&name.as_ref()) {
            public(dir, &format!("{key}/{name}"), private)?;
        }
    }
    Ok(())
}

pub(super) fn verify(dir: &Path) -> Result<Archive> {
    let runs = manifest(dir)?;
    let specs = catalog::projects()?;
    let oss = specs
        .iter()
        .filter(|p| p.archive.is_some())
        .map(|p| p.key.clone())
        .collect();
    let mut summary = vec![];
    let mut plans = BTreeMap::new();
    let private = projection::roots()?;
    public(dir, "runs.json", &private)?;
    let schema = files::json(&repository().join("schemas/source-model.v1.schema.json"))?;
    let schema = Schema::new(schema, true)?;
    for run in &runs {
        let key = string(run, "key")?;
        let path = dir.join(key);
        let capture = run["captureOnly"] == true;
        let comparison = run["comparisonOnly"] == true;
        let read: &[_] = match (comparison, capture) {
            (true, _) => &[],
            (false, true) => &REPORTS,
            (false, false) => &[&REPORTS[..], &["source-model.json"], &MODELS].concat(),
        };
        others(dir, key, read, &private)?;
        let mut row = json!({"key":key,"cells":0,"populated":0,"readyPreviews":0});
        if let Some(spec) = specs.iter().find(|p| p.key == key) {
            if spec.canvas_sha256.is_some() {
                ensure!(
                    capture && !comparison && run["comparison"].is_null(),
                    "{key} must be captureOnly"
                );
                canvas::check(spec, &path)?;
            } else {
                ensure!(
                    !capture
                        && comparison == spec.archive.is_none()
                        && run["comparison"] == serde_json::to_value(pack::check(spec, &path)?)?,
                    "{key} invalid comparison"
                );
                for frame in required(&run["comparison"], "frames")? {
                    let original = files::read(&path.join(string(frame, "original")?))?;
                    let other = &frame["reconstruction"];
                    let result = if other.is_null() {
                        None
                    } else {
                        Some(files::read(&path.join(string(other, "image")?))?)
                    };
                    ensure!(
                        pixels::measure(&original, result.as_deref())?
                            == other["changedPixels"].as_u64().unwrap_or(0),
                        "{key} pixel count mismatch"
                    );
                }
                if comparison {
                    row["comparison"] = true.into();
                    row["comparisonOnly"] = true.into();
                    summary.push(row);
                    continue;
                }
            }
        } else {
            ensure!(
                !comparison && run["comparison"].is_null(),
                "Unexpected comparison for {key}"
            );
        }
        let graph = public(dir, &format!("{key}/graph.json"), &private)?;
        let mut captured = None;
        for name in &REPORTS[1..] {
            if path.join(name).exists() {
                let value = public(dir, &format!("{key}/{name}"), &private)?;
                if *name == "capture.json" {
                    captured = Some(value);
                }
            }
        }
        for name in [
            "snapshot.json",
            "browserless-next",
            "browserless-dom.json",
            "executed-document.json",
        ] {
            ensure!(!path.join(name).exists(), "{key}/{name}");
        }
        let inputs = path.join("source-inputs.json");
        if key == "workspace" {
            ensure!(
                files::read(&inputs)?
                    == files::read(&repository().join(
                        "adapters/render-gpui/fixtures/showcase/workspace/source-inputs.json"
                    ))?,
                "Workspace inputs differ"
            );
        } else {
            ensure!(!inputs.exists(), "Unexpected source inputs for {key}");
        }
        let cells = match &captured {
            Some(c) => required(c, "cells")?,
            None => super::rows(&graph, "cells")?,
        };
        if !capture {
            let mut source = vec![];
            let mut primary = vec![];
            for (name, width) in [
                ("source-model.json", 0),
                (MODELS[0], 390),
                (MODELS[1], 1440),
            ] {
                let label = format!("{key}/{name}");
                let model = public(dir, &label, &private)?;
                ensure!(
                    !required(&model, "screens")?.is_empty()
                        && !required(&model, "components")?.is_empty(),
                    "{label}"
                );
                let problems = schema.problems("", &model)?;
                ensure!(problems.is_empty(), "{label}: {}", problems.join(", "));
                if width == 0 {
                    source = list(&model, "screens").to_vec();
                    screens::graph_ids(&graph, &source)?;
                    continue;
                }
                ensure!(
                    model["environment"]["scrollbar"]["type"] == "overlay",
                    "{label} missing overlay"
                );
                let [executed, unverified] = evidence::require_executed(&source, &model, &label)?;
                println!(
                    "[pages-execution] {key} {name} {}",
                    json!({"executed":executed,"unverified":unverified})
                );
                let records = screens::records(&model)?;
                if width == 390 {
                    primary = records.clone();
                    row["modelScreens"] = primary.len().into();
                }
                plans.insert((key.to_owned(), width), screens::plan(&primary, records)?);
            }
            if matches!(key, "workspace" | "dispatch") {
                ensure!(cells.is_empty(), "{key} must have no capture cells");
                summary.push(row);
                continue;
            }
        }
        if key == "native-source-preview" {
            let mut runtimes: Vec<_> = cells
                .iter()
                .map(|c| (text(c, "scenario"), text(c, "status")))
                .collect();
            runtimes.sort();
            ensure!(
                capture && runtimes == [("android", "unverified"), ("ios", "unverified")],
                "Expected unverified iOS and Android captures"
            );
        }
        for cell in cells {
            let image = text(cell, "image");
            if !image.is_empty() {
                ensure!(
                    catalog::is_relative(image)
                        && path
                            .join(image)
                            .metadata()
                            .is_ok_and(|m| m.is_file() && m.len() >= 1000),
                    "Missing or empty PNG {image} in {key}"
                );
            }
        }
        let [populated, ready, native] = export::content(&graph, cells, key)?;
        if key == "home-assistant-ios" {
            ensure!(
                capture
                    && native >= 200
                    && !cells.is_empty()
                    && cells
                        .iter()
                        .all(|c| c["scenario"] == "ios" && c["status"] == "unverified"),
                "{key}: expected 200+ declarations and unverified iOS captures"
            );
        }
        row["cells"] = cells.len().into();
        row["populated"] = populated.into();
        row["readyPreviews"] = ready.into();
        row["comparison"] = (!run["comparison"].is_null()).into();
        if capture {
            row["captureOnly"] = true.into();
        }
        summary.push(row);
    }
    Ok(Archive {
        runs,
        plans,
        oss,
        summary,
    })
}
