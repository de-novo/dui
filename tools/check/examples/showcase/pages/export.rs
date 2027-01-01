//! Export captured and mapped runs as archives that a viewer can publish. Private inputs stay in
//! the run.
use super::{
    MODELS,
    expand::{self, Dui},
    list,
    model::{self, Choice},
    omit, projection, required,
};
use crate::{
    Result,
    catalog::{self, Archive, Project},
    command, files, overview, repository,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Seek},
    path::Path,
    process::Command,
};

const AUDIT_LIMIT: u64 = 16 * 1024 * 1024;

fn write(path: &Path, value: &Value) -> Result {
    Ok(fs::write(path, files::compact(value)?)?)
}

fn write_graph(graph: &Value, destination: &Path, private: &[String]) -> Result {
    projection::check_file("graph.json", graph, private)?;
    write(&destination.join("graph.json"), graph)?;
    write(
        &destination.join("overview.json"),
        &overview::decode(graph)?,
    )
}

fn dimensions(path: &Path) -> Option<[u32; 2]> {
    let mut header = [0; 24];
    fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    files::png_size(&header).filter(|[width, height]| *width > 0 && *height > 0)
}

/// What the archive keeps of one captured cell.
fn cell(run: &Path, raw: &Value) -> Value {
    let mut entry = json!({});
    for key in [
        "path",
        "scenario",
        "state",
        "width",
        "planIndex",
        "status",
        "reason",
        "image",
        "locale",
        "overlay",
    ] {
        if let Some(value) = raw.get(key) {
            entry[key] = value.clone();
        }
    }
    if !raw["image"].is_string() {
        entry["image"] = Value::Null;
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
    omit(
        graph.as_object_mut().ok_or("Invalid archive graph")?,
        "sourceInputs",
    );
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

/// Publishes the audit of a run. Findings give the audit an exit code of its own, so only its
/// report counts.
fn audit(dui: Dui<'_>, run: &Path, destination: &Path, private: &[String]) -> Result {
    let mut stdout = tempfile::tempfile()?;
    Command::new(dui.binary)
        .arg("audit")
        .arg(run)
        .env("HOME", dui.home)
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
    omit(audit.as_object_mut().ok_or("Invalid audit")?, "run");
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

/// Writes the graph, the audit, the given models and the captures of a run.
fn archive(
    dui: Dui<'_>,
    run: &Path,
    destination: &Path,
    graph: &Value,
    models: &[&str],
) -> Result<Stats> {
    let private = [dui.home.to_owned(), run.display().to_string()];
    write_graph(graph, destination, &private)?;
    audit(dui, run, destination, &private)?;
    for model in models {
        projection::publish(
            &run.join(model),
            &destination.join(model),
            dui.home,
            [false, false],
            |_| Ok(()),
        )?;
    }
    for entry in fs::read_dir(run)? {
        let entry = entry?;
        let file = entry.file_name();
        let text = file.to_string_lossy();
        if text.ends_with(".png") && !text.starts_with("asset-") {
            fs::copy(entry.path(), destination.join(&file))?;
        }
    }
    let cells = list(graph, "cells");
    content(graph, cells, &destination.display().to_string())?;
    Ok(Stats {
        cells: cells.len(),
        verified: cells
            .iter()
            .filter(|cell| cell["status"] == "verified")
            .count(),
    })
}

pub(super) struct Stats {
    pub cells: usize,
    pub verified: usize,
}

/// Archives the evidence of a captured run. Its model comes from a separate map.
pub(super) fn captured(
    dui: Dui<'_>,
    run: &Path,
    destination: &Path,
    license: Option<&Path>,
) -> Result<Stats> {
    let graph = enrich(run)?;
    fs::create_dir_all(destination)?;
    let mut models = vec!["source-model.json", MODELS[0]];
    models.retain(|name| run.join(name).exists());
    let stats = archive(dui, run, destination, &graph, &models)?;
    if let Some(directory) = license {
        let mut files = fs::read_dir(directory)?.collect::<io::Result<Vec<_>>>()?;
        files.sort_by_key(fs::DirEntry::file_name);
        if let Some(file) = files.iter().find(|file| {
            let name = file.file_name().to_string_lossy().to_ascii_lowercase();
            matches!(name.split('.').next(), Some("license" | "licence"))
        }) {
            fs::copy(file.path(), destination.join("LICENSE"))?;
        }
    }
    Ok(stats)
}

/// Archives the model of a mapped run. Captures of the same project move aside, since they have
/// their own IDs and can include screens that only exist at runtime.
pub(super) fn mapped(
    dui: Dui<'_>,
    run: &Path,
    archive: &Path,
    key: &str,
    spec: Option<(&Project, &Archive)>,
) -> Result {
    const INPUTS: &str = "source-inputs.json";
    let destination = archive.join(key);
    let fixture = repository()
        .join("adapters/render-gpui/fixtures/showcase")
        .join(key);
    fs::create_dir_all(&destination)?;
    let mut graph: Value = files::json(&run.join("graph.json"))?;
    omit(
        graph.as_object_mut().ok_or("Invalid archive graph")?,
        "sourceInputs",
    );
    if key == "workspace" {
        fs::copy(fixture.join(INPUTS), destination.join(INPUTS))?;
        graph["sourceInputs"] = INPUTS.into();
    }
    let source = run.join("source-model.json");
    ensure!(
        source.exists() && run.join(MODELS[0]).exists(),
        "dui map did not emit source-model.json and expanded-model.json for {key}"
    );
    if matches!(key, "workspace" | "dispatch") {
        for field in ["diff", "comments"] {
            let file = format!("{field}.json");
            fs::copy(fixture.join(&file), destination.join(&file))?;
            graph[field] = file.into();
        }
    } else if destination.join("graph.json").exists() {
        fs::rename(
            destination.join("graph.json"),
            destination.join("capture.json"),
        )?;
    }
    // The CLI finds the assets and the private execution inputs beside its input.
    let input = run.join("pages-source-model.json");
    let model: Value = files::json(&source)?;
    let total = required(&model, "screens")?.len();
    ensure!(
        total > 0 && !required(&model, "components")?.is_empty(),
        "Empty source-model.json for {key}"
    );
    let mut kept = total;
    if let Some((project, limits)) =
        spec.filter(|(_, limits)| limits.model_routes.is_some() || total > limits.max_routes)
    {
        let capture = destination.join("capture.json");
        let captured: Value = if capture.exists() {
            files::json(&capture)?
        } else {
            Value::Null
        };
        let choice = Choice {
            limit: limits.max_routes,
            routes: limits.model_routes.as_deref(),
            start: limits.start_path.as_deref().unwrap_or(&project.route),
            cells: list(&captured, "cells"),
            hints: &graph["screenDiscovery"]["navigationTargets"],
        };
        let ids = model::select(required(&model, "screens")?, &choice)?;
        let pruned = model::prune(model, &ids)?;
        write(&input, &pruned)?;
        let screens = required(&pruned, "screens")?;
        model::prune_graph(&mut graph, screens)?;
        kept = screens.len();
    } else {
        fs::copy(&source, &input)?;
    }
    projection::publish(
        &input,
        &destination.join("source-model.json"),
        dui.home,
        [false, false],
        |_| Ok(()),
    )?;
    let private = [dui.home.to_owned(), run.display().to_string()];
    projection::check(&graph, &private)?;
    let mut models = expand::viewports(dui, &input, &destination, false)?;
    if graph["sourceInputs"] == INPUTS {
        expand::states(dui, &input, &destination, &mut models)?;
    }
    graph["viewportModels"] = models.into();
    graph["expandedModel"] = MODELS[0].into();
    write_graph(&graph, &destination, &private)?;
    eprintln!("[pages-demo] exported model for {key}: {kept}/{total} screens");
    Ok(())
}

/// A captured run already has its source map. A second map would separate the captured locale
/// rows from their screens.
fn export(dui: Dui<'_>, run: &Path, destination: &Path) -> Result<Stats> {
    let products = destination.ends_with("locale-products");
    let mut graph = enrich(run)?;
    fs::create_dir_all(destination)?;
    let model = "source-model.json";
    graph["viewportModels"] =
        expand::viewports(dui, &run.join(model), destination, products)?.into();
    graph["expandedModel"] = MODELS[0].into();
    if products {
        projection::stage(run, destination)?;
    }
    archive(dui, run, destination, &graph, &[model])
}

pub(crate) fn run(args: &[String]) -> Result {
    let [run, destination, home] = args else {
        return Err(crate::USAGE.into());
    };
    let binary = command::dui()?;
    let dui = Dui {
        binary: &binary,
        home,
    };
    let Stats { cells, verified } = export(dui, Path::new(run), Path::new(destination))?;
    println!("{}", json!({"cells":cells,"verified":verified}));
    Ok(())
}
