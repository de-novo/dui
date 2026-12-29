//! Validate files before letting the viewer load any project.
use super::{
    MODELS, evidence, list, projection, required,
    screens::{self, Card},
    string, text,
};
use crate::{Result, canvas, catalog, files, pack, pixels};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
};

pub(super) struct Archive {
    pub runs: Vec<Value>,
    pub summary: Vec<Value>,
    pub plans: BTreeMap<(String, u32), Vec<Card>>,
    pub oss: BTreeSet<String>,
}

// Ajv 2020 is the same Node-only schema compiler used by dui-check model.
// Keep a single compiler alive and require one reply for each model.
struct Schema {
    child: Child,
    reader: BufReader<std::process::ChildStdout>,
}
impl Schema {
    fn start() -> Result<Self> {
        let mut child = Command::new("node")
            .args([
                "scripts/validate-schema.mts",
                "schemas/source-model.v1.schema.json",
                "--relaxed",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let reader = BufReader::new(child.stdout.take().ok_or("Missing schema output")?);
        Ok(Self { child, reader })
    }
    fn validate(&mut self, model: &Value, label: &str) -> Result {
        let input = self.child.stdin.as_mut().ok_or("Missing schema input")?;
        input.write_all(b"{\"value\":")?;
        input.write_all(&serde_json::to_vec(model)?)?;
        input.write_all(b"}\n")?;
        let mut reply = String::new();
        self.reader.read_line(&mut reply)?;
        ensure!(
            reply.trim() == "null",
            "{label} schema validation failed: {reply}"
        );
        Ok(())
    }
}
impl Drop for Schema {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.wait();
    }
}

const PRODUCTS: [(&str, &str, &str); 2] = [
    ("/en/products/tea", "en", "Green tea"),
    ("/ko/products/rice", "ko", "이천 쌀"),
];

fn products(graph: &Value, cells: &[Value]) -> Result {
    let mut paths: Vec<_> = list(&graph["screenDiscovery"]["routeStates"], "rows")
        .iter()
        .map(|r| text(r, "path"))
        .collect();
    paths.sort();
    ensure!(
        paths == PRODUCTS.map(|p| p.0) && cells.len() == 4,
        "Both URLs must come from the build"
    );
    for (i, (route, locale, title)) in PRODUCTS.into_iter().enumerate() {
        ensure!(
            list(graph, "edges").iter().any(|e| e["kind"] == "linksTo"
                && e["source"] == format!("route:{route}")
                && e["target"] == format!("route:{}", PRODUCTS[1 - i].0)),
            "Missing product link from {route}"
        );
        for width in [390, 1440] {
            let cell = cells
                .iter()
                .find(|c| c["path"] == route && c["width"] == width)
                .ok_or("Missing product capture")?;
            ensure!(
                !text(cell, "image").is_empty()
                    && cell["status"] == "verified"
                    && cell["locale"] == locale
                    && list(cell, "renderTree")
                        .iter()
                        .find(|n| n["tag"] == "h1")
                        .is_some_and(|n| n["text"] == title),
                "{route} at {width}"
            );
        }
    }
    Ok(())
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

pub(super) fn verify(dir: &Path, locale: bool) -> Result<Archive> {
    let runs = if locale {
        vec![json!({"key":"locale-products"})]
    } else {
        manifest(dir)?
    };
    let specs = catalog::projects()?;
    let oss = specs
        .iter()
        .filter(|p| p.archive.is_some())
        .map(|p| p.key.clone())
        .collect();
    let mut summary = vec![];
    let mut plans = BTreeMap::new();
    let private = projection::roots()?;
    let mut schema = Schema::start()?;
    for run in &runs {
        let key = string(run, "key")?;
        let path = dir.join(key);
        let capture = run["captureOnly"] == true;
        let comparison = run["comparisonOnly"] == true;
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
        let graph: Value = files::json(&path.join("graph.json"))?;
        projection::check(&graph, &private)?;
        let mut captured = None;
        for name in ["capture.json", "audit.json", "overview.json"] {
            if path.join(name).exists() {
                let value = files::json(&path.join(name))?;
                projection::check(&value, &private)?;
                if name == "capture.json" {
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
                    == files::read(Path::new(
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
                let model: Value = files::json(&path.join(name))?;
                let label = format!("{key}/{name}");
                ensure!(
                    !required(&model, "screens")?.is_empty()
                        && !required(&model, "components")?.is_empty(),
                    "{label}"
                );
                projection::check(&model, &private)?;
                schema.validate(&model, &label)?;
                if width == 0 {
                    source = list(&model, "screens").to_vec();
                    screens::graph_ids(&graph, &source)?;
                    continue;
                }
                ensure!(
                    model["environment"]["scrollbar"]["type"] == "overlay",
                    "{label} missing overlay"
                );
                if locale {
                    for (route, _, title) in PRODUCTS {
                        ensure!(
                            screens::heading(&model, route).as_deref() == Some(title),
                            "{label} {route}"
                        );
                    }
                }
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
        if locale {
            products(&graph, cells)?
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
        let [populated, ready, native] = counts(&graph, cells, key)?;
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

pub(super) fn counts(graph: &Value, cells: &[Value], key: &str) -> Result<[usize; 3]> {
    let populated = cells
        .iter()
        .filter(|c| list(c, "renderTree").len() >= 10)
        .count();
    let nodes = list(graph, "nodes");
    let ready = nodes
        .iter()
        .filter(|n| {
            n["sourcePreview"]["status"] == "ready"
                && list(&n["sourcePreview"]["scene"], "frames").len() >= 2
        })
        .count();
    let native = nodes
        .iter()
        .filter(|n| !n["nativeSource"].is_null() && n["nativeSource"] != false)
        .count();
    ensure!(
        populated >= 2 || ready >= 2 || native >= 2,
        "Self-dogfood gate failed: {key} blank capture detected"
    );
    Ok([populated, ready, native])
}
