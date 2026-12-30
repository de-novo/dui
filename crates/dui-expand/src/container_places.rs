//! Names query containers by their place in the executed document.
//!
//! The id of an expanded element ends in its number in the page, so an element that is added
//! before it changes the id. Its path among the elements of the document stays the same, unless
//! one of the same tag is added before it or before an element around it.

use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, btree_map::Entry};

/// The id of the element at each place. A path that two elements have, as in two documents or
/// two shadow trees, names neither of them.
fn ids_by_place(root: &sm::Node) -> BTreeMap<&str, &str> {
    let mut ids = BTreeMap::new();
    collect(root, &mut ids);
    ids.into_iter()
        .filter_map(|(place, id)| Some((place, id?)))
        .collect()
}

fn collect<'a>(node: &'a sm::Node, ids: &mut BTreeMap<&'a str, Option<&'a str>>) {
    if let sm::Node::Element(element) = node {
        if let Some(sm::Expr::Literal {
            value: Value::String(place),
        }) = element.props.get("data-dui-execution-xpath")
        {
            match ids.entry(place) {
                Entry::Vacant(entry) => {
                    entry.insert(Some(&element.id));
                }
                Entry::Occupied(mut entry) => {
                    entry.insert(None);
                }
            }
        }
        let shadow = element.shadow_root.as_deref();
        for child in shadow
            .and_then(|root| root.children.as_ref())
            .into_iter()
            .flatten()
        {
            collect(child, ids);
        }
    }
    for child in node.children() {
        collect(child, ids);
    }
}

/// `sizes` by element id, as sizes by place. An element without a place of its own keeps its id.
pub fn sizes_by_place(root: &sm::Node, sizes: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    if sizes.is_empty() {
        return BTreeMap::new();
    }
    let places: BTreeMap<_, _> = ids_by_place(root)
        .into_iter()
        .map(|(place, id)| (id, place))
        .collect();
    sizes
        .iter()
        .map(|(id, size)| {
            let key = places.get(id.as_str()).map_or(id.as_str(), |place| place);
            (key.to_owned(), *size)
        })
        .collect()
}

/// Those of `sizes` whose place `root` has. One by an id stays.
pub fn sizes_of_places_in(root: &sm::Node, sizes: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let ids = ids_by_place(root);
    let has = |key: &str| !key.starts_with('/') || ids.contains_key(key);
    let found = sizes.iter().filter(|(key, _)| has(key));
    found.map(|(key, size)| (key.clone(), *size)).collect()
}

/// `sizes` by place or id, as sizes by id. A place that `root` does not have names no element.
pub(crate) fn sizes_by_id(root: &sm::Node, sizes: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let is_place = |key: &str| key.starts_with('/');
    if !sizes.keys().any(|key| is_place(key)) {
        return sizes.clone();
    }
    let ids = ids_by_place(root);
    sizes
        .iter()
        .filter_map(|(key, size)| {
            let id = if is_place(key) {
                *ids.get(key.as_str())?
            } else {
                key
            };
            Some((id.to_owned(), *size))
        })
        .collect()
}
