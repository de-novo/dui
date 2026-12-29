//! Element trees: what a widget and the values around it become on screen.
use super::*;
mod bars;
mod context_values;
mod edited_rows;
mod environment;
mod gtk_opened;
mod gtk_options;
mod menus;
mod panels;
mod selection;
mod table_content;
mod table_invalid;
mod table_parts;
mod tooltips;

/// A converter that declares nothing. Readers append to its lists, so every
/// call gets new ones.
fn quiet() -> V {
    json!({"$log":"convert","fresh":{"style":[],"unresolvedStyle":[]}})
}
/// A converter that returns an object without any member.
fn bare() -> V {
    json!({"$log":"convert","fresh":{}})
}
/// The members of `base`, then those of `more` over them.
fn with(mut base: V, more: V) -> V {
    let V::Object(more) = more else {
        panic!("members, not {more}")
    };
    base.as_object_mut().expect("an object").extend(more);
    base
}
fn widget(kind: &str, arguments: V) -> V {
    json!({"type":kind,"arguments":arguments})
}
fn place(file: &str) -> V {
    json!({"file":file,"line":1,"column":1})
}
/// A widget of a platform at the first line of a file.
fn root(platform: &str, file: &str, widget: V) -> V {
    with(json!({"platform":platform,"location":place(file)}), widget)
}
/// The results of several calls in one process, none of which may throw.
#[track_caller]
fn made<const N: usize>(steps: [V; N]) -> [V; N] {
    let rows: Vec<V> = run(steps.into())
        .iter()
        .map(|row| value(row).clone())
        .collect();
    rows.try_into().expect("a reply for each call")
}
#[track_caller]
fn made_all(steps: Vec<V>) -> Vec<V> {
    run(steps).iter().map(|row| value(row).clone()).collect()
}
fn known(v: Option<&V>) -> Option<&V> {
    v.filter(|v| **v != undefined())
}
/// A member that may be undefined. The objects before it have to be there.
#[track_caller]
fn at<'a>(from: &'a V, path: &str) -> Option<&'a V> {
    let (parents, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut found = from;
    for key in parents.split('.').filter(|key| !key.is_empty()) {
        found = known(member(found, key)).unwrap_or_else(|| panic!("no {key} of {path} in {from}"));
    }
    assert!(found.is_object() || found.is_array(), "no {path} in {from}");
    known(member(found, last))
}
fn member<'a>(from: &'a V, key: &str) -> Option<&'a V> {
    match key.parse::<usize>() {
        Ok(index) => from.get(index),
        Err(_) => from.get(key),
    }
}
/// A member whose parents may be absent too, as with `?.`.
fn maybe<'a>(from: &'a V, path: &str) -> Option<&'a V> {
    path.split('.')
        .try_fold(from, |found, key| known(member(found, key)))
}
/// A member that has to be there.
#[track_caller]
fn got<'a>(from: &'a V, path: &str) -> &'a V {
    at(from, path).unwrap_or_else(|| panic!("no {path} in {from}"))
}
/// The children, which have to be there.
#[track_caller]
fn children(node: &V) -> &Vec<V> {
    got(node, "children").as_array().expect("children")
}
/// The items of an optional list.
fn items<'a>(node: &'a V, path: &str) -> &'a [V] {
    maybe(node, path).map_or(&[], |v| v.as_array().expect("a list"))
}
fn is_kind(node: &V, kind: &str) -> bool {
    maybe(node, "control.kind").is_some_and(|v| v == kind)
}
fn has_state(node: &V, state: &str) -> bool {
    items(node, "control.state").iter().any(|v| v == state)
}
/// The reasons of one element.
fn reasons(node: &V) -> Vec<&str> {
    items(node, "unresolvedStyle")
        .iter()
        .map(|row| got(row, "reason").as_str().expect("a reason"))
        .collect()
}
/// The reasons of an element and everything in it.
fn open(node: &V) -> Vec<&str> {
    nodes(node).into_iter().flat_map(reasons).collect()
}
#[track_caller]
fn assert_says(reason: &str, words: &str) {
    assert!(reason.contains(words), "{words} in {reason}");
}
/// The first text of an element.
#[track_caller]
fn said(node: &V) -> &str {
    got(node, "parts.0.value").as_str().expect("a text")
}
/// Every text in an element.
fn words(node: &V) -> Vec<&str> {
    if node["kind"] == "text" {
        return vec![said(node)];
    }
    items(node, "children").iter().flat_map(words).collect()
}
/// The first value that an element declares for a property.
fn styled<'a>(node: &'a V, property: &str) -> Option<&'a V> {
    items(node, "style")
        .iter()
        .find(|row| row["property"] == property)
        .map(|row| got(row, "value"))
}
/// Whether an id stands in a list of ids.
fn holds(ids: &V, node: &V) -> bool {
    ids.as_array().expect("ids").contains(got(node, "id"))
}
