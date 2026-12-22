//! Reads elements and evidence from an expanded model.

use serde_json::Value;
use std::{fs, path::Path};

pub(crate) fn html_entry_target(out: &Path) -> Value {
    let root = expanded_root(out, "index.html#document");
    find_element_by_tag(&root, "main")
        .expect("executed cascade target")
        .clone()
}

pub(crate) fn expanded_text(node: &Value) -> String {
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        return node
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|part| part.get("value").and_then(Value::as_str))
                    .collect::<String>()
            })
            .unwrap_or_default();
    }
    node.get("children")
        .and_then(Value::as_array)
        .map(|children| children.iter().map(expanded_text).collect::<String>())
        .unwrap_or_default()
}

pub(crate) fn expanded_element_text<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    let element_id = node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expression| expression.get("value"))
        .and_then(Value::as_str);
    if element_id == Some(id) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| expanded_element_text(child, id))
}

pub(crate) fn expanded_text_by_id(expanded: &str, component: &str, id: &str) -> Option<String> {
    let model: Value = serde_json::from_str(expanded).ok()?;
    let root = model
        .get("components")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(component))?
        .get("root")?;
    expanded_element_text(root, id).map(expanded_text)
}

pub(crate) fn report_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("execution report")).expect("report json")
}

pub(crate) fn find_element_by_class<'a>(node: &'a Value, class: &str) -> Option<&'a Value> {
    if node["props"]["class"]["value"].as_str() == Some(class) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| find_element_by_class(child, class))
}

pub(crate) fn collect_elements<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        out.push(node);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_elements(child, out);
    }
}

pub(crate) fn final_layout_evidence(report: &Value) -> String {
    report["layoutBridge"]["rounds"]
        .as_array()
        .and_then(|rounds| rounds.last())
        .map(|round| round["unresolvedMeasurementEvidence"].to_string())
        .unwrap_or_default()
}

pub(crate) fn find_element_by_tag<'a>(node: &'a Value, tag: &str) -> Option<&'a Value> {
    if node.get("tag").and_then(Value::as_str) == Some(tag) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| find_element_by_tag(child, tag))
}

pub(crate) fn element_with_literal_prop<'a>(
    node: &'a Value,
    name: &str,
    value: &str,
) -> Option<&'a Value> {
    if literal_prop(node, name) == Some(value) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop(child, name, value))
}

pub(crate) fn expanded_root(path: &Path, component: &str) -> Value {
    let model: Value =
        serde_json::from_slice(&fs::read(path).expect("expanded output")).expect("expanded json");
    model
        .get("components")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(component))
        .and_then(|entry| entry.get("root"))
        .cloned()
        .expect("expanded component root")
}

pub(crate) fn style_entries<'a>(element: &'a Value, property: &str) -> Vec<&'a Value> {
    element
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| entry.get("property").and_then(Value::as_str) == Some(property))
        .collect()
}

pub(crate) fn style_length_px(entry: &Value) -> Option<f64> {
    entry
        .get("value")
        .and_then(|value| value.get("value"))
        .and_then(Value::as_f64)
}

pub(crate) fn element_with_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
        == Some(id)
    {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_id(child, id))
}

pub(crate) fn literal_prop<'a>(element: &'a Value, name: &str) -> Option<&'a str> {
    element
        .get("props")
        .and_then(|props| props.get(name))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
}

pub(crate) fn expanded_model(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("expanded output")).expect("expanded json")
}

pub(crate) fn collect_elements_by_tag<'a>(node: &'a Value, tag: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    if node.get("tag").and_then(Value::as_str) == Some(tag) {
        out.push(node);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        out.extend(collect_elements_by_tag(child, tag));
    }
    out
}

pub(crate) fn expanded_element_by_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
        == Some(id)
    {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| expanded_element_by_id(child, id))
}

pub(crate) fn find_expanded_element<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && node
            .get("props")
            .and_then(|props| props.get("id"))
            .and_then(|expr| expr.get("value"))
            .and_then(Value::as_str)
            == Some(id)
    {
        return Some(node);
    }
    for key in ["children", "then", "else", "template"] {
        if let Some(items) = node.get(key).and_then(Value::as_array) {
            for item in items {
                if let Some(found) = find_expanded_element(item, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub(crate) fn read_expanded(out: &Path) -> Value {
    serde_json::from_slice(&fs::read(out).expect("expanded output")).expect("expanded json")
}

pub(crate) fn expanded_width_by_id(model: &Value, id: &str) -> Option<f64> {
    let root = &model["components"][0]["root"];
    let element = expanded_element_by_id(root, id)?;
    style_entries(element, "width")
        .first()
        .and_then(|entry| style_length_px(entry))
}

pub(crate) fn expanded_width_state_by_id<'a>(model: &'a Value, id: &str) -> Option<&'a Value> {
    let root = &model["components"][0]["root"];
    let element = expanded_element_by_id(root, id)?;
    style_entries(element, "width")
        .first()
        .and_then(|entry| entry.get("value"))
}
