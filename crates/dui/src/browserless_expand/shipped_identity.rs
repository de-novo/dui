//! Owns telling the elements a document shipped from the ones its scripts added.

use super::evidence_values::json_u64;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The elements of an executed document that ran its own scripts.
pub(super) struct DocumentElements<'a> {
    /// The path of each shipped element in the document as it was shipped, by its path now.
    pub(super) shipped: BTreeMap<&'a str, &'a str>,
    /// The nearest shipped element around each added one, by the path of the added one. The added
    /// element has no other place in the source.
    pub(super) added: BTreeMap<&'a str, &'a str>,
}

const NO_PATH: &str = "execution-proof-missing: no live element path";
const DUPLICATE: &str = "execution-proof-missing: duplicate live path";
const AMBIGUOUS: &str = "execution-proof-missing: ambiguous shipped element identity";
const UNPLACED: &str = "execution-proof-missing: static element has no shipped identity";
const MISCOUNTED: &str = "execution-proof-missing: inconsistent evidence of added elements";

impl<'a> DocumentElements<'a> {
    /// Reads only the worker's own fields. Attributes supplied by the application are never proof,
    /// and a shipped element may occur at most once in a snapshot.
    pub(super) fn of(execution: &'a Value) -> Result<Self, String> {
        let mut elements = Self {
            shipped: BTreeMap::new(),
            added: BTreeMap::new(),
        };
        let mut origins = BTreeSet::new();
        let mut remaining = vec![(&execution["tree"], None::<&'a str>)];
        while let Some((node, owner)) = remaining.pop() {
            if node["kind"] == "text" {
                continue;
            }
            let path = node["xpath"].as_str().ok_or(NO_PATH)?;
            if elements.shipped.contains_key(path) || elements.added.contains_key(path) {
                return Err(DUPLICATE.into());
            }
            let owner = if let Some(origin) = node["shippedXpath"].as_str() {
                if path.is_empty() || origin.is_empty() || !origins.insert(origin) {
                    return Err(AMBIGUOUS.into());
                }
                elements.shipped.insert(path, origin);
                origin
            } else {
                let owner = owner.filter(|owner| added_inside(node, owner));
                let owner = owner.ok_or(UNPLACED)?;
                elements.added.insert(path, owner);
                owner
            };
            for child in node["children"].as_array().into_iter().flatten() {
                remaining.push((child, Some(owner)));
            }
        }
        let reported = json_u64(execution["documentScripts"].get("connectedGeneratedCount"));
        if elements.added.len() as u64 != reported {
            return Err(MISCOUNTED.into());
        }
        Ok(elements)
    }
}

/// Whether the worker marked the element as added inside the shipped element `owner`.
fn added_inside(node: &Value, owner: &str) -> bool {
    let provenance = &node["provenance"];
    node["kind"] == "element"
        && provenance["label"] == "runtime-created"
        && provenance["runtimeOnly"] == true
        && provenance["runtimeOwner"] == owner
}

#[cfg(test)]
mod tests {
    use super::DocumentElements;
    use serde_json::{Value, json};

    const MAIN: &str = "/html[1]/body[1]/main[1]";

    fn added(tag: &str, path: &str, children: &[Value]) -> Value {
        json!({"kind": "element", "tag": tag, "xpath": path, "children": children,
            "provenance": {"label": "runtime-created", "runtimeOnly": true, "runtimeOwner": MAIN}})
    }

    fn document() -> Value {
        let moved = json!({"kind": "element", "tag": "p", "xpath": format!("{MAIN}/div[1]/p[1]"),
            "shippedXpath": format!("{MAIN}/p[1]"), "children": []});
        let label = json!({"kind": "text", "value": "new"});
        let wrapper = added("div", &format!("{MAIN}/div[1]"), &[label, moved]);
        json!({
            "tree": {"kind": "element", "tag": "main", "xpath": MAIN, "shippedXpath": MAIN,
                "children": [wrapper, added("video", &format!("{MAIN}/video[1]"), &[])]},
            "documentScripts": {"connectedGeneratedCount": 2},
        })
    }

    #[test]
    fn an_added_element_has_the_nearest_shipped_one_as_its_place() {
        let execution = document();
        let elements = DocumentElements::of(&execution).expect("each element has a place");
        let wrapper = format!("{MAIN}/div[1]");
        assert_eq!(elements.added[wrapper.as_str()], MAIN);
        assert!(!elements.shipped.contains_key(wrapper.as_str()));
        // A shipped element that a script moved keeps its own place.
        let moved = format!("{MAIN}/div[1]/p[1]");
        assert_eq!(elements.shipped[moved.as_str()], format!("{MAIN}/p[1]"));
    }

    #[test]
    fn an_element_without_a_proven_place_is_refused() {
        for (pointer, value) in [
            (
                "/tree/children/1/provenance/runtimeOwner",
                json!("/html[1]"),
            ),
            ("/tree/children/1/provenance/runtimeOnly", Value::Null),
            (
                "/tree/children/1/provenance/label",
                json!("generated-module"),
            ),
            ("/tree/children/1/xpath", json!(MAIN)),
            ("/tree/children/0/children/1/shippedXpath", json!(MAIN)),
            ("/documentScripts/connectedGeneratedCount", json!(1)),
        ] {
            let mut changed = document();
            *changed.pointer_mut(pointer).expect(pointer) = value;
            assert!(DocumentElements::of(&changed).is_err(), "{pointer}");
        }
    }
}
