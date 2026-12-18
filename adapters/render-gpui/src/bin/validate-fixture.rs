//! Validates source-model fixtures and style-value probes with the canonical `dui-core`
//! parser and validator.

use dui_core::source_model::{SourceModel, StyleProperty, StyleValue, accepts_style_value};
use serde_json::{Value, json};
use std::{env, fs, io::Read, process};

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
