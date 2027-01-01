//! External Qt Quick reference check. Run at the repository root, see .github/pr-evidence/qt-quick-layers.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod cases;
mod compare;
#[cfg(test)]
mod tests;

use cases::SCREENS;
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path, process::Command};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn resolved(node: &Value) -> Result<()> {
    if let Some(open) = node.get("unresolvedStyle") {
        return Err(format!("unresolved Qt input: {open}").into());
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            resolved(child)?;
        }
    }
    Ok(())
}

// Require a declaration attributed to the tested source assignment. The
// background is a fixture color and cannot serve as evidence for an input.
fn writes(tree: &Value, input: &Value, names: &[&str], omitted: bool) -> Result<String> {
    let mut table = String::from("panel\tinput\tassignment\tproperties\n");
    for (index, name) in names.iter().enumerate() {
        let path = format!("Item.{name}");
        let children = input["children"][index]["children"]
            .as_array()
            .ok_or("missing targets")?;
        let mut matches = 0;
        for (j, child) in children.iter().enumerate() {
            for fact in child["facts"].as_array().ok_or("missing facts")? {
                if fact["path"] != path {
                    continue;
                }
                matches += 1;
                let output = &tree["children"][index]["children"][j];
                let properties: Vec<_> = output["style"]
                    .as_array()
                    .ok_or("missing style")?
                    .iter()
                    .filter(|d| d["from"] == fact["from"])
                    .filter_map(|d| d["property"].as_str())
                    .collect();
                if properties.is_empty() {
                    return Err(format!("no converted declaration for {path}").into());
                }
                let text = fact["from"]["text"].as_str().ok_or("missing source")?;
                table.push_str(&format!(
                    "{}\tQt/{path}\t{text}\t{}\n",
                    index + 1,
                    properties.join(",")
                ));
            }
        }
        if matches != usize::from(!omitted) {
            return Err(format!("unexpected number of {path} assignments").into());
        }
    }
    Ok(table)
}

fn model(dir: &Path, screen: cases::Screen, omit: bool) -> Result<()> {
    let (source, input) = screen.scene(omit);
    fs::write(dir.join("source.json"), &source.document)?;
    fs::write(dir.join("scene.qml"), &source.qml)?;
    fs::write(dir.join("facts.json"), serde_json::to_vec_pretty(&input)?)?;
    let out = Command::new("node")
        .arg("adapters/native-map/offline-styles.mts")
        .stdin(fs::File::open(dir.join("facts.json"))?)
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    let tree: Value = serde_json::from_slice(&out.stdout)?;
    resolved(&tree)?;
    let assignments = writes(&tree, &input, &screen.inputs(), omit)?;
    if !omit {
        fs::write(dir.join("assignments.tsv"), assignments)?;
    }
    let hash = format!("{:x}", Sha256::digest(source.document.as_bytes()));
    let model = json!({
        "schemaVersion":1, "extractor":{"name":"qt-quick-probes","version":"1"},
        "files":[{"path":"source.json","language":"json","sha256":hash}],
        "documentStyle":{"rootFontSize":{"unit":"px","value":16},"colorScheme":"light"},
        "components":[{"id":"source.json#Sheet","name":"Sheet","location":tree["location"],"root":tree}]
    });
    let text = serde_json::to_string_pretty(&model)?;
    SourceModel::from_json(&text).map_err(|errors| format!("invalid model: {errors:?}"))?;
    fs::write(dir.join("model.json"), text)?;
    Ok(())
}

// A host can exit successfully even if it skipped a frame. Never grade an
// earlier capture when the current run did not produce a fresh pair.
fn clear_capture(dir: &Path, scale: i32) -> Result<()> {
    for name in [
        format!("gpui-{scale}x.png"),
        format!("gpui-{scale}x.png.json"),
        format!("qt-{scale}x.png"),
        format!("qt-{scale}x.json"),
    ] {
        if let Err(e) = fs::remove_file(dir.join(name))
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e.into());
        }
    }
    Ok(())
}

fn run(output: &Path) -> Result<()> {
    let python = env::var_os("QT_PYTHON")
        .ok_or("set QT_PYTHON to an external Python with PySide6 Essentials")?;
    let mut host = Command::new(python);
    host.arg("adapters/render-gpui/examples/qt_quick/host.py");
    let mut jobs = String::new();
    for screen in SCREENS {
        for omit in [false, true] {
            let dir = output.join(screen.name(omit));
            fs::create_dir_all(&dir)?;
            model(&dir, screen, omit)?;
            host.arg(dir.join("scene.qml"));
            for scale in [1, 2] {
                clear_capture(&dir, scale)?;
                let path = dir.display();
                jobs.push_str(&format!(
                    "{path}/model.json\t{path}/gpui-{scale}x.png\t{}\t{}\t{scale}\t{scale}\n",
                    screen.width, screen.height
                ));
            }
        }
    }
    let list = output.join("draw.tsv");
    fs::write(&list, jobs)?;
    if !Command::new("adapters/render-gpui/target/debug/draw-models")
        .env("DUI_DRAW_BOXES", "1")
        .arg(list)
        .status()?
        .success()
    {
        return Err("GPUI draw failed".into());
    }
    let version = host.output()?;
    if !version.status.success() {
        return Err(format!(
            "Qt host failed: {}",
            String::from_utf8_lossy(&version.stderr)
        )
        .into());
    }
    let host = String::from_utf8(version.stdout)?;
    print!("{host}");
    fs::write(output.join("host.txt"), host)?;
    Ok(())
}

fn main() -> Result<()> {
    let backend = env::var("QT_QUICK_REFERENCE").unwrap_or_else(|_| "software".into());
    let path = Path::new(match backend.as_str() {
        "metal" => "target/qt-quick-metal",
        "software" => "target/qt-quick",
        _ => return Err("QT_QUICK_REFERENCE must be metal or software".into()),
    });
    run(path)?;
    compare::compare(path)?;
    if env::args().any(|arg| arg == "--check") {
        let evidence = Path::new(".github/pr-evidence/qt-quick-layers");
        for screen in SCREENS {
            let sources = if screen.layers {
                evidence
            } else {
                Path::new(".github/pr-evidence/qt-quick-items")
            };
            for omit in [false, true] {
                let file = Path::new(&screen.name(omit)).join("scene.qml");
                if fs::read(path.join(&file))? != fs::read(sources.join(&file))? {
                    return Err(format!("Qt source changed: {}", file.display()).into());
                }
            }
            let file = Path::new(&screen.name(false)).join("assignments.tsv");
            if fs::read(path.join(&file))? != fs::read(evidence.join(&file))? {
                return Err(format!("Qt assignments changed: {}", file.display()).into());
            }
        }
        if fs::read(path.join("measurements.tsv"))?
            != fs::read(evidence.join(format!("{backend}.tsv")))?
        {
            return Err(format!("Qt comparison changed: {backend}").into());
        }
    }
    Ok(())
}
