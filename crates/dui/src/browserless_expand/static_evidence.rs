//! Owns carrying source evidence of a static document over to its executed elements.

use super::evidence_props::{
    RUNTIME_INLINE_STYLE_PROP, reserved_popover_prop, reserved_scroll_prop,
};
use serde_json::{Map, Value};

fn json_literal_value(expression: &Value) -> Option<&Value> {
    (expression.get("kind").and_then(Value::as_str) == Some("literal"))
        .then(|| expression.get("value"))?
}

fn static_document_xpaths<'a>(
    node: &'a Value,
    xpath: &str,
    out: &mut std::collections::BTreeMap<String, &'a Value>,
) {
    let mut tag_counts = std::collections::BTreeMap::<String, usize>::new();
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if child.get("kind").and_then(Value::as_str) != Some("element") {
            continue;
        }
        let tag = child
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let index = tag_counts.get(&tag).copied().unwrap_or_default() + 1;
        tag_counts.insert(tag.clone(), index);
        let child_xpath = format!("{xpath}/{tag}[{index}]");
        out.insert(child_xpath.clone(), child);
        static_document_xpaths(child, &child_xpath, out);
    }
}

pub(super) fn static_document_evidence_map(
    root: &Value,
) -> std::collections::BTreeMap<String, &Value> {
    let mut out = std::collections::BTreeMap::new();
    if root.get("kind").and_then(Value::as_str) == Some("element") {
        let tag = root
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or("html")
            .to_owned();
        let xpath = format!("/{tag}[1]");
        out.insert(xpath.clone(), root);
        static_document_xpaths(root, &xpath, &mut out);
    }
    out
}

fn html_attribute_string(expression: &Value) -> Option<String> {
    match json_literal_value(expression)? {
        Value::String(text) => Some(text.clone()),
        Value::Bool(true) => Some(String::new()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn comparable_attribute_value(name: &str, value: String) -> String {
    if matches!(name, "src" | "href" | "action" | "poster") && !value.contains("://") {
        value
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned()
    } else {
        value
    }
}

fn static_direct_attributes(
    props: &Map<String, Value>,
) -> Option<std::collections::BTreeMap<String, String>> {
    let mut attributes = std::collections::BTreeMap::new();
    for (name, expression) in props {
        if name == "style" || name.starts_with("data-dui-") || name.chars().any(char::is_uppercase)
        {
            continue;
        }
        attributes.insert(
            name.clone(),
            comparable_attribute_value(name, html_attribute_string(expression)?),
        );
    }
    Some(attributes)
}

fn runtime_direct_attributes(node: &Value) -> Option<std::collections::BTreeMap<String, String>> {
    static_direct_attributes(node.get("props").and_then(Value::as_object)?)
}

fn copy_style_evidence(
    node: &mut Value,
    original: &Value,
    key: &str,
    inline_unchanged: bool,
    stable_context: bool,
) {
    let Some(entries) = original.get(key).and_then(Value::as_array) else {
        return;
    };
    if inline_unchanged && stable_context {
        node[key] = Value::Array(entries.clone());
        return;
    }
    let filtered = entries
        .iter()
        .filter(|entry| {
            let syntax = if key == "style" {
                entry
                    .get("from")
                    .and_then(|from| from.get("syntax"))
                    .and_then(Value::as_str)
            } else {
                entry.get("syntax").and_then(Value::as_str)
            };
            if syntax == Some("inline") {
                inline_unchanged
            } else {
                stable_context
            }
        })
        .cloned()
        .collect::<Vec<_>>();
    if filtered.is_empty() {
        if let Some(object) = node.as_object_mut() {
            object.remove(key);
        }
    } else {
        node[key] = Value::Array(filtered);
    }
}

pub(super) fn copy_static_document_evidence(
    node: &mut Value,
    evidence: &std::collections::BTreeMap<String, &Value>,
    paths: &std::collections::BTreeMap<&str, &str>,
    stable_context: bool,
) {
    let xpath = node
        .get("props")
        .and_then(Value::as_object)
        .and_then(|props| props.get("data-dui-execution-xpath"))
        .and_then(html_attribute_string);
    let runtime_inline_style = node
        .get("props")
        .and_then(Value::as_object)
        .and_then(|props| props.get(RUNTIME_INLINE_STYLE_PROP))
        .and_then(html_attribute_string);
    if let Some(xpath) = xpath
        && let Some(shipped) = paths.get(xpath.as_str())
        && let Some(original) = evidence.get(*shipped)
        && original.get("tag") == node.get("tag")
    {
        let original_props = original.get("props").and_then(Value::as_object);
        let unchanged_attributes = match (
            original_props.and_then(static_direct_attributes),
            runtime_direct_attributes(node),
        ) {
            (Some(original_attributes), Some(runtime_attributes)) => {
                original_attributes == runtime_attributes
            }
            _ => false,
        };
        if unchanged_attributes {
            // An opaque attribute and an absent runtime style are not
            // evidence of equality. Otherwise a removed declaration could
            // reappear on a tree with no live style object to override it.
            let inline_style_unchanged = match original_props.and_then(|props| props.get("style")) {
                Some(style) => html_attribute_string(style)
                    .is_some_and(|value| runtime_inline_style.as_ref() == Some(&value)),
                None => runtime_inline_style.is_none(),
            };
            copy_style_evidence(
                node,
                original,
                "style",
                inline_style_unchanged,
                stable_context,
            );
            copy_style_evidence(
                node,
                original,
                "unresolvedStyle",
                inline_style_unchanged,
                stable_context,
            );
            if let (Some(original_props), Some(props)) = (
                original_props,
                node.get_mut("props").and_then(Value::as_object_mut),
            ) {
                for (name, value) in original_props {
                    if name != "className"
                        && name.chars().any(char::is_uppercase)
                        && !reserved_scroll_prop(name)
                        && !reserved_popover_prop(name)
                    {
                        props.entry(name.clone()).or_insert_with(|| value.clone());
                    }
                }
            }
        }
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            copy_static_document_evidence(child, evidence, paths, stable_context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::copy_static_document_evidence;
    use crate::browserless_expand::evidence_props::literal;
    use serde_json::json;

    #[test]
    fn moved_elements_never_reuse_selector_results_from_their_previous_context() {
        let original = json!({"tag":"p","props":{},"style":[
            {"from":{"syntax":"stylesheet"},"property":"color"},
            {"from":{"syntax":"inline"},"property":"width"}],
            "unresolvedStyle":[{"syntax":"stylesheet"},{"syntax":"inline"}]});
        let mut live =
            json!({"tag":"p","props":{"data-dui-execution-xpath":literal(json!("/p[1]"))}});
        copy_static_document_evidence(
            &mut live,
            &[("/p[2]".into(), &original)].into(),
            &[("/p[1]", "/p[2]")].into(),
            false,
        );
        assert_eq!(live["style"], json!([original["style"][1]]));
        assert_eq!(
            live["unresolvedStyle"],
            json!([original["unresolvedStyle"][1]])
        );
    }

    #[test]
    fn removed_opaque_inline_styles_cannot_supply_declarations() {
        let original = json!({"tag":"div","props":{"style":{"kind":"opaque","text":"unknown"}},
            "style":[{"from":{"syntax":"inline"},"property":"width"}],
            "unresolvedStyle":[{"syntax":"inline"}]});
        for stable in [true, false] {
            let mut live =
                json!({"tag":"div","props":{"data-dui-execution-xpath":literal(json!("/div[1]"))}});
            copy_static_document_evidence(
                &mut live,
                &[("/div[1]".into(), &original)].into(),
                &[("/div[1]", "/div[1]")].into(),
                stable,
            );
            assert!(live.get("style").is_none());
            assert!(live.get("unresolvedStyle").is_none());
        }
    }
}
