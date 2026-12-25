//! The platform control an element stands for. The look tables and the expansion into
//! ordinary boxes live in [`crate::controls`].

use super::{StyleDeclaration, environment::ColorScheme};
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
    /// Colors that the theme of the app sets, by the color of the look that each replaces,
    /// such as `primary`. What the look derives from such a color follows it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, ThemeColor>,
    /// Slot name to the identifiers of the direct children that fill it. A child that no
    /// slot names belongs to `content`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Vec<String>>,
    /// What the app says of single parts of the control, such as the thumb of a slider, in the
    /// order in which it counts: a later entry wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ControlPart>,
    /// What the drawn picture still lacks. Source extraction leaves it absent; its
    /// presence says that the children are drawn parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Vec<String>>,
}

/// The style that an app gives one part of a control. It is stronger than the look and than the
/// colors of the app's theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlPart {
    /// What the part is on the screen, by a name that all toolkits share:
    /// `rules/control-parts.v1.json` lists them.
    pub part: String,
    /// The states that all have to hold for the style to count.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub state: BTreeSet<ControlState>,
    pub style: Vec<StyleDeclaration>,
}

/// A color of the app's theme. A scheme that it leaves out keeps the color of the look.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}

impl ThemeColor {
    pub fn of(&self, scheme: ColorScheme) -> Option<&str> {
        match scheme {
            ColorScheme::Light => self.light.as_deref(),
            ColorScheme::Dark => self.dark.as_deref(),
        }
    }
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
    struct Number(#[serde(serialize_with = "super::number::number")] f64);
    serializer.collect_map(numbers.iter().map(|(name, value)| (name, Number(*value))))
}

/// `onSurfaceVariant`: the name of a color in a look.
pub(super) fn is_color_name(name: &str) -> bool {
    name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// `#rrggbb` or `#rrggbbaa`.
pub(super) fn is_color(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 6 | 8) && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// `switch`, `list-row`: lower-case words joined by hyphens.
pub(super) fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
