//! The platform control an element stands for. The look tables and the expansion into
//! ordinary boxes live in [`crate::controls`].

use super::{ColorScheme, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A control the platform draws, such as a Compose `Switch`. The element's children stay
/// the content the app supplied until the expansion replaces them with drawn parts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Control {
    pub kind: String,
    /// The table that draws the control, such as `material3`.
    pub look: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<ColorScheme>,
    /// The conditions that hold. An absent state is known not to hold.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub state: BTreeSet<ControlState>,
    /// Numbers the look reads, such as `value`, `minimum`, `maximum` and `count`.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "canonical_numbers"
    )]
    pub numbers: BTreeMap<String, f64>,
    /// Slot name to the identifiers of the direct children that fill it. A child that no
    /// slot names belongs to `content`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Vec<String>>,
    /// What the drawn picture still lacks. Source extraction leaves it absent; its
    /// presence says that the children are drawn parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlState {
    Disabled,
    Checked,
    /// Neither checked nor unchecked.
    Mixed,
    Selected,
    Hovered,
    Pressed,
    Focused,
    Expanded,
    Error,
    Indeterminate,
    /// The window that holds the control is not the active one, so a desktop platform
    /// draws it without its accent. Absent means the active window.
    Inactive,
}

impl ControlState {
    /// The name a look table uses in its conditions.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "disabled" => Self::Disabled,
            "checked" => Self::Checked,
            "mixed" => Self::Mixed,
            "selected" => Self::Selected,
            "hovered" => Self::Hovered,
            "pressed" => Self::Pressed,
            "focused" => Self::Focused,
            "expanded" => Self::Expanded,
            "error" => Self::Error,
            "indeterminate" => Self::Indeterminate,
            "inactive" => Self::Inactive,
            _ => return None,
        })
    }
}

/// Writes whole numbers without a fraction, as every number of the model.
fn canonical_numbers<S: serde::Serializer>(
    numbers: &BTreeMap<String, f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Number(#[serde(serialize_with = "super::number")] f64);
    serializer.collect_map(numbers.iter().map(|(name, value)| (name, Number(*value))))
}

/// `switch`, `list-row`: lower-case words joined by hyphens.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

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
