//! Owns the mark of an element that a script added to a static document.

use super::evidence_props::literal;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The place of the nearest shipped element around an added one. It is not the place of the added
/// element itself, which has none.
const ADDED_IN: &str = "data-dui-added-in";

/// Marks each element of `root` whose live path is in `added`. `shipped` are the elements of the
/// source by their path in the shipped document.
pub(super) fn mark_added_elements(
    root: &mut Value,
    shipped: &BTreeMap<String, &Value>,
    added: &BTreeMap<&str, &str>,
) {
    if let Some(props) = root.get_mut("props").and_then(Value::as_object_mut) {
        // The application may use the name for something else.
        props.remove(ADDED_IN);
        let place = live_path(props)
            .and_then(|path| added.get(path))
            .and_then(|owner| shipped.get(*owner))
            .and_then(|owner| source_place(&owner["location"]));
        if let Some(place) = place {
            props.insert(ADDED_IN.into(), literal(Value::String(place)));
        }
    }
    // An index would write a `children` into a text, which has none.
    let children = root.get_mut("children").and_then(Value::as_array_mut);
    for child in children.into_iter().flatten() {
        mark_added_elements(child, shipped, added);
    }
}

fn live_path(props: &Map<String, Value>) -> Option<&str> {
    props.get("data-dui-execution-xpath")?["value"].as_str()
}

fn source_place(location: &Value) -> Option<String> {
    let file = location["file"].as_str()?;
    let (line, column) = (location["line"].as_u64()?, location["column"].as_u64()?);
    Some(format!("{file}:{line}:{column}"))
}

#[cfg(test)]
mod tests {
    use super::{ADDED_IN, mark_added_elements};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[test]
    fn only_an_added_element_names_the_shipped_one_around_it() {
        let element = |path: &str, children: &[Value]| {
            json!({"kind": "element", "children": children, "props": {
                "data-dui-execution-xpath": {"kind": "literal", "value": path},
                (ADDED_IN): {"kind": "literal", "value": "forged"}}})
        };
        let text = json!({"kind": "text", "value": "a"});
        let added = element("/main[1]/p[1]", std::slice::from_ref(&text));
        let mut root = element("/main[1]", &[added]);
        let main = json!({"location": {"file": "index.html", "line": 12, "column": 3}});
        let shipped = BTreeMap::from([("/main[1]".to_owned(), &main)]);
        mark_added_elements(
            &mut root,
            &shipped,
            &BTreeMap::from([("/main[1]/p[1]", "/main[1]")]),
        );
        assert!(root["props"].get(ADDED_IN).is_none());
        assert_eq!(
            root["children"][0]["props"][ADDED_IN]["value"],
            "index.html:12:3"
        );
        assert_eq!(root["children"][0]["children"][0], text);
    }
}
