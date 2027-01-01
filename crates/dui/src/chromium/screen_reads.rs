//! Decides what one sample of a screen shows: whether it is ready, where it is, and which parts
//! change on their own. The page only reads the DOM.

use super::{
    page_reads::{address, in_js_order, is_space, rows, text},
    render_tree::render_tree,
};
use serde_json::{Map, Value};
use url::Url;

const MAX_OPTIONS: usize = 6;

/// The values of each select that offers a choice.
fn select_options(reading: &Value) -> Vec<Value> {
    rows(reading, "selects")
        .iter()
        .filter_map(|select| {
            let mut values: Vec<&Value> = Vec::new();
            for value in rows(select, "values") {
                if values.len() < MAX_OPTIONS && !values.contains(&value) {
                    values.push(value);
                }
            }
            (values.len() > 1)
                .then(|| serde_json::json!({"current": select["current"], "values": values}))
        })
        .collect()
}

/// The local address that the page's only canonical link names.
fn canonical_path(reading: &Value) -> Option<String> {
    let [link] = rows(reading, "canonicals") else {
        return None;
    };
    let link = link.as_str()?.trim_matches(is_space);
    if link.is_empty() {
        return None;
    }
    let link = Url::parse(text(reading, "baseURI")).ok()?.join(link).ok()?;
    (link.origin().ascii_serialization() == text(reading, "origin")).then(|| address(&link))
}

/// Whether the root route was answered and the app then moved on to another path.
fn left_the_root(reading: &Value) -> bool {
    let navigation = &reading["navigation"];
    navigation["status"] == 200
        && text(navigation, "name").strip_suffix('/') == Some(text(reading, "origin"))
        && text(reading, "pathname") != "/"
}

/// The sample as the settle loop, the audits and the report read it. `null` when the page has no
/// probe yet. `assertion` is the source fact that proves the screen, if the spec has one.
pub(super) fn observation(mut reading: Value, assertion: &Value) -> Value {
    if !reading.is_object() {
        return Value::Null;
    }
    let mut found = Map::new();
    let mut set = |key: &str, value: Value| {
        found.insert(key.into(), value);
    };
    let fact = &reading["fact"];
    // A fact from the source is exact proof of the screen, so the selector no longer counts.
    let is_ready = if fact.is_object() {
        fact["visible"] == true
    } else {
        reading["selectorMatches"].as_u64().is_some_and(|n| n > 0)
    };
    set("ready", is_ready.into());
    set("selectorVisible", reading["selectorVisible"].take());
    let status = reading["navigation"]["status"]
        .as_u64()
        .filter(|status| *status > 0);
    set("documentStatus", status.into());
    set("canonicalPath", canonical_path(&reading).into());
    if let (Some(fact), Some(assertion)) = (reading["fact"].as_object(), assertion.as_object()) {
        let mut proof = assertion.clone();
        proof.extend(fact.clone());
        set("screenAssertion", proof.into());
    }
    if reading["emptyMount"] == true {
        set("emptyMount", true.into());
    }
    if left_the_root(&reading) {
        set("redirectedTo", reading["path"].clone());
        set("documentOrigin", reading["origin"].clone());
    }
    set("slots", reading["slots"].take());
    set("instances", reading["instances"].take());
    set("hits", in_js_order(rows(&reading, "hits")).into());
    if reading["text"].is_string() {
        set("text", reading["text"].take());
    }
    set("path", reading["path"].take());
    set("width", reading["width"].take());
    let selects = select_options(&reading);
    if !selects.is_empty() {
        set("selectOptions", selects.into());
    }
    let tree = render_tree(&reading);
    // The settle loop does not wait for a region that changes on its own.
    let volatile: Vec<_> = tree
        .iter()
        .zip(rows(&reading, "elements"))
        .filter(|(_, element)| element["busy"] == true)
        .map(|(node, _)| node["id"].clone())
        .collect();
    if !tree.is_empty() {
        set("renderTree", tree.into());
    }
    if !volatile.is_empty() {
        set("volatile", volatile.into());
    }
    if reading["pendingTimers"].as_u64().is_some_and(|n| n > 0) {
        set("pendingTimers", reading["pendingTimers"].take());
    }
    let overlays = in_js_order(rows(&reading, "overlaySlots"));
    if !overlays.is_empty() {
        set("overlaySlots", overlays.into());
    }
    found.into()
}

#[cfg(test)]
#[path = "screen_reads/tests.rs"]
mod tests;
