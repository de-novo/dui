use serde_json::Value;
use std::{fs, path::Path};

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
