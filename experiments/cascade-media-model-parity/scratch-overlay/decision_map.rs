//! Runtime lookup of a precomputed Lightning CSS decision map.
//!
//! The map is JSON loaded before extraction. Keys are the exact `&str` values
//! passed into `width_query`. This module does not parse CSS and does not call
//! Lightning CSS. A missing key is a miss: the caller still receives `None`,
//! and the log says `miss` so that is not recorded as an unknown hit.

use serde_json::{Map, Value};
use std::fs;
use std::sync::Mutex;

static MODE: Mutex<String> = Mutex::new(String::new());
static MAP: Mutex<Option<Value>> = Mutex::new(None);
static LOG: Mutex<Vec<Value>> = Mutex::new(Vec::new());

struct Cell {
    verdict: Option<bool>,
    reason: Option<String>,
    op: Option<String>,
    threshold: Option<Value>,
    negate: Option<bool>,
}

fn word(verdict: Option<bool>) -> &'static str {
    match verdict {
        Some(true) => "matched",
        Some(false) => "false",
        None => "unknown",
    }
}

fn mode() -> String {
    let mode = MODE.lock().expect("mode").clone();
    if mode.is_empty() {
        panic!("decision map was not initialized");
    }
    mode
}

pub fn init_from_env() {
    let mode = std::env::var("CASCADE_MEDIA_MODE").unwrap_or_else(|_| "map".to_owned());
    if mode != "capture" && mode != "map" {
        panic!("CASCADE_MEDIA_MODE must be capture or map, got {mode}");
    }
    if mode == "map" {
        let path = std::env::var("CASCADE_MEDIA_MAP").expect("CASCADE_MEDIA_MAP");
        let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path}: {error}"));
        let value: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("map json: {error}"));
        let entries = value
            .get("entries")
            .and_then(Value::as_object)
            .unwrap_or_else(|| panic!("map has no entries object"));
        if entries.is_empty() {
            panic!("map entries are empty");
        }
        *MAP.lock().expect("map") = Some(value);
    } else {
        *MAP.lock().expect("map") = None;
    }
    *MODE.lock().expect("mode") = mode;
    LOG.lock().expect("log").clear();
}

pub fn begin() {
    LOG.lock().expect("log").clear();
}

pub fn take() -> Vec<Value> {
    std::mem::take(&mut *LOG.lock().expect("log"))
}

pub fn note_query(raw: &str, node_kind: &str) {
    LOG.lock().expect("log").push(serde_json::json!({
        "event": "query",
        "raw": raw,
        "nodeKind": node_kind,
    }));
}

pub fn note_skip(children: &[(&str, &str)]) {
    let children: Vec<Value> = children
        .iter()
        .map(|(kind, text)| serde_json::json!({"kind": kind, "text": text}))
        .collect();
    LOG.lock().expect("log").push(serde_json::json!({
        "event": "skip",
        "children": children,
    }));
}

fn cell(raw: &str, width: u32) -> Option<Cell> {
    let guard = MAP.lock().expect("map");
    let map = guard.as_ref()?;
    let entry = map.get("entries")?.as_object()?.get(raw)?;
    let width_cell = entry.get(width.to_string())?;
    let verdict = match width_cell.get("verdict")?.as_str()? {
        "matched" => Some(true),
        "false" => Some(false),
        "unknown" => None,
        other => panic!("map verdict {other} for {raw:?} at {width}"),
    };
    Some(Cell {
        verdict,
        reason: width_cell
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_owned),
        op: width_cell.get("op").and_then(Value::as_str).map(str::to_owned),
        threshold: width_cell.get("threshold").cloned(),
        negate: width_cell.get("negate").and_then(Value::as_bool),
    })
}

pub fn decide(raw: &str, width: u32, pinned: Option<bool>) -> Option<bool> {
    let mode = mode();
    let found = if mode == "map" { cell(raw, width) } else { None };
    let (lookup, returned, reason, op, threshold, negate) = if mode == "capture" {
        ("capture", pinned, None, None, None, None)
    } else if let Some(found) = found {
        (
            "hit",
            found.verdict,
            found.reason,
            found.op,
            found.threshold,
            found.negate,
        )
    } else {
        ("miss", None, None, None, None, None)
    };
    let mut record = Map::new();
    record.insert("event".into(), Value::String("call".into()));
    record.insert("raw".into(), Value::String(raw.to_owned()));
    record.insert("width".into(), Value::from(width));
    record.insert("lookup".into(), Value::String(lookup.into()));
    record.insert(
        "mapVerdict".into(),
        if lookup == "hit" {
            Value::String(word(returned).into())
        } else {
            Value::Null
        },
    );
    record.insert("pinnedVerdict".into(), Value::String(word(pinned).into()));
    record.insert("reason".into(), reason.map(Value::String).unwrap_or(Value::Null));
    record.insert("op".into(), op.map(Value::String).unwrap_or(Value::Null));
    record.insert("threshold".into(), threshold.unwrap_or(Value::Null));
    record.insert("negate".into(), negate.map(Value::Bool).unwrap_or(Value::Null));
    LOG.lock().expect("log").push(Value::Object(record));
    returned
}
