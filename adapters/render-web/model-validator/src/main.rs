use dui_core::source_model::{SourceModel, StyleProperty, style_keywords};
use serde_json::{Value, json};
use std::{env, fs, num::NonZero, process::ExitCode, thread};

const FILE: &str = "src/Fixture.tsx";
const COMPONENT: &str = "src/Fixture.tsx#Fixture";
const ROOT: &str = "src/Fixture.tsx#Fixture@0";

fn location() -> Value {
    json!({
        "file": FILE,
        "line": 1,
        "column": 1,
        "start": 0,
        "end": 1
    })
}

fn probe_model(property: &str, value: &Value) -> String {
    let at = location();
    let tokens = if value["kind"] == "token" {
        json!([{
            "id": "src/Fixture.tsx#probeToken",
            "name": "probeToken",
            "group": "other",
            "value": value["resolved"].clone(),
            "syntax": "inline",
            "location": at
        }])
    } else {
        json!([])
    };
    serde_json::to_string(&json!({
        "schemaVersion": 1,
        "extractor": { "name": "dui-render-web-probe", "version": "0.2.0" },
        "files": [{
            "path": FILE,
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
        }],
        "components": [{
            "id": COMPONENT,
            "name": "Fixture",
            "location": at,
            "root": {
                "kind": "element",
                "id": ROOT,
                "tag": "div",
                "style": [{
                    "property": property,
                    "value": value,
                    "from": {
                        "syntax": "inline",
                        "text": "probe",
                        "location": at
                    }
                }],
                "location": at
            }
        }],
        "tokens": tokens
    }))
    .expect("probe model serializes")
}

fn validate_text(text: &str) -> Result<(), Vec<String>> {
    SourceModel::from_json(text).map(|_| ()).map_err(|errors| {
        errors
            .iter()
            .map(|error| format!("{}: {}", error.pointer, error.message))
            .collect()
    })
}

fn validate_files(paths: &[String]) -> Result<(), Value> {
    let mut results = Vec::new();
    let mut failed = false;
    for path in paths {
        let result = fs::read_to_string(path)
            .map_err(|error| vec![format!("read: {error}")])
            .and_then(|text| validate_text(&text));
        match result {
            Ok(()) => results.push(json!({ "file": path, "valid": true })),
            Err(errors) => {
                failed = true;
                results.push(json!({ "file": path, "valid": false, "errors": errors }));
            }
        }
    }
    if failed {
        Err(json!({ "ok": false, "files": results }))
    } else {
        println!("{}", json!({ "ok": true, "files": results }));
        Ok(())
    }
}

fn read_input() -> Result<Value, Value> {
    serde_json::from_reader(std::io::stdin())
        .map_err(|error| json!({ "ok": false, "error": error.to_string() }))
}

fn probe() -> Result<(), Value> {
    let cases: Vec<Value> = serde_json::from_value(read_input()?)
        .map_err(|error| json!({ "ok": false, "error": error.to_string() }))?;
    let out: Vec<Value> = accepted(&cases)
        .into_iter()
        .enumerate()
        .map(|(index, valid)| json!({ "index": index, "valid": valid }))
        .collect();
    println!("{}", json!({ "ok": true, "results": out }));
    Ok(())
}

/// The words that the keyword values of each property on stdin are made of, in its order.
fn keywords() -> Result<(), Value> {
    let properties: Vec<StyleProperty> = serde_json::from_value(read_input()?)
        .map_err(|error| json!({ "ok": false, "error": error.to_string() }))?;
    let words: Vec<_> = properties.into_iter().map(style_keywords).collect();
    println!("{}", json!({ "ok": true, "keywords": words }));
    Ok(())
}

fn is_accepted(case: &Value) -> bool {
    let property = case["property"].as_str().unwrap_or_default();
    validate_text(&probe_model(property, &case["value"])).is_ok()
}

/// Which of the cases the model accepts, in their order. The cases do not depend on each
/// other, so every core takes a run of them.
fn accepted(cases: &[Value]) -> Vec<bool> {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let share = cases.len().div_ceil(cores).max(1);
    thread::scope(|scope| {
        let runs: Vec<_> = cases
            .chunks(share)
            .map(|run| scope.spawn(move || run.iter().map(is_accepted).collect::<Vec<_>>()))
            .collect();
        runs.into_iter()
            .flat_map(|run| run.join().expect("a probe does not panic"))
            .collect()
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.as_slice() {
        [command] if command == "probe" => probe(),
        [command] if command == "keywords" => keywords(),
        [command, paths @ ..] if command == "validate" && !paths.is_empty() => {
            validate_files(paths)
        }
        _ => Err(json!({
            "ok": false,
            "error": "expected: validate FILE... | keywords < property-names | probe < cases, as JSON on stdin"
        })),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("{error}");
            ExitCode::from(2)
        }
    }
}
