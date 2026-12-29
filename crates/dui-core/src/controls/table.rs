//! The data of `rules/controls/<look>.v1.json`. It says what a platform draws for a control.
//! Nothing here depends on the platform: a look adds values, not code.

use super::{condition::alternatives, moves::Moves};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Table {
    pub schema_version: u32,
    pub look: String,
    /// Another look that supplies what this one does not define. That look extends none.
    pub extends: Option<String>,
    /// The system release whose controls the table describes, such as `iOS 26`.
    pub system: Option<String>,
    /// The unit of text sizes written as plain numbers: `dp` unless the platform scales text.
    pub text_unit: Option<String>,
    /// Whether the line height of a text is a multiple of its size, so that it changes with a size
    /// that the app sets.
    #[serde(default)]
    pub line_height_scales: bool,
    /// Style every control root starts with, such as the platform's font.
    #[serde(default)]
    pub base: Values,
    pub sources: BTreeMap<String, String>,
    #[serde(default)]
    pub colors: BTreeMap<String, ColorToken>,
    #[serde(default)]
    pub text: BTreeMap<String, TextStyle>,
    #[serde(default)]
    pub glyphs: BTreeMap<String, Glyph>,
    pub controls: BTreeMap<String, Look>,
}

pub(super) type Values = BTreeMap<String, Value>;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ColorToken {
    pub light: String,
    /// Absent when the platform publishes one value for both schemes.
    pub dark: Option<String>,
    /// The style property with which an app replaces this color on one control.
    pub author: Option<String>,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TextStyle {
    pub style: Values,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Glyph {
    pub view_box: String,
    pub d: String,
    /// Stroke width in view box units. Without it the shape is filled.
    pub stroke: Option<f64>,
    /// Whether the shape takes the width and the height of its box apart, with a stroke that
    /// keeps its width. Without it the shape keeps its proportions.
    #[serde(default)]
    pub stretch: bool,
    pub source: String,
}

/// How one control looks.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Look {
    pub source: String,
    /// Numbers the platform uses when the app gives none.
    #[serde(default)]
    pub defaults: BTreeMap<String, f64>,
    /// Variants and sizes that no condition names because the plain parts draw them.
    #[serde(default)]
    pub plain: Vec<String>,
    #[serde(default)]
    pub open: Vec<Open>,
    /// What the controls inside take from this one unless they state it: `size`, `variant`,
    /// states, and numbers such as `number:column-lines`.
    #[serde(default)]
    pub hands: Vec<String>,
    pub root: Part,
}

impl Look {
    /// Whether the look tells this variant or size from the others. `field` is `variant`
    /// or `size`.
    pub fn knows(&self, field: &str, name: &str) -> bool {
        self.plain.iter().any(|plain| plain == name) || self.root.names(field, name)
    }
}

/// Something the picture lacks while the conditions hold.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Open {
    #[serde(default, rename = "if")]
    pub conditions: Vec<String>,
    pub what: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Part {
    pub name: Option<String>,
    /// Overrides the control's source for this part.
    pub source: Option<String>,
    /// The place among its siblings, for a part that an app can move, such as the wheel of the
    /// year in a date. Parts without one have the place 0, and equal places keep their order.
    pub place: Option<Amount>,
    #[serde(default)]
    pub only: Vec<String>,
    /// A text style of the table.
    #[serde(rename = "type")]
    pub text_style: Option<String>,
    #[serde(default)]
    pub style: Values,
    #[serde(default)]
    pub when: Vec<When>,
    /// The app tints the fill through the opacity of this part in its current state.
    #[serde(default)]
    pub tint_fill: bool,
    /// What CSS `::selection` would hold for the text in this part.
    #[serde(default)]
    pub selection: Values,
    pub repeat: Option<Repeat>,
    pub slot: Option<String>,
    /// The controls of the slot are as wide as this part.
    #[serde(default)]
    pub stretch: bool,
    /// The box, width and height, that the pictures of the slot fill as far as their proportions
    /// allow.
    pub fills: Option<[f64; 2]>,
    /// Nothing in the slot is larger than this part.
    #[serde(default)]
    pub fits: bool,
    /// The slot constrains the line box, but the glyph can paint outside it at its own size.
    #[serde(default)]
    pub natural_symbols: bool,
    /// Each repetition of the parts around holds the slot's nodes, copied.
    #[serde(default)]
    pub copies: bool,
    pub text: Option<String>,
    /// One text per repetition.
    #[serde(default)]
    pub texts: Vec<String>,
    pub glyph: Option<String>,
    pub arc: Option<Arc>,
    pub morph: Option<Morph>,
    /// Paths with gradients and shadows, as the model writes a drawing.
    pub drawing: Option<serde_json::Value>,
    #[serde(rename = "use")]
    pub control: Option<Use>,
    /// What moves by itself for as long as the control shows the part.
    #[serde(default)]
    pub moves: Vec<Moves>,
    #[serde(default)]
    pub parts: Vec<Part>,
}

impl Part {
    /// Whether this part or one in it has a place for the slot, whatever the conditions say.
    pub fn holds_slot(&self, slot: &str) -> bool {
        let inner = self
            .control
            .iter()
            .flat_map(|control| control.slots.values());
        let repeats = matches!(&self.repeat, Some(Repeat::Named(name)) if name.strip_prefix("slot:") == Some(slot));
        self.slot.as_deref() == Some(slot)
            || repeats
            || inner.into_iter().any(|outer| outer == slot)
            || self.parts.iter().any(|part| part.holds_slot(slot))
    }

    fn names(&self, field: &str, name: &str) -> bool {
        let whens = self.when.iter().flat_map(|when| &when.conditions);
        let each = self.only.iter().chain(whens);
        each.flat_map(|one| alternatives(one)).any(|condition| {
            condition
                .trim_start_matches('!')
                .split_once(':')
                .is_some_and(|(found, names)| {
                    found == field && names.split('|').any(|one| one == name)
                })
        }) || self.parts.iter().any(|part| part.names(field, name))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct When {
    #[serde(rename = "if")]
    pub conditions: Vec<String>,
    #[serde(rename = "type")]
    pub text_style: Option<String>,
    #[serde(default)]
    pub style: Values,
    #[serde(default)]
    pub selection: Values,
}

/// `7`, a number of the control such as `"count"`, or one part per node of `"slot:items"`.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Repeat {
    Times(usize),
    Named(String),
}

/// A part of a circle, clockwise from twelve o'clock. `from` and `to` are turns.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Arc {
    pub size: f64,
    pub stroke: f64,
    pub from: Amount,
    pub to: Amount,
    #[serde(default)]
    pub round: bool,
    /// The ends go on straight for half the stroke.
    #[serde(default)]
    pub square: bool,
    pub wave: Option<Wave>,
}

/// An arc whose radius swings between two lengths, `count` times in a turn, and starts at the
/// outer one.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wave {
    pub count: f64,
    pub inner: f64,
    pub outer: f64,
}

/// A shape on its way from one glyph to another: `at` is 0 for the first and 1 for the
/// second. Both have the same commands.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Morph {
    pub from: String,
    pub to: String,
    pub at: Amount,
}

/// Another control of the same look inside this one.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Use {
    pub kind: String,
    pub variant: Option<String>,
    pub size: Option<String>,
    #[serde(default)]
    pub state: Vec<String>,
    /// States of the outer control that also hold for the inner one.
    #[serde(default)]
    pub inherit: Vec<String>,
    #[serde(default)]
    pub numbers: BTreeMap<String, Amount>,
    /// Numbers of the outer control that the inner one shares, as far as they are known.
    #[serde(default)]
    pub shared: Vec<String>,
    /// Inner slot name to the outer slot whose nodes fill it.
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    /// Inner slot name to a fixed text.
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
}

/// A number, or a number that follows one of the control's.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Amount {
    Fixed(f64),
    Linear(Linear),
}

/// The numbers that a length grows with: one name, or several that are multiplied.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum Factors {
    One(String),
    All(Vec<String>),
}

impl Factors {
    pub fn names(&self) -> &[String] {
        match self {
            Self::One(name) => std::slice::from_ref(name),
            Self::All(names) => names,
        }
    }
}

/// `times × by + plus`, or for a length `times × percent` of the parent plus
/// `times × dp + plus`. Without `times` the number is one, and with several names it is what
/// they give multiplied.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Linear {
    pub times: Option<Factors>,
    pub by: Option<f64>,
    pub percent: Option<f64>,
    pub dp: Option<f64>,
    /// A number of its own, so it may follow another one than `times`.
    pub plus: Option<Box<Amount>>,
    /// The result is no more than this. A percentage has no limit.
    pub most: Option<f64>,
    /// The result is no less than this. A percentage has no limit.
    pub least: Option<f64>,
    /// A percentage stays this far from both ends of the parent, before `plus` is added.
    pub inside: Option<Box<Amount>>,
    /// A length in whole points, rounded down, also when a percentage makes it known only to
    /// the layout.
    #[serde(default)]
    pub floor: bool,
}
