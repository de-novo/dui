//! Render two supplied states, save them as evidence, and name a missing render
//! environment instead of passing without pixels.
use crate::{Dui, Result, ensure, expect, field, list, png, text, utf8};
use serde_json::{Map, Value, json};
use std::path::Path;

fn both_cells(report: &Value) -> Result<&[Value]> {
    let cells = list(report, "cells")?;
    ensure(cells.len() == 2, || {
        format!("Expected 2 cells, got {}", cells.len())
    })?;
    Ok(cells)
}

fn rendered(report: &Value) -> Result {
    expect(report, "runtime", "gpui-kit")?;
    text(report, "os")?;
    for tool in ["rustc", "cargo"] {
        let version = text(report, &format!("toolchain.{tool}"))?;
        ensure(version.starts_with(&format!("{tool} ")), || {
            format!("Unexpected {tool} version: {version}")
        })?;
    }
    expect(&report["versions"], "gpui-kit", "0.10.0")?;
    let base = text(&report["versions"], "gpui-pre")?;
    ensure(base.starts_with("0.3."), || {
        format!("Unexpected gpui-pre version: {base}")
    })?;
    let path = text(report, "renderPath")?;
    ensure(["metal", "wgpu"].contains(&path), || {
        format!("Unexpected render path: {path}")
    })?;
    expect(report, "widths", json!([480]))?;
    expect(report, "elementTreeAvailable", true)?;
    expect(report, "coverage.verified", 2)?;
    expect(report, "coverage.unrenderable", 0)?;
    let cells = both_cells(report)?;

    let output = Path::new(text(report, "output")?);
    ensure(
        utf8(output)?.contains(utf8(&Path::new(".dui").join("projects"))?),
        || format!("Archive outside the home folder: {}", output.display()),
    )?;
    for name in ["report.json", "graph.json", "snapshot.json"] {
        ensure(output.join(name).exists(), || format!("Missing {name}"))?;
    }
    let images: Result<Vec<&str>> = cells
        .iter()
        .map(|cell| {
            expect(cell, "status", "verified")?;
            let image = text(cell, "image")?;
            png(&output.join(image))?;
            expect(cell, "elementTreeAvailable", true)?;
            let assertions = list(cell, "observation.assertions")?;
            ensure(assertions.iter().all(|item| item["passed"] == true), || {
                format!("Failed element assertions: {cell}")
            })?;
            Ok(image)
        })
        .collect();
    let images = images?;
    ensure(images[0] != images[1], || {
        "Two distinct GPUI states must produce distinct PNGs".into()
    })
}

fn unrendered(report: &Value) -> Result {
    expect(report, "coverage.verified", 0)?;
    expect(report, "coverage.unrenderable", 2)?;
    expect(report, "elementTreeAvailable", false)?;
    for cell in both_cells(report)? {
        expect(cell, "status", "unrenderable")?;
        expect(cell, "reason", "no-render-env")?;
        ensure(cell.get("image").is_none(), || {
            format!("An unrendered cell names an image: {cell}")
        })?;
        expect(cell, "elementTreeAvailable", false)?;
    }
    Ok(())
}

/// An object without the fields that were not reported.
fn reported(fields: &[(&str, Option<&Value>)]) -> Value {
    let known = fields
        .iter()
        .filter_map(|(name, value)| Some(((*name).to_owned(), (*value)?.clone())));
    Value::Object(known.collect::<Map<_, _>>())
}

pub fn check(dui: &dyn Dui, fixture: &Path) -> Result<Value> {
    let manifest = fixture.join("dui.json");
    let args = ["run", utf8(fixture)?, utf8(&manifest)?];
    let (code, report) = dui.json(&args, &[])?;
    ensure(code == 0, || format!("GPUI run failed ({code}): {report}"))?;
    rendered(&report)?;

    let (code, history) = dui.json(&["history"], &[])?;
    ensure(code == 0, || format!("History failed ({code}): {history}"))?;
    let listed = list(&history, "snapshots")?
        .iter()
        .any(|saved| saved["output"] == report["output"]);
    ensure(listed, || format!("The history omits this run: {history}"))?;

    let (status, missing) = dui.json(&args, &[("DUI_GPUI_NO_RENDER", "1")])?;
    ensure(status == 5, || {
        format!("Expected exit code 5 without a render environment, got {status}: {missing}")
    })?;
    unrendered(&missing)?;

    let states: Vec<Value> = list(&report, "cells")?
        .iter()
        .map(|cell| {
            let seen = &cell["observation"];
            let count = seen["assertions"].as_array().map_or(0, Vec::len);
            reported(&[
                ("scenario", cell.get("scenario")),
                ("status", cell.get("status")),
                ("image", cell.get("image")),
                ("pixelWidth", seen.get("pixelWidth")),
                ("pixelHeight", seen.get("pixelHeight")),
                ("assertionsPassed", Some(&json!(count))),
            ])
        })
        .collect();
    let environment = json!({
        "status": status,
        "unrenderable": field(&missing, "coverage.unrenderable"),
        "reason": field(&missing, "cells.0.reason"),
        "elementTreeAvailable": missing["elementTreeAvailable"],
    });
    Ok(reported(&[
        ("runtime", report.get("runtime")),
        ("os", report.get("os")),
        ("arch", report.get("arch")),
        ("toolchain", report.get("toolchain")),
        ("versions", report.get("versions")),
        ("renderPath", report.get("renderPath")),
        ("widths", report.get("widths")),
        ("elementTreeAvailable", report.get("elementTreeAvailable")),
        ("states", Some(&states.into())),
        ("missingRenderEnv", Some(&environment)),
    ]))
}
