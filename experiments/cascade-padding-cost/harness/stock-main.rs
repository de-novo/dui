//! Stock extract_at_width only. The candidate scratch does not compile.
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
        Value::Array(items) => { for item in items { walk(item, declarations, unresolved); } }
        Value::Object(map) => {
            if let Some(Value::Array(style)) = map.get("style") {
                for declaration in style { declarations.push(declaration.clone()); }
            }
            if let Some(Value::Array(items)) = map.get("unresolvedStyle") {
                for item in items { unresolved.push(item.clone()); }
            }
            for child in map.values() { walk(child, declarations, unresolved); }
        }
        _ => {}
    }
}
fn padding_view(model: &Value) -> Value {
    let mut declarations = Vec::new();
    let mut unresolved = Vec::new();
    walk(model, &mut declarations, &mut unresolved);
    json!({
        "declarations": declarations.into_iter().filter(|item| item.get("property").and_then(Value::as_str).is_some_and(|name| name.starts_with("padding"))).collect::<Vec<_>>(),
        "unresolved": unresolved.into_iter().filter(|item| item.get("text").and_then(Value::as_str).is_some_and(|text| text.contains("padding"))).collect::<Vec<_>>(),
    })
}
fn extract(dir: &Path) -> Result<(u128, Value), String> {
    let started = Instant::now();
    let model = padding_cost_stock::extract_at_width(dir, Path::new("App.tsx"), Some(Path::new("built.css")), None)?;
    let nanos = started.elapsed().as_nanos();
    let model = black_box(serde_json::to_value(&model).map_err(|error| error.to_string())?);
    Ok((nanos, model))
}
fn emit(record: &str, round: usize, slot: usize, fixture: &str, nanos: u128, model: &Value) -> Value {
    let bytes = serde_json::to_vec(model).unwrap_or_default();
    json!({"record": record, "round": round, "slot": slot, "arm": "stock", "fixture": fixture, "stage": "extract-at-width", "nanos": nanos, "modelSha256": sha256(&bytes), "modelBytes": bytes.len(), "padding": padding_view(model)})
}
fn main() {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "loop".into());
    let fixture_root = PathBuf::from(args.next().expect("fixture root"));
    if mode == "once" {
        let fixture = args.next().expect("fixture");
        match extract(&fixture_root.join(&fixture)) {
            Ok((nanos, model)) => println!("{}", emit("sample", 0, 0, &fixture, nanos, &model)),
            Err(error) => { println!("{}", json!({"arm":"stock","fixture":fixture,"error":error})); std::process::exit(1); }
        }
        return;
    }
    let evidence = PathBuf::from(args.next().expect("evidence"));
    let mut lines = Vec::new();
    let mut sink = 0u64;
    for round in 0..(WARMUP + SAMPLES) {
        let record = if round >= WARMUP { "sample" } else { "warmup" };
        let plan = if round % 2 == 0 { ["asymmetric", "symmetric"] } else { ["symmetric", "asymmetric"] };
        for (slot, fixture) in plan.into_iter().enumerate() {
            match extract(&fixture_root.join(fixture)) {
                Ok((nanos, model)) => {
                    sink = sink.wrapping_add(black_box(model.to_string().len() as u64));
                    if record == "sample" {
                        let path = evidence.join("models").join(format!("stock-{fixture}.json"));
                        if !path.exists() {
                            let _ = fs::create_dir_all(path.parent().unwrap());
                            let _ = fs::write(&path, serde_json::to_vec_pretty(&model).unwrap_or_default());
                        }
                    }
                    lines.push(emit(record, round, slot, fixture, nanos, &model));
                }
                Err(error) => lines.push(json!({"record": record, "round": round, "slot": slot, "arm": "stock", "fixture": fixture, "error": error})),
            }
        }
    }
    let _ = fs::create_dir_all(&evidence);
    fs::write(evidence.join("stock-rows.jsonl"), lines.iter().map(|line| line.to_string()).collect::<Vec<_>>().join("\n") + "\n").expect("rows");
    println!("{}", json!({"rows": lines.len(), "sink": sink}));
}
