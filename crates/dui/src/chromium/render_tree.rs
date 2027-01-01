//! Builds the nodes of a render tree from what the page read of each visible element: its ID, its
//! nearest listed ancestor, its text, its name and its box.

use super::page_reads::{cut, is_space, one_line, rounded, rows, text};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

const MAX_TEXT: usize = 120;
const MAX_CLASS: usize = 160;
/// Only a list of font families is ever longer.
const MAX_VALUE: usize = 80;

fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|key| text(value, key))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// The texts that are not blank, separated by a space.
fn joined(texts: &[Value], clean: impl Fn(&str) -> String) -> String {
    let texts: Vec<_> = texts
        .iter()
        .filter_map(Value::as_str)
        .map(clean)
        .filter(|text| !text.is_empty())
        .collect();
    texts.join(" ")
}

fn trimmed(text: &str) -> String {
    text.trim_matches(is_space).to_owned()
}

fn unfolded(text: &str) -> String {
    one_line(text, usize::MAX)
}

/// The number at the start of a computed length, rounded. A keyword counts as zero.
fn pixels(length: &str) -> i64 {
    let number = length.trim_end_matches(|c: char| c == '%' || c.is_ascii_alphabetic());
    rounded(&number.parse::<f64>().unwrap_or_default().into())
}

fn sides(style: &Value, property: &str, suffix: &str) -> Value {
    let side = |name: &str| pixels(text(style, &format!("{property}{name}{suffix}")));
    json!({
        "top": side("Top"),
        "right": side("Right"),
        "bottom": side("Bottom"),
        "left": side("Left"),
    })
}

fn box_model(style: &Value) -> Value {
    let mut boxes = json!({
        "margin": sides(style, "margin", ""),
        "padding": sides(style, "padding", ""),
        "border": sides(style, "border", "Width"),
    });
    for property in ["borderRadius", "gap"] {
        let value = text(style, property);
        if !matches!(value, "" | "0px" | "normal") {
            boxes[property] = value.into();
        }
    }
    boxes
}

fn visual_style(computed: &Value) -> Value {
    let mut style = Map::new();
    for property in [
        "color",
        "backgroundColor",
        "fontSize",
        "fontWeight",
        "display",
    ] {
        style.insert(property.into(), computed[property].clone());
    }
    let mut set = |property: &str, absent: &str| {
        let value = text(computed, property);
        if !value.is_empty() && value != absent {
            style.insert(property.into(), cut(value, MAX_VALUE).into());
        }
    };
    set("lineHeight", "normal");
    set("fontFamily", "");
    set("position", "static");
    if text(computed, "display").contains("flex") {
        set("flexDirection", "");
        set("justifyContent", "normal");
        set("alignItems", "normal");
    }
    style.into()
}

/// What names a control without a text of its own, in the order that assistive technology uses.
fn accessible_name(names: &Value) -> String {
    let candidates = [
        joined(rows(names, "labelledBy"), trimmed),
        joined(rows(names, "labels"), unfolded),
        joined(rows(names, "linkedLabels"), unfolded),
        unfolded(text(names, "wrappingLabel")),
        trimmed(text(names, "buttonValue")),
        unfolded(first(&names["description"], &["ariaLabel", "alt", "text"])),
    ];
    let name = candidates.into_iter().find(|name| !name.is_empty());
    cut(&name.unwrap_or_default(), MAX_TEXT)
}

fn attributes(element: &Value, shown: &str) -> Map<String, Value> {
    let read = &element["attributes"];
    let mut attributes = Map::new();
    for (name, value) in read.as_object().into_iter().flatten() {
        let value = value.as_str().unwrap_or_default();
        if name != "class" && !value.is_empty() {
            attributes.insert(name.clone(), cut(value, MAX_TEXT).into());
        }
    }
    if read["disabled"] == "" {
        attributes.insert("disabled".into(), "true".into());
    }
    let is_named = ["aria-label", "title", "placeholder"]
        .iter()
        .any(|name| attributes.contains_key(*name));
    if shown.is_empty() && !is_named {
        let name = accessible_name(&element["names"]);
        if !name.is_empty() {
            attributes.insert("aria-label".into(), name.into());
        }
    }
    if let Some(parent) = element["domParent"].as_u64() {
        attributes.insert("data-dui-dom-parent".into(), format!("p{parent}").into());
    }
    let class = trimmed(text(read, "class"));
    if !class.is_empty() {
        attributes.insert("class".into(), cut(&class, MAX_CLASS).into());
    }
    attributes
}

/// The nodes of the `elements` that the page read, in document order.
pub(crate) fn render_tree(reading: &Value) -> Vec<Value> {
    let elements = rows(reading, "elements");
    let mut counts = HashMap::new();
    let mut ids: Vec<String> = Vec::with_capacity(elements.len());
    let mut nodes = Vec::with_capacity(elements.len());
    for element in elements {
        let tag = text(element, "tag");
        let role = text(element, "role");
        let count = counts.entry(tag).or_insert(0_usize);
        let read = &element["attributes"];
        let id = match (text(read, "data-testid"), text(read, "id"), role) {
            ("", "", "") => format!("{tag}#{count}"),
            ("", "", role) => format!("{tag}[role={role}]#{count}"),
            ("", id, _) => format!("#{id}"),
            (test_id, _, _) => format!("[data-testid={test_id}]"),
        };
        *count += 1;
        let mut shown = cut(&joined(rows(element, "ownTexts"), trimmed), MAX_TEXT);
        if shown.is_empty() {
            shown = one_line(text(element, "shown"), MAX_TEXT);
        }
        let attributes = attributes(element, &shown);
        let rect = &element["rect"];
        let mut node = Map::new();
        if let Some(lines) = element.get("textLines") {
            node.insert("textLines".into(), lines.clone());
        }
        node.insert("id".into(), id.as_str().into());
        node.insert("tag".into(), tag.into());
        if !role.is_empty() {
            node.insert("role".into(), role.into());
        }
        node.insert("text".into(), shown.into());
        node.insert(
            "rect".into(),
            json!({
                "x": rounded(&rect["x"]),
                "y": rounded(&rect["y"]),
                "width": rounded(&rect["width"]),
                "height": rounded(&rect["height"]),
            }),
        );
        node.insert("style".into(), visual_style(&element["style"]));
        let parent = element["parent"]
            .as_u64()
            .and_then(|index| ids.get(usize::try_from(index).ok()?));
        if let Some(parent) = parent {
            node.insert("parentId".into(), parent.as_str().into());
        }
        node.insert("boxModel".into(), box_model(&element["style"]));
        if !attributes.is_empty() {
            node.insert("attributes".into(), attributes.into());
        }
        ids.push(id);
        nodes.push(node.into());
    }
    nodes
}

#[cfg(test)]
#[path = "render_tree/tests.rs"]
mod tests;
