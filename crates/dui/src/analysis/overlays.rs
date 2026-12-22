//! Presents dialogs that were opened during a capture as screens of their own.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A capture that opened a compiler-found dialog becomes that screen's overlay node
/// (`<path>#overlay:<slug>`), like a dialog found by clicking, with its source location.
pub(super) fn present_fact_overlay(
    cell: &mut Value,
    row: &BTreeMap<String, Value>,
    overlay_facts: &BTreeMap<String, &Value>,
) {
    let Some(open) = cell["observation"]["forcedOverlay"]
        .as_object()
        .filter(|o| o["slug"].is_string())
        .cloned()
    else {
        return;
    };
    let Some(parent) = cell["path"].as_str().map(str::to_owned) else {
        return;
    };
    let slug = open["slug"].as_str().unwrap_or("dialog");
    let source: Vec<Value> = row
        .keys()
        .filter_map(|id| overlay_facts.get(id))
        .map(|f| json!({"file": f["file"], "line": f["line"], "element": f["label"]}))
        .collect();
    cell["path"] = json!(format!("{parent}#overlay:{slug}"));
    cell["overlay"] = json!({
        "kind": "dialog",
        "parentPath": parent,
        "slug": slug,
        "title": open["title"],
        "triggerLabel": open["title"],
        "scope": "main",
        "method": "compiler",
        "source": source,
    });
}
