//! Owns whether a value reads a theme-dependent custom property.

use super::{custom_properties::CustomVars, rules::Rule};
use std::collections::{BTreeMap, BTreeSet};

fn css_variable_names(raw: &str) -> Vec<&str> {
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'-' && bytes[index + 1] == b'-' {
            let start = index;
            index += 2;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'-' | b'_'))
            {
                index += 1;
            }
            out.push(&raw[start..index]);
        } else {
            index += 1;
        }
    }
    out
}

/// Custom properties whose value differs between color themes, directly or through `var()`.
pub(super) struct DependentNames(BTreeSet<String>);

impl DependentNames {
    pub(super) fn reads(&self, raw: &str) -> bool {
        let names = css_variable_names(raw);
        if names.iter().any(|name| self.0.contains(*name)) {
            return true;
        }
        // If a variable reference uses syntax outside the bounded identifier subset, stay
        // conservative rather than dropping a possible theme-dependent declaration.
        raw.contains("var(") && names.is_empty()
    }
}

fn proven_value<'a>(vars: &CustomVars<'a>, name: &str) -> Option<&'a str> {
    vars.get(name).copied().flatten()
}

pub(super) fn dependent_names(
    vars: &CustomVars<'_>,
    themed: &[&CustomVars<'_>],
    rules: &BTreeMap<&str, Vec<Rule<'_>>>,
) -> DependentNames {
    let mut values: Vec<(&str, &str)> = Vec::new();
    let mut dependent = DependentNames(BTreeSet::new());
    let names: BTreeSet<&str> = std::iter::once(&vars)
        .chain(themed)
        .flat_map(|vars| vars.keys().copied())
        .collect();
    for name in names {
        let value = proven_value(vars, name);
        if themed.iter().any(|vars| proven_value(vars, name) != value) {
            dependent.0.insert(name.to_owned());
        } else {
            values.extend(value.map(|value| (name, value)));
        }
    }
    for (name, rules) in rules {
        values.extend(rules.iter().map(|rule| (*name, rule.value)));
    }
    loop {
        let added: Vec<_> = values
            .iter()
            .filter(|(name, value)| !dependent.0.contains(*name) && dependent.reads(value))
            .map(|(name, _)| (*name).to_owned())
            .collect();
        if added.is_empty() {
            return dependent;
        }
        dependent.0.extend(added);
    }
}
