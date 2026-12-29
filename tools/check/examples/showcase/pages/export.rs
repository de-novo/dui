//! Assemble the same archive from mapped models and captured runs. Keep
//! private inputs beside the CLI model, outside the published directory.
use super::{archive, expand, list, model, projection, required};
use crate::{Result, catalog, command, files, overview, repository};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::Command,
};

fn write(path: &Path, value: &Value) -> Result {
    fs::write(path, serde_json::to_vec(value)?)?;
    Ok(())
}

fn graph_files(graph: &Value, dir: &Path, home: &str, run: &Path) -> Result {
    projection::check(graph, &[home.to_owned(), run.display().to_string()])?;
    let overview = overview::decode(graph)?;
    write(&dir.join("graph.json"), graph)?;
    write(&dir.join("overview.json"), &overview)
}

fn dimensions(path: &Path) -> Option<[u32; 2]> {
    let mut header = [0; 24];
    fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    files::png_size(&header).filter(|[w, h]| *w > 0 && *h > 0)
}

pub(super) fn enrich(run: &Path) -> Result<Value> {
    let mut graph: Value = files::json(&run.join("graph.json"))?;
    graph
        .as_object_mut()
        .ok_or("Missing graph")?
        .remove("sourceInputs");
    let file = run.join("report.json");
    if !file.exists() {
        return Ok(graph);
    }
    let report: Value = files::json(&file)?;
    let mut cells = vec![];
    for cell in list(&report, "cells") {
        let mut entry = json!({"image":cell["image"].as_str()});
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
            if let Some(v) = cell.get(key) {
                entry[key] = v.clone();
            }
        }
        if let Some(image) = cell["image"].as_str()
            && catalog::is_relative(image)
            && let Some([w, h]) = dimensions(&run.join(image))
        {
            entry["imageWidth"] = w.into();
            entry["imageHeight"] = h.into();
        }
        let obs = &cell["observation"];
        for (key, keep) in [
            (
                "screenEvidence",
                !obs["screenEvidence"].is_null() && obs["screenEvidence"] != false,
            ),
            ("redirectedTo", obs["redirectedTo"].is_string()),
            ("renderTree", obs["renderTree"].is_array()),
            (
                "localeAudit",
                obs["localeAudit"].is_object() || obs["localeAudit"].is_array(),
            ),
        ] {
            if keep {
                entry[key] = obs[key].clone();
            }
        }
        cells.push(entry);
    }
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
        if !report[key].is_null() && report[key] != false {
            graph[key] = report[key].clone();
        }
    }
    Ok(graph)
}

fn expand_graph(
    graph: &mut Value,
    input: &Path,
    dir: &Path,
    home: &str,
    count: u64,
    binary: &str,
) -> Result {
    let key = dir
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Missing archive key")?;
    let views = expand::expand(
        key,
        input,
        dir,
        home,
        binary,
        count,
        graph["sourceInputs"] == "source-inputs.json",
    )?;
    graph["viewportModels"] = views["viewportModels"].clone();
    graph["expandedModel"] = views["expandedModel"].clone();
    Ok(())
}

fn captured(
    run: &Path,
    dir: &Path,
    home: &str,
    license: Option<&String>,
    expand: bool,
    binary: &str,
) -> Result<Value> {
    let mut graph = enrich(run)?;
    fs::create_dir_all(dir)?;
    if expand {
        let input = run.join("source-model.json");
        let count = required(&files::json(&input)?, "screens")?.len();
        ensure!(count > 0, "Captured model has no screens");
        expand_graph(&mut graph, &input, dir, home, count as u64, binary)?;
    }
    graph_files(&graph, dir, home, run)?;
    // An audit with findings also emits an archive. Preserve its JSON even
    // when the exit status reports findings.
    let mut output = tempfile::tempfile()?;
    let status = Command::new(binary)
        .arg("audit")
        .arg(run)
        .env("HOME", home)
        .stdout(output.try_clone()?)
        .status()?;
    ensure!(
        output.metadata()?.len() <= 16 * 1024 * 1024,
        "Oversized audit output"
    );
    io::Seek::rewind(&mut output)?;
    let mut data = String::new();
    output.read_to_string(&mut data)?;
    if !data.trim().is_empty() {
        let mut audit: Value = serde_json::from_str(&data)?;
        audit.as_object_mut().ok_or("Invalid audit")?.remove("run");
        projection::check(&audit, &[home.to_owned(), run.display().to_string()])?;
        write(&dir.join("audit.json"), &audit)?;
    } else if !status.success() {
        eprintln!("No audit report for {} ({status})", run.display());
    }
    for name in ["source-model.json", "expanded-model.json"] {
        if run.join(name).exists()
            && (name == "source-model.json" || graph["viewportModels"].is_null())
        {
            projection::publish(&run.join(name), &dir.join(name), home, false, false)?;
        }
    }
    for file in fs::read_dir(run)? {
        let file = file?;
        let name = file.file_name();
        let s = name.to_string_lossy();
        if s.ends_with(".png") && !s.starts_with("asset-") {
            fs::copy(file.path(), dir.join(name))?;
        }
    }
    if let Some(path) = license {
        let mut files = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
        files.sort_by_key(|f| f.file_name());
        if let Some(file) = files.iter().find(|f| {
            matches!(
                f.file_name()
                    .to_string_lossy()
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "license" | "licence"
            )
        }) {
            fs::copy(file.path(), dir.join("LICENSE"))?;
        }
    }
    let cells = list(&graph, "cells");
    archive::counts(&graph, cells, &dir.display().to_string())?;
    Ok(
        json!({"cells":cells.len(),"verified":cells.iter().filter(|c|c["status"]=="verified").count()}),
    )
}

fn mapped(
    key: &str,
    run: &Path,
    archive: &Path,
    home: &str,
    options: &Value,
    binary: &str,
) -> Result {
    ensure!(
        catalog::is_relative(key) && key != "." && !key.contains('/'),
        "Invalid project key"
    );
    let dir = archive.join(key);
    fs::create_dir_all(&dir)?;
    let fixture = repository()
        .join("adapters/render-gpui/fixtures/showcase")
        .join(key);
    let mut graph: Value = files::json(&run.join("graph.json"))?;
    graph
        .as_object_mut()
        .ok_or("Missing graph")?
        .remove("sourceInputs");
    if key == "workspace" {
        let name = "source-inputs.json";
        fs::copy(fixture.join(name), dir.join(name))?;
        graph["sourceInputs"] = name.into();
    }
    let source = run.join("source-model.json");
    let input = run.join("pages-source-model.json");
    ensure!(
        source.exists() && run.join("expanded-model.json").exists(),
        "dui map did not emit source-model.json and expanded-model.json for {key}"
    );
    if matches!(key, "workspace" | "dispatch") {
        for field in ["comments", "diff"] {
            let name = format!("{field}.json");
            fs::copy(fixture.join(&name), dir.join(&name))?;
            graph[field] = name.into();
        }
    } else if dir.join("graph.json").exists() {
        fs::rename(dir.join("graph.json"), dir.join("capture.json"))?;
    }
    let doc: Value = files::json(&source)?;
    let total = required(&doc, "screens")?.len();
    ensure!(
        total > 0 && !required(&doc, "components")?.is_empty(),
        "Empty source-model.json for {key}"
    );
    let mut count = total;
    if let Some(limit) = options["maxScreens"]
        .as_u64()
        .filter(|n| *n > 0 && (!options["modelRoutes"].is_null() || total as u64 > *n))
    {
        let capture = dir.join("capture.json");
        let captured: Value = if capture.exists() {
            files::json(&capture)?
        } else {
            Value::Null
        };
        let ids = model::select(
            &json!({"screens":doc["screens"],"limit":limit,"startPath":options["startPath"],"cells":captured["cells"],"navigationTargets":graph["screenDiscovery"]["navigationTargets"],"modelRoutes":options["modelRoutes"]}),
        )?;
        let pruned = model::prune(doc, &ids)?;
        write(&input, &pruned)?;
        let screens = required(&pruned, "screens")?;
        model::prune_graph(&mut graph, screens)?;
        count = screens.len();
    } else {
        fs::copy(&source, &input)?;
    }
    projection::publish(&input, &dir.join("source-model.json"), home, false, false)?;
    projection::check(&graph, &[home.to_owned(), run.display().to_string()])?;
    expand_graph(&mut graph, &input, &dir, home, count as u64, binary)?;
    graph_files(&graph, &dir, home, run)?;
    eprintln!("[pages-demo] exported model for {key}: {count}/{total} screens");
    Ok(())
}

pub(crate) fn run(op: &str, args: &[String]) -> Result {
    let stdin = || serde_json::from_reader::<_, Value>(io::stdin().lock());
    let mut binary = command::dui()?;
    if !binary.exists() {
        binary = std::path::absolute("target/debug/dui")?;
    }
    let bin = binary.to_str().ok_or("Invalid CLI path")?;
    match (op, args) {
        ("export-runs", [dir]) => projection::runs(Path::new(dir), &stdin()?)?,
        ("export-mapped-model", [key, run, dir, home]) => {
            mapped(key, Path::new(run), Path::new(dir), home, &stdin()?, bin)?
        }
        ("export-run" | "export-captured-model", [run, dir, home, rest @ ..])
            if rest.len() <= 1 =>
        {
            println!(
                "{}",
                captured(
                    Path::new(run),
                    Path::new(dir),
                    home,
                    rest.first(),
                    op == "export-captured-model",
                    bin
                )?
            );
        }
        _ => return Err(crate::USAGE.into()),
    }
    Ok(())
}
