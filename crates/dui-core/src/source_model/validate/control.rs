//! Checks the names, numbers and slots of a control.

use crate::source_model::control::{
    Control, ControlPart, ThemeColor, is_color, is_color_name, is_name,
};
use crate::source_model::tree::Node;
use std::collections::BTreeSet;

/// The rules a JSON Schema cannot express, as `(field, message)`.
pub(super) fn problems(control: &Control, children: &[Node]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let names = [
        ("kind", Some(&control.kind)),
        ("look", Some(&control.look)),
        ("variant", control.variant.as_ref()),
        ("size", control.size.as_ref()),
    ];
    for (field, name) in names {
        if name.is_some_and(|name| !is_name(name)) {
            found.push((field.to_owned(), "must be a lower-case name".to_owned()));
        }
    }
    for (name, value) in &control.numbers {
        if !value.is_finite() {
            found.push((format!("numbers/{name}"), "must be finite".to_owned()));
        }
    }
    for (name, color) in &control.colors {
        let mut wrong = |message: &str| found.push((format!("colors/{name}"), message.to_owned()));
        if !is_color_name(name) {
            wrong("must be the name of a color, such as onSurface");
        }
        let ThemeColor { light, dark } = color;
        let mut given = light.iter().chain(dark).peekable();
        if given.peek().is_none() {
            wrong("must give a light or a dark color");
        }
        if !given.all(|value| is_color(value)) {
            wrong("must be #rrggbb or #rrggbbaa");
        }
    }
    for (index, ControlPart { part, style, .. }) in control.parts.iter().enumerate() {
        if !is_name(part) {
            let field = format!("parts/{index}/part");
            found.push((field, "must be a lower-case name".to_owned()));
        }
        if style.is_empty() {
            found.push((
                format!("parts/{index}/style"),
                "must not be empty".to_owned(),
            ));
        }
    }
    // Once the control is drawn, the slotted nodes sit inside its parts.
    let known: BTreeSet<&str> = children.iter().map(Node::id).collect();
    let mut used = BTreeSet::new();
    for (slot, ids) in &control.slots {
        for id in ids {
            if !used.insert(id.as_str()) {
                found.push((format!("slots/{slot}"), format!("{id} fills two slots")));
            } else if control.open.is_none() && !known.contains(id.as_str()) {
                found.push((format!("slots/{slot}"), format!("{id} is not a child")));
            }
        }
    }
    found
}
