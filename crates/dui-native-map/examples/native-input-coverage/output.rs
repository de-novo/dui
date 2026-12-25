//! Compare the last declaration at each independent destination. Source offsets,
//! the order of parts, and changes to an overridden declaration are immaterial.
use super::Result;
use dui_core::source_model::{StyleProperty, StyleValue, accepts_style_value};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Element {
    #[serde(flatten)]
    root: Target,
    #[serde(default)]
    parts: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    on: Option<String>,
    state: Option<String>,
    style: Vec<Declaration>,
    #[serde(rename = "unresolvedStyle")]
    gaps: Vec<Value>,
}

#[derive(Deserialize)]
struct Declaration {
    property: String,
    value: Value,
    when: Option<Value>,
}

#[derive(PartialOrd, Ord, PartialEq, Eq)]
struct Key<'a> {
    property: &'a str,
    part: Option<&'a str>,
    state: Option<&'a str>,
    condition: Option<String>,
}

impl Element {
    fn targets(&self) -> impl Iterator<Item = &Target> {
        std::iter::once(&self.root).chain(&self.parts)
    }

    fn winners(&self) -> BTreeMap<Key<'_>, &Value> {
        let mut out = BTreeMap::new();
        for target in self.targets() {
            for d in &target.style {
                let key = Key {
                    property: &d.property,
                    part: target.on.as_deref(),
                    state: target.state.as_deref(),
                    condition: d.when.as_ref().map(Value::to_string),
                };
                out.insert(key, &d.value);
            }
        }
        out
    }
}

pub fn changes<'a>(
    full: &'a Element,
    control: &Element,
    declared: &BTreeSet<String>,
    defaults: &[(String, Value)],
) -> Result<BTreeSet<&'a str>> {
    let mut found = BTreeSet::new();
    if full.targets().any(|t| !t.gaps.is_empty()) {
        return Ok(found);
    }
    let prior = control.winners();
    for (key, value) in full.winners() {
        let name = key.property;
        if !declared.contains(name)
            || prior.get(&key) == Some(&value)
            || defaults
                .iter()
                .any(|(property, v)| property == name && v == value)
        {
            continue;
        }
        let property: StyleProperty = serde_json::from_value(Value::String(name.into()))?;
        let typed: StyleValue = serde_json::from_value(value.clone())?;
        if !matches!(typed, StyleValue::Unresolved { .. }) && accepts_style_value(property, &typed)
        {
            found.insert(name);
        }
    }
    Ok(found)
}
