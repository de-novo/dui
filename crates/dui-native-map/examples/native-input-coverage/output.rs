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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn element(style: Value, parts: Value) -> Element {
        serde_json::from_value(json!({"style":style,"parts":parts,"unresolvedStyle":[]}))
            .expect("element")
    }

    fn effect(full: &Element, control: &Element) -> bool {
        let declared = BTreeSet::from(["width".to_owned()]);
        !changes(full, control, &declared, &[])
            .expect("compare")
            .is_empty()
    }

    #[test]
    fn compare_each_part_and_state_even_if_the_same_property_follows() {
        let part = |on: &str, state: &str, n: i32| {
            json!({"on":on,"state":state,"unresolvedStyle":[],
           "style":[{"property":"width","value":{"kind":"length","value":n,"unit":"px"}}]})
        };
        let a = part("icon", "hot", 5);
        let b = part("label", "hot", 6);
        let c = part("icon", "cold", 7);
        let before = element(json!([]), json!([a, b, c]));
        let reordered = element(json!([]), json!([c, a, b]));
        assert!(!effect(&reordered, &before));
        let changed = element(json!([]), json!([part("icon", "hot", 6), b, c]));
        assert!(effect(&changed, &before));
    }

    #[test]
    fn neither_an_overridden_write_nor_a_placeholder_is_a_witness() {
        let width = |value: Value| json!({"property":"width","value":value});
        let first = width(json!({"kind":"length","value":12,"unit":"px"}));
        let last = width(json!({"kind":"length","value":16,"unit":"px"}));
        let control = element(json!([last]), json!([]));
        assert!(!effect(&element(json!([first, last]), json!([])), &control));
        for value in [
            json!({"kind":"unresolved","reason":"missing","text":"width"}),
            json!({"kind":"color","value":"#112233ff"}),
        ] {
            assert!(!effect(
                &element(json!([width(value)]), json!([])),
                &control
            ));
        }
    }
}
