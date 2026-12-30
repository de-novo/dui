//! Export a captured run as an archive that a viewer can publish. Private inputs stay in the run.
use super::{MODELS, list, projection, required};
use crate::{Result, VIEWPORTS, catalog, command, files, overview};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Seek},
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

/// CPU time one screen may use. The heaviest showcase screen needs about the default of the CLI,
/// so slower machines crossed that.
const SCREEN_EXECUTION_MS: &str = "20000";
const REPORT_LIMIT: u64 = 64 * 1024 * 1024;
const AUDIT_LIMIT: u64 = 16 * 1024 * 1024;

fn write(path: &Path, value: &Value) -> Result {
    Ok(fs::write(path, serde_json::to_vec(value)?)?)
}

fn dimensions(path: &Path) -> Option<[u32; 2]> {
    let mut header = [0; 24];
    fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    files::png_size(&header).filter(|[width, height]| *width > 0 && *height > 0)
}

/// What the archive keeps of one captured cell.
fn cell(run: &Path, raw: &Value) -> Value {
    let mut entry = json!({"image":raw["image"].as_str()});
    for key in [
        "path",
        "scenario",
        "state",
        "width",
        "planIndex",
        "status",
        "reason",
        "locale",
        "overlay",
    ] {
        if let Some(value) = raw.get(key) {
            entry[key] = value.clone();
        }
    }
    if let Some(image) = raw["image"].as_str()
        && catalog::is_relative(image)
        && let Some([width, height]) = dimensions(&run.join(image))
    {
        entry["imageWidth"] = width.into();
        entry["imageHeight"] = height.into();
    }
    let seen = &raw["observation"];
    for (key, kept) in [
        ("screenEvidence", seen["screenEvidence"].is_object()),
        ("redirectedTo", seen["redirectedTo"].is_string()),
        ("renderTree", seen["renderTree"].is_array()),
        ("localeAudit", seen["localeAudit"].is_object()),
    ] {
        if kept {
            entry[key] = seen[key].clone();
        }
    }
    entry
}

/// The graph of a run with the captures and discoveries of its report.
pub(super) fn enrich(run: &Path) -> Result<Value> {
    let mut graph: Value = files::json(&run.join("graph.json"))?;
    // An archive carries the captures and the model, never the local execution bundle.
    graph
        .as_object_mut()
        .ok_or("Invalid archive graph")?
        .remove("sourceInputs");
    let file = run.join("report.json");
    if !file.exists() {
        return Ok(graph);
    }
    let report: Value = files::json(&file)?;
    let cells: Vec<_> = list(&report, "cells")
        .iter()
        .map(|raw| cell(run, raw))
        .collect();
    graph["cells"] = cells.into();
    for (key, name) in [
        ("sourceModel", "source-model.json"),
        ("expandedModel", "expanded-model.json"),
    ] {
        if run.join(name).exists() {
            graph[key] = name.into();
        }
    }
    for key in ["screenDiscovery", "locales"] {
        if !report[key].is_null() {
            graph[key] = report[key].clone();
        }
    }
    Ok(graph)
}

/// Every retained screen either ran or fell back. Only a screen that ran can be unverified.
pub(super) fn diagnostics(report: &Value, screens: usize) -> Result {
    let count = |key: &str| report["execution"][key].as_u64();
    let complete = count("executed")
        .zip(count("unverified"))
        .zip(count("staticFallback"))
        .is_some_and(|((executed, unverified), fallback)| {
            unverified <= executed && executed.checked_add(fallback) == Some(screens as u64)
        });
    ensure!(complete, "Invalid Pages execution diagnostics");
    Ok(())
}

/// The CLI runs the screens of one viewport one after another. This deadline for all of them does
/// not change the limits of a single run.
pub(super) fn deadline(screens: usize) -> Duration {
    Duration::from_secs((screens as u64).saturating_mul(90).clamp(300, 900))
}

pub(super) fn expand_command(
    binary: &Path,
    input: &Path,
    output: &Path,
    [width, height]: [u32; 2],
    home: &str,
) -> Command {
    let mut command = Command::new(binary);
    command
        .args(["expand", "--all-screens"])
        .arg(input)
        .args(["--width", &width.to_string()])
        .args(["--height", &height.to_string()])
        .arg("--out")
        .arg(output)
        .args(["--scrollbar", "overlay", "--execute"])
        .args(["--execute-timeout-ms", SCREEN_EXECUTION_MS])
        .env("HOME", home)
        .env("DUI_OFFLINE", "1");
    command
}

/// Expands every screen at both sizes and publishes the results. Names them in the graph.
fn expand(
    binary: &Path,
    run: &Path,
    destination: &Path,
    home: &str,
    graph: &mut Value,
    products: bool,
) -> Result {
    let input = run.join("source-model.json");
    let screens = required(&files::json(&input)?, "screens")?.len();
    ensure!(screens > 0, "Captured model has no screens");
    let mut models = vec![];
    for (size, name) in VIEWPORTS.into_iter().zip(MODELS) {
        let [width, height] = size;
        let output = run.join(format!("pages-{name}"));
        let started = Instant::now();
        let reply = command::output(
            &mut expand_command(binary, &input, &output, size, home),
            deadline(screens),
            REPORT_LIMIT,
        )
        .map_err(|error| format!("Failed to expand at {width}×{height}: {error}"))?;
        let report: Value = serde_json::from_str(&reply)?;
        ensure!(
            report["screens"] == screens,
            "Failed to expand at {width}×{height}: {reply}"
        );
        diagnostics(&report, screens)?;
        eprintln!(
            "[pages-demo] {width}×{height} screens={screens} elapsedMs={} {}",
            started.elapsed().as_millis(),
            report["execution"]
        );
        projection::publish(&output, &destination.join(name), home, true, products)?;
        models.push(json!({"width":width,"height":height,"expandedModel":name}));
    }
    graph["viewportModels"] = models.into();
    graph["expandedModel"] = MODELS[0].into();
    Ok(())
}

/// Publishes the audit of a run. Findings give the audit an exit code of its own, so only its
/// report counts.
fn audit(binary: &Path, run: &Path, destination: &Path, home: &str, private: &[String]) -> Result {
    let mut stdout = tempfile::tempfile()?;
    Command::new(binary)
        .arg("audit")
        .arg(run)
        .env("HOME", home)
        .stdout(stdout.try_clone()?)
        .status()?;
    ensure!(
        stdout.metadata()?.len() <= AUDIT_LIMIT,
        "dui audit printed more than {AUDIT_LIMIT} bytes"
    );
    stdout.rewind()?;
    let mut text = String::new();
    stdout.read_to_string(&mut text)?;
    if text.trim().is_empty() {
        return Ok(());
    }
    let mut audit: Value = serde_json::from_str(&text)?;
    // The absolute path of the temporary run.
    audit.as_object_mut().ok_or("Invalid audit")?.remove("run");
    projection::check_file("audit.json", &audit, private)?;
    write(&destination.join("audit.json"), &audit)
}

/// An archive must show something: drawn cells, source previews or native declarations. Returns
/// how many it has of each.
pub(super) fn content(graph: &Value, cells: &[Value], name: &str) -> Result<[usize; 3]> {
    let nodes = list(graph, "nodes");
    let drawn = cells
        .iter()
        .filter(|cell| list(cell, "renderTree").len() >= 10)
        .count();
    let previews = nodes
        .iter()
        .map(|node| &node["sourcePreview"])
        .filter(|preview| {
            preview["status"] == "ready" && list(&preview["scene"], "frames").len() >= 2
        })
        .count();
    let native = nodes
        .iter()
        .filter(|node| !node["nativeSource"].is_null())
        .count();
    ensure!(
        drawn >= 2 || previews >= 2 || native >= 2,
        "Refusing blank capture for {name}: only {drawn}/{} cells had >=10 rendered DOM nodes and {previews} ready source previews",
        cells.len()
    );
    Ok([drawn, previews, native])
}

/// A captured run already has its source map. A second map would separate the captured locale
/// rows from their screens.
fn export(binary: &Path, run: &Path, destination: &Path, home: &str) -> Result<Value> {
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Missing archive name")?;
    let products = name == "locale-products";
    let mut graph = enrich(run)?;
    fs::create_dir_all(destination)?;
    expand(binary, run, destination, home, &mut graph, products)?;
    if products {
        projection::stage(run, destination)?;
    }
    let private = [home.to_owned(), run.display().to_string()];
    projection::check_file("graph.json", &graph, &private)?;
    write(&destination.join("graph.json"), &graph)?;
    write(
        &destination.join("overview.json"),
        &overview::decode(&graph)?,
    )?;
    audit(binary, run, destination, home, &private)?;
    let model = "source-model.json";
    projection::publish(
        &run.join(model),
        &destination.join(model),
        home,
        false,
        false,
    )?;
    for entry in fs::read_dir(run)? {
        let entry = entry?;
        let file = entry.file_name();
        let text = file.to_string_lossy();
        if text.ends_with(".png") && !text.starts_with("asset-") {
            fs::copy(entry.path(), destination.join(&file))?;
        }
    }
    let cells = list(&graph, "cells");
    content(&graph, cells, name)?;
    let verified = cells
        .iter()
        .filter(|cell| cell["status"] == "verified")
        .count();
    Ok(json!({"cells":cells.len(),"verified":verified}))
}

pub(crate) fn run(args: &[String]) -> Result {
    let [run, destination, home] = args else {
        return Err(crate::USAGE.into());
    };
    let binary = command::dui()?;
    let result = export(&binary, Path::new(run), Path::new(destination), home)?;
    println!("{result}");
    Ok(())
}
