//! Owns what a script run proves about a document's attributes and text.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AttrFact {
    Value(Value),
    Unknown(String),
    Removed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TextFact {
    Value(String),
    Unknown(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ScriptFacts {
    pub(crate) attrs: BTreeMap<usize, BTreeMap<String, AttrFact>>,
    pub(crate) text: BTreeMap<usize, TextFact>,
    pub(crate) changed_sources: BTreeSet<usize>,
    pub(crate) has_unproven_effects: bool,
}
