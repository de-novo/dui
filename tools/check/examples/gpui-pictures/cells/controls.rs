//! Wrong pictures that the check has to see, drawn and compared like every cell.

use super::View;
use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A name, the cell it starts from, and what goes wrong in the root of its model.
type Control = (&'static str, &'static str, fn(&mut Value));

const CONTROLS: [Control; 6] = [
    ("color", "style.color=inherit", |root| {
        elements(root, &mut |node| {
            put(
                node,
                "color",
                json!({ "kind": "color", "value": "#2222ff" }),
            );
        });
    }),
    ("wide2", "style.width=length:px", |root| {
        widen(&mut root["children"][0]);
    }),
    ("letter", "style.paddingTop=length:px", |root| {
        *root = replaced(root, "Moon", "Mook");
    }),
    ("move1", "style.borderWidth=length:rlh", |root| {
        shift(root, 1)
    }),
    ("move2", "style.borderWidth=length:rlh", |root| {
        shift(root, 2)
    }),
    ("removed", "style.width=length:cqw", |root| {
        root["children"] = json!([]);
    }),
];

pub fn views(stored: &BTreeMap<String, Value>) -> Result<Vec<View>> {
    let mut views = Vec::new();
    for (name, cell, change) in CONTROLS {
        let mut wrong = stored
            .get(cell)
            .ok_or_else(|| format!("no stored cell {cell} for the control {name}"))?
            .clone();
        let root = &mut wrong["model"]["components"][0]["root"];
        let right = root.clone();
        change(root);
        if *root == right {
            return Err(format!("the control {name} changes nothing").into());
        }
        views.extend(View::of(cell, &wrong)?.into_iter().map(|view| View {
            file: format!("control-{name}-{}", view.file),
            control: true,
            without: None,
            ..view
        }));
    }
    Ok(views)
}

fn elements(node: &mut Value, change: &mut impl FnMut(&mut Value)) {
    if node["kind"] == "element" {
        change(node);
    }
    // Asking for `node["children"]` would give text a field that it cannot have.
    let children = node.get_mut("children").and_then(Value::as_array_mut);
    for child in children.into_iter().flatten() {
        elements(child, change);
    }
}

fn put(node: &mut Value, property: &str, value: Value) {
    let from = json!({ "syntax": "inline", "text": "control", "location": node["location"] });
    if !node["style"].is_array() {
        node["style"] = json!([]);
    }
    if let Some(style) = node["style"].as_array_mut() {
        style.retain(|entry| entry["property"] != property);
        style.push(json!({ "property": property, "value": value, "from": from }));
    }
}

/// Makes the width that counts, the last one, 2px larger.
fn widen(node: &mut Value) {
    let style = node["style"].as_array_mut();
    let widths = style.into_iter().flatten();
    if let Some(entry) = widths.filter(|entry| entry["property"] == "width").last()
        && let Some(width) = entry["value"]["value"].as_f64()
    {
        entry["value"]["value"] = json!(width + 2.0);
    }
}

fn shift(root: &mut Value, pixels: u8) {
    let node = &mut root["children"][0];
    put(
        node,
        "position",
        json!({ "kind": "keyword", "value": "relative" }),
    );
    put(
        node,
        "left",
        json!({ "kind": "length", "value": pixels, "unit": "px" }),
    );
}

fn replaced(value: &Value, from: &str, to: &str) -> Value {
    match value {
        Value::String(text) => json!(text.replace(from, to)),
        Value::Array(items) => items.iter().map(|item| replaced(item, from, to)).collect(),
        Value::Object(items) => items
            .iter()
            .map(|(key, item)| (key.clone(), replaced(item, from, to)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    }
}
