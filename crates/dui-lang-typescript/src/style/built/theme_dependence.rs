//! Owns whether a value reads a theme-dependent custom property.

use std::collections::BTreeSet;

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

pub(super) fn references_dependent_var(raw: &str, dependent: &BTreeSet<String>) -> bool {
    let names = css_variable_names(raw);
    if names.iter().any(|name| dependent.contains(*name)) {
        return true;
    }
    // If a variable reference uses syntax outside the bounded identifier subset, stay
    // conservative rather than dropping a possible theme-dependent declaration.
    raw.contains("var(") && names.is_empty()
}
