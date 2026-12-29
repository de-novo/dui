//! Explicit capture of a built entry screen. Pages only verifies and installs the saved files.
use crate::{
    Result, args::Args, catalog, catalog::Kind, catalog::Project, command, files, overview, prepare,
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};

const WIDTHS: [u32; 2] = [390, 1440];

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let file = dir.join(name);
    ensure!(files::is_plain_file(&file), "Expected regular file: {name}");
    files::read(&file)
}

pub(crate) struct Canvas {
    pub(crate) files: Vec<String>,
    pub(crate) graph: Value,
}

pub(crate) fn check(spec: &Project, dir: &Path) -> Result<Canvas> {
    let key = &spec.key;
    let bytes = read(dir, "graph.json")?;
    ensure!(
        spec.canvas_sha256.as_ref() == Some(&files::hex(&bytes)),
        "{key} changed graph"
    );
    let graph: Value = serde_json::from_slice(&bytes)?;
    let capture = &graph["capture"];
    ensure!(
        capture["project"] == *spec.project
            && capture["commit"] == *spec.commit
            && capture["buildSha256"]
                .as_str()
                .is_some_and(files::is_digest),
        "{key} capture has a different source"
    );
    ensure!(
        files::hex(read(dir, "LICENSE")?) == spec.license_sha256,
        "{key} changed license"
    );
    let rows = |name: &str| {
        graph[name]
            .as_array()
            .filter(|rows| rows.len() == WIDTHS.len())
            .ok_or_else(|| format!("{key} has incomplete {name}"))
    };
    let (cells, overview) = (rows("cells")?, rows("overview")?);
    let mut names = vec!["graph.json".to_owned(), "LICENSE".to_owned()];
    for ((width, cell), entry) in WIDTHS.into_iter().zip(cells).zip(overview) {
        ensure!(
            cell["width"] == width
                && cell["path"] == *spec.route
                && cell["locale"] == "en-US"
                && cell["status"] == "verified",
            "{key} has a different capture at {width}"
        );
        ensure!(
            cell["renderTree"]
                .as_array()
                .is_some_and(|tree| tree.len() >= 10),
            "Empty capture"
        );
        let image = cell["image"].as_str().unwrap_or("");
        ensure!(
            image
                .strip_suffix(&format!("-{width}.png"))
                .is_some_and(files::is_digest),
            "Unexpected canvas image {image}"
        );
        let png = read(dir, image)?;
        ensure!(
            cell["imageSha256"] == files::hex(&png),
            "Changed canvas PNG"
        );
        let [image_width, image_height] = files::png_size(&png).ok_or("Invalid canvas PNG")?;
        ensure!(
            image_width == width
                && cell["imageWidth"] == width
                && cell["imageHeight"] == image_height
                && image_height > 0
                && png.len() > 1000,
            "Unexpected canvas size at {width}"
        );
        ensure!(
            entry["width"] == width
                && entry["path"] == *spec.route
                && entry["status"] == cell["status"]
                && entry["image"] == image,
            "{key} overview differs at {width}"
        );
        names.push(image.to_owned());
    }
    Ok(Canvas {
        files: names,
        graph,
    })
}

pub(crate) fn install(spec: &Project, dir: &Path, destination: &Path) -> Result {
    let Canvas {
        files: names,
        graph,
    } = check(spec, dir)?;
    let overview = overview::decode(&graph)?;
    fs::create_dir_all(destination)?;
    for name in names {
        fs::copy(dir.join(&name), destination.join(&name))?;
    }
    fs::write(
        destination.join("overview.json"),
        serde_json::to_vec(&overview)?,
    )?;
    Ok(())
}

fn capture(spec: &Project, checkout: &Path, out: &Path) -> Result {
    let build = prepare::verify(spec, checkout)?;
    ensure!(build.tracked_changes == 0, "Use an unmodified checkout");
    ensure!(
        spec.kind == Kind::Static
            && spec.route == "/"
            && spec.local_storage.is_none()
            && spec.archive.is_none(),
        "{} is not a static entry screen",
        spec.key
    );
    let target = out.join(&spec.key);
    ensure!(!target.exists(), "{} already exists", target.display());
    let home = tempfile::Builder::new().prefix("dui-showcase-").tempdir()?;
    let root = home.path().join("app");
    files::copy_tree(&build.build_root, &root)?;
    let manifest = root.join("dui.json");
    ensure!(!manifest.exists(), "The build already has a dui.json");
    fs::write(
        manifest,
        json!({
            "host": "static",
            "path": spec.route,
            "widths": WIDTHS,
            "maxRoutes": 1,
            "locales": ["en-US"],
        })
        .to_string(),
    )?;
    let run = command::mapped(&serde_json::from_str(&command::output(
        Command::new(command::dui()?)
            .arg("map")
            .arg(&root)
            .arg("--capture")
            .env("HOME", home.path()),
        Duration::from_secs(180),
        32 * 1024 * 1024,
    )?)?)?;
    let graph: Value = serde_json::from_slice(&read(&run, "graph.json")?)?;
    let report: Value = serde_json::from_slice(&read(&run, "report.json")?)?;
    let rows = report["cells"]
        .as_array()
        .filter(|rows| rows.len() == WIDTHS.len())
        .ok_or("Incomplete canvas capture")?;
    let pack = home.path().join("pack");
    fs::create_dir(&pack)?;
    fs::copy(checkout.join(&spec.license_file), pack.join("LICENSE"))?;
    let mut cells = Vec::new();
    for (width, row) in WIDTHS.into_iter().zip(rows) {
        ensure!(row["width"] == width, "Unexpected capture width");
        let observation = &row["observation"];
        ensure!(
            matches!(
                observation["redirectedTo"],
                Value::Null | Value::Bool(false)
            ),
            "Unexpected redirect"
        );
        let image = row["image"].as_str().unwrap_or("");
        ensure!(
            image
                .strip_suffix(".png")
                .and_then(|name| name.split_once('-'))
                .is_some_and(|(digest, width)| files::is_digest(digest)
                    && !width.is_empty()
                    && width.bytes().all(|b| b.is_ascii_digit())),
            "Unexpected image name {image:?}"
        );
        let png = read(&run, image)?;
        fs::write(pack.join(image), &png)?;
        let [image_width, image_height] = files::png_size(&png).ok_or("Invalid capture PNG")?;
        let mut cell = json!({
            "width": width,
            "image": image,
            "imageWidth": image_width,
            "imageHeight": image_height,
            "imageSha256": files::hex(&png),
        });
        for name in ["path", "scenario", "state", "planIndex", "status", "locale"] {
            if let Some(value) = row.get(name) {
                cell[name] = value.clone();
            }
        }
        if let Some(tree) = observation.get("renderTree") {
            cell["renderTree"] = tree.clone();
        }
        cells.push(cell);
    }
    let bytes = json!({
        "capture": {
            "project": spec.project,
            "commit": spec.commit,
            "buildSha256": build.digest,
        },
        "edges": graph["edges"],
        "nodes": graph["nodes"],
        "overview": graph["overview"],
        "cells": cells,
    })
    .to_string()
        + "\n";
    fs::write(pack.join("graph.json"), &bytes)?;
    let digest = files::hex(&bytes);
    check(
        &Project {
            canvas_sha256: Some(digest.clone()),
            ..spec.clone()
        },
        &pack,
    )?;
    files::copy_tree(&pack, &target)?;
    println!("{} canvasSha256 {digest}", spec.key);
    Ok(())
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(
        args,
        &["projects", "out", "only", "install"],
        &["capture", "check"],
    )?;
    if args.flag("capture") {
        args.expect(&["capture", "projects", "out", "only"], 0)?;
        let (projects, out) = (args.required("projects")?, args.required("out")?);
        args.required("only")?;
        for spec in catalog::select(catalog::projects()?, args.only())? {
            capture(&spec, &Path::new(projects).join(&spec.key), Path::new(out))?;
        }
        return Ok(());
    }
    let mode = if args.flag("check") {
        "check"
    } else {
        "install"
    };
    args.expect(&[mode], 2)?;
    let [key, dir] = &args.rest[..] else {
        return Err(crate::USAGE.into());
    };
    let specs = catalog::select(catalog::projects()?, Some(vec![key]))?;
    let spec = specs.first().ok_or("Missing showcase project")?;
    match args.get("install") {
        Some(destination) => install(spec, Path::new(dir), Path::new(destination)),
        None if args.flag("check") => check(spec, Path::new(dir)).map(|_| ()),
        None => Err(crate::USAGE.into()),
    }
}
