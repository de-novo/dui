use serde_json::{json, Value};
use std::io::{self, Read};

include!(concat!(env!("OUT_DIR"), "/width_query.rs"));

fn verdict(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "matched",
        Some(false) => "false",
        None => "unknown",
    }
}

fn main() {
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw).expect("stdin");
    let cases: Vec<Value> = serde_json::from_str(&raw).expect("json cases");
    let results: Vec<Value> = cases
        .iter()
        .map(|case| {
            let query = case["query"].as_str().expect("query");
            let width = case["width"].as_u64().expect("width");
            let width = u32::try_from(width).expect("width fits u32");
            json!({ "verdict": verdict(call_width_query(query, width)) })
        })
        .collect();
    let report = json!({
        "commit": PINNED_COMMIT,
        "blob": PINNED_BLOB,
        "functionSha256": FUNCTION_SHA256,
        "results": results,
    });
    println!("{}", report);
}
