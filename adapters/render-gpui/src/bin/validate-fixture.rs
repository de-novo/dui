//! Validates source-model fixtures and style-value probes with the canonical `dui-core`
//! parser and validator. Archive metadata uses the same readers as the viewer.

use dui_core::source_model::{SourceModel, StyleProperty, StyleValue, accepts_style_value};
use serde_json::{Value, json};
use std::{env, fs, io::Read, process};

#[cfg(not(target_family = "wasm"))]
fn validate_metadata(path: &std::path::Path) -> Result<(), String> {
    use dui_render_gpui::viewer::{
        Archive, CommentList, DiffReport, ProjectManifest, SourceInputs,
    };

    let read = || fs::read_to_string(path).map_err(|e| e.to_string());
    match path.file_name().and_then(|name| name.to_str()) {
        Some("projects.json" | "runs.json") => ProjectManifest::parse(&read()?).map(drop),
        Some("graph.json" | "overview.json") => Archive::open(path).map(drop),
        Some("comments.json") => CommentList::parse(&read()?).map(drop),
        Some("diff.json") => DiffReport::parse(&read()?).map(drop),
        Some("source-inputs.json") => SourceInputs::parse(&read()?).map(drop),
        Some("dui.json") => {
            let config: Value = serde_json::from_str(&read()?).map_err(|e| e.to_string())?;
            SourceInputs::from_value(&config["sourceInputs"]).map(drop)
        }
        _ => Err("Unknown viewer metadata file".into()),
    }
}

fn validate_files(files: impl Iterator<Item = String>) -> i32 {
    let mut checked = 0usize;
    for file in files {
        let text = fs::read_to_string(&file).unwrap_or_else(|error| {
            eprintln!("{file}: read failed: {error}");
            process::exit(2);
        });
        if let Err(errors) = SourceModel::from_json(&text) {
            eprintln!("{file}: dui-core validation failed");
            for error in errors {
                eprintln!("  {}: {}", error.pointer, error.message);
            }
            process::exit(1);
        }
        println!("{file}: dui-core valid");
        checked += 1;
    }
    if checked == 0 {
        eprintln!(
            "usage: validate-fixture FIXTURE.json... | validate-fixture probe < cases-json-on-stdin"
        );
        return 2;
    }
    0
}

fn probe() -> Result<String, String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| error.to_string())?;
    let cases: Vec<Value> = serde_json::from_str(&input).map_err(|error| error.to_string())?;
    let mut results = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let valid = serde_json::from_value::<StyleProperty>(case["property"].clone())
            .and_then(|property| {
                serde_json::from_value::<StyleValue>(case["value"].clone())
                    .map(|value| accepts_style_value(property, &value))
            })
            .unwrap_or(false);
        results.push(json!({ "index": index, "valid": valid }));
    }
    Ok(json!({ "ok": true, "results": results }).to_string())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    #[cfg(not(target_family = "wasm"))]
    if let [mode, file] = args.as_slice()
        && mode == "--viewer-metadata"
    {
        if let Err(error) = validate_metadata(file.as_ref()) {
            eprintln!("{file}: viewer metadata validation failed: {error}");
            process::exit(1);
        }
        return;
    }
    if args.len() == 1 && args[0] == "probe" {
        match probe() {
            Ok(output) => println!("{output}"),
            Err(error) => {
                eprintln!("probe failed: {error}");
                process::exit(2);
            }
        }
        return;
    }
    let code = validate_files(args.into_iter());
    if code != 0 {
        process::exit(code);
    }
}
