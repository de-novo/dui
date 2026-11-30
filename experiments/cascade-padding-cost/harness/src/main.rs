//! Times stock and candidate extract_at_width. The candidate is the parity scratch.
//! Each candidate call runs padding_expand::load, which starts node. No map is reused.

use std::env;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const WARMUP: usize = 2;
const SAMPLES: usize = 11;

fn sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn walk(value: &Value, declarations: &mut Vec<Value>, unresolved: &mut Vec<Value>) {
    match value {
        Value::Array(items) => {
            for item in items {
                walk(item, declarations, unresolved);
            }
        }
        Value::Object(map) => {
            if let Some(Value::Array(style)) = map.get("style") {
                for declaration in style {
                    declarations.push(declaration.clone());
                }
            }
            if let Some(Value::Array(items)) = map.get("unresolvedStyle") {
                for item in items {
                    unresolved.push(item.clone());
                }
            }
            for child in map.values() {
                walk(child, declarations, unresolved);
            }
        }
        _ => {}
    }
}

fn padding_view(model: &Value) -> Value {
    let mut declarations = Vec::new();
    let mut unresolved = Vec::new();
    walk(model, &mut declarations, &mut unresolved);
    let padding: Vec<_> = declarations
        .into_iter()
        .filter(|item| {
            item.get("property")
                .and_then(Value::as_str)
                .is_some_and(|name| name.starts_with("padding"))
        })
        .collect();
    let unresolved: Vec<_> = unresolved
        .into_iter()
        .filter(|item| {
            item.get("text")
                .and_then(Value::as_str)
                .is_some_and(|text| text.contains("padding"))
        })
        .collect();
    json!({ "declarations": padding, "unresolved": unresolved })
}

struct Outcome {
    nanos: u128,
    model: Value,
    log: Vec<Value>,
}

fn extract(arm: &str, dir: &Path) -> Result<Outcome, String> {
    if arm == "candidate" {
        padding_cost_candidate::padding_expand::begin();
    }
    let started = Instant::now();
    let result = match arm {
        "stock" => padding_cost_stock::extract_at_width(
            dir,
            Path::new("App.tsx"),
            Some(Path::new("built.css")),
            None,
        ),
        "candidate" => padding_cost_candidate::extract_at_width(
            dir,
            Path::new("App.tsx"),
            Some(Path::new("built.css")),
            None,
        ),
        _ => return Err(format!("unknown arm {arm}")),
    };
    let nanos = started.elapsed().as_nanos();
    let log = if arm == "candidate" {
        padding_cost_candidate::padding_expand::take()
    } else {
        Vec::new()
    };
    let model = result.map_err(|error| error)?;
    let model = black_box(serde_json::to_value(&model).map_err(|error| error.to_string())?);
    Ok(Outcome { nanos, model, log })
}

fn execution(log: &[Value]) -> Value {
    let runs: Vec<_> = log
        .iter()
        .filter(|entry| entry.get("kind").and_then(Value::as_str) == Some("linked-execution"))
        .cloned()
        .collect();
    json!(runs)
}

fn row(record: &str, round: usize, slot: usize, arm: &str, fixture: &str, outcome: &Outcome) -> Value {
    let bytes = serde_json::to_vec(&outcome.model).unwrap_or_default();
    let runs = execution(&outcome.log);
    let first = runs.as_array().and_then(|items| items.first());
    json!({
        "record": record,
        "round": round,
        "slot": slot,
        "arm": arm,
        "fixture": fixture,
        "stage": "extract-at-width",
        "nanos": outcome.nanos,
        "modelSha256": sha256(&bytes),
        "modelBytes": bytes.len(),
        "padding": padding_view(&outcome.model),
        "linkedExecutions": runs.as_array().map(Vec::len).unwrap_or(0),
        "executionId": first.and_then(|entry| entry.get("executionId")).cloned().unwrap_or(Value::Null),
        "transformCalls": first.and_then(|entry| entry.get("transformCalls")).cloned().unwrap_or(Value::Null),
        "lookupFile": first.and_then(|entry| entry.get("lookupFile")).cloned().unwrap_or(Value::Null),
        "declarationsMatchVisitor": first.and_then(|entry| entry.get("declarationsMatchVisitor")).cloned().unwrap_or(Value::Null),
    })
}

fn jobs(round: usize) -> [(&'static str, &'static str); 4] {
    if round % 2 == 0 {
        [
            ("stock", "asymmetric"),
            ("candidate", "asymmetric"),
            ("candidate", "symmetric"),
            ("stock", "symmetric"),
        ]
    } else {
        [
            ("candidate", "asymmetric"),
            ("stock", "asymmetric"),
            ("stock", "symmetric"),
            ("candidate", "symmetric"),
        ]
    }
}

fn once(arm: &str, fixture: &str, fixture_root: &Path) -> ! {
    let dir = fixture_root.join(fixture);
    match extract(arm, &dir) {
        Ok(outcome) => {
            let line = row("sample", 0, 0, arm, fixture, &outcome);
            let _ = black_box(outcome.model.to_string().len());
            println!("{line}");
            std::process::exit(0);
        }
        Err(error) => {
            println!(
                "{}",
                json!({
                    "record": "sample",
                    "arm": arm,
                    "fixture": fixture,
                    "stage": "extract-at-width",
                    "error": error,
                })
            );
            std::process::exit(1);
        }
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "loop".into());
    if mode == "once" {
        let arm = args.next().expect("arm");
        let fixture = args.next().expect("fixture");
        let fixture_root = PathBuf::from(args.next().expect("fixture root"));
        once(&arm, &fixture, &fixture_root);
    }
    let fixture_root = PathBuf::from(args.next().expect("fixture root"));
    let evidence = args.next().map(PathBuf::from);
    let mut lines = Vec::new();
    let mut sink = 0u64;
    for round in 0..(WARMUP + SAMPLES) {
        let record = if round >= WARMUP { "sample" } else { "warmup" };
        let plan = jobs(round);
        for (slot, (arm, fixture)) in plan.into_iter().enumerate() {
            let dir = fixture_root.join(fixture);
            match extract(arm, &dir) {
                Ok(outcome) => {
                    sink = sink.wrapping_add(black_box(outcome.model.to_string().len() as u64));
                    let line = row(record, round, slot, arm, fixture, &outcome);
                    if record == "sample" && evidence.is_some() {
                        let key = format!("{arm}-{fixture}");
                        let path = evidence.as_ref().unwrap().join("models").join(format!("{key}.json"));
                        if !path.exists() {
                            let _ = fs::create_dir_all(path.parent().unwrap());
                            let _ = fs::write(
                                &path,
                                serde_json::to_vec_pretty(&outcome.model).unwrap_or_default(),
                            );
                        }
                    }
                    lines.push(line);
                }
                Err(error) => lines.push(json!({
                    "record": record,
                    "round": round,
                    "slot": slot,
                    "arm": arm,
                    "fixture": fixture,
                    "stage": "extract-at-width",
                    "error": error,
                })),
            }
        }
    }
    if let Some(dir) = evidence.as_ref() {
        let _ = fs::create_dir_all(dir);
        let body = lines
            .iter()
            .map(|line| serde_json::to_string(line).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(dir.join("extract-rows.jsonl"), body + "\n").expect("rows");
    }
    println!("{}", json!({ "rows": lines.len(), "sink": sink }));
}
