//! What painting reads of the nodes of a page, by node id. Of most boxes that is the tag and
//! the place in the source, which many boxes have in common, so equal entries are kept once, also those of different cards.

use super::alike::Alike;
use serde_json::{Map, Value};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// Fields and attributes that say where a value comes from. Painting reads none of them.
const ORIGIN_FIELDS: [&str; 2] = ["classEvidence", "unmodeledStyle"];
const ORIGIN_ATTRIBUTES: [&str; 3] = [
    "data-dui-provenance",
    "data-dui-execution-",
    "data-dui-layout-read",
];

thread_local! {
    /// The different entries of all cards, by [`key`].
    static KNOWN: RefCell<Alike<Value>> = RefCell::default();
}

#[derive(Clone, Default)]
pub(crate) struct NodeTable(BTreeMap<String, Arc<Value>>);

impl NodeTable {
    pub(crate) fn get(&self, id: &str) -> Option<&Value> {
        self.0.get(id).map(Arc::as_ref)
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.values().map(Arc::as_ref)
    }

    pub(super) fn insert(&mut self, id: String, entry: Value) {
        let entry = KNOWN.with_borrow_mut(|known| known.share(key(&entry), entry));
        self.0.insert(id, entry);
    }
}

/// A number that equal entries share.
fn key(entry: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    entry.hash(&mut hasher);
    hasher.finish()
}

/// The fields of a node without those that only say where its values come from.
pub(super) fn without_origins<'a>(
    fields: impl IntoIterator<Item = (&'a String, &'a Value)>,
) -> Map<String, Value> {
    let is_origin = |name: &str| ORIGIN_ATTRIBUTES.iter().any(|from| name.starts_with(from));
    fields
        .into_iter()
        .filter(|(name, _)| !ORIGIN_FIELDS.contains(&name.as_str()))
        .map(|(name, value)| {
            let value = match value {
                Value::Object(props) if name == "props" => {
                    let props = props.iter().filter(|(name, _)| !is_origin(name));
                    Value::Object(props.map(|(n, value)| (n.clone(), value.clone())).collect())
                }
                _ => value.clone(),
            };
            (name.clone(), value)
        })
        .collect()
}

#[cfg(test)]
impl std::ops::Index<&str> for NodeTable {
    type Output = Value;

    fn index(&self, id: &str) -> &Value {
        &self.0[id]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn equal_entries_are_kept_once() {
        let mut table = NodeTable::default();
        for (id, tag) in [("a", "div"), ("b", "div"), ("c", "p")] {
            table.insert(id.into(), json!({ "tag": tag }));
        }
        assert!(Arc::ptr_eq(&table.0["a"], &table.0["b"]));
        assert_eq!(table["c"], json!({"tag": "p"}));
    }

    #[test]
    fn a_node_loses_only_what_says_where_it_comes_from() {
        let node = json!({"tag": "input", "classEvidence": {}, "unmodeledStyle": [], "props": {
            "value": 1, "data-dui-control-value": 2, "data-dui-provenance-source": 3,
            "data-dui-execution-xpath": 4}});
        let kept = without_origins(node.as_object().expect("a node"));
        let expected = json!({"tag": "input", "props": {"value": 1, "data-dui-control-value": 2}});
        assert_eq!(Value::Object(kept), expected);
    }
}
