//! Spec-extracted CSS property initial values and inheritance facts.
//!
//! Reads the embedded clean-room fact table in `rules/css-property-values.v1.json`.
//! The facts come from W3C webref's machine-readable property definitions; this module
//! contains no per-property value table and performs no I/O.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const CSS_PROPERTY_VALUES_PATH: &str = "dui-css/rules/css-property-values.v1.json";
pub const CSS_PROPERTY_VALUES_JSON: &str = include_str!("../rules/css-property-values.v1.json");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CssPropertyValueFacts {
    pub initial: String,
    pub inherited: String,
    pub href: String,
    pub longhands: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawCssPropertyValueFacts {
    initial: String,
    inherited: String,
    href: String,
    #[serde(default)]
    longhands: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawCssPropertyValues {
    version: u32,
    properties: BTreeMap<String, RawCssPropertyValueFacts>,
    #[serde(rename = "legacyAliases", default)]
    legacy_aliases: BTreeMap<String, String>,
}

struct CssPropertyValues {
    properties: BTreeMap<String, CssPropertyValueFacts>,
    legacy_aliases: BTreeMap<String, String>,
}

fn parse_table() -> CssPropertyValues {
    let raw: RawCssPropertyValues = serde_json::from_str(CSS_PROPERTY_VALUES_JSON)
        .expect("embedded css-property-values.v1.json must be valid");
    assert_eq!(raw.version, 1, "css property values table version");
    CssPropertyValues {
        properties: raw
            .properties
            .into_iter()
            .map(|(name, facts)| {
                (
                    name,
                    CssPropertyValueFacts {
                        initial: facts.initial,
                        inherited: facts.inherited,
                        href: facts.href,
                        longhands: facts.longhands,
                    },
                )
            })
            .collect(),
        legacy_aliases: raw.legacy_aliases,
    }
}

fn table() -> &'static CssPropertyValues {
    static TABLE: OnceLock<CssPropertyValues> = OnceLock::new();
    TABLE.get_or_init(parse_table)
}

fn direct_facts(name: &str) -> Option<&'static CssPropertyValueFacts> {
    table().properties.get(name)
}

/// The spec property-definition facts for a CSS property. Legacy aliases use the
/// aliased property's definition, matching the `legacyAliasOf` fact recorded in webref.
pub fn facts(name: &str) -> Option<&'static CssPropertyValueFacts> {
    let mut current = name;
    for _ in 0..8 {
        if let Some(facts) = direct_facts(current) {
            return Some(facts);
        }
        current = table().legacy_aliases.get(current)?.as_str();
    }
    None
}

/// The spec initial-value text for a property, exactly as recorded in its property
/// definition. Shorthands can legitimately say `see individual properties`; callers
/// must resolve the exact longhand they are evaluating rather than guessing.
pub fn initial_value_text(name: &str) -> Option<&'static str> {
    facts(name).map(|facts| facts.initial.as_str())
}

fn direct_inherited(text: &str) -> Option<bool> {
    let lower = text.trim().to_ascii_lowercase();
    if lower == "yes" {
        return Some(true);
    }
    if lower.starts_with("no") {
        return Some(false);
    }
    None
}

/// Whether the property is inherited according to its spec definition. For a shorthand
/// whose definition defers to its longhands, derive the shorthand fact only when every
/// recorded longhand agrees; mixed or unknown longhands stay unknown.
pub fn inherited(name: &str) -> Option<bool> {
    let facts = facts(name)?;
    if let Some(inherited) = direct_inherited(&facts.inherited) {
        return Some(inherited);
    }
    if facts.longhands.is_empty() {
        return None;
    }
    let mut inherited = None;
    for longhand in &facts.longhands {
        let longhand_inherited =
            direct_facts(longhand).and_then(|facts| direct_inherited(&facts.inherited))?;
        match (inherited, longhand_inherited) {
            (None, value) => inherited = Some(value),
            (Some(value), next) if value == next => {}
            _ => return None,
        }
    }
    inherited
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn embedded_table_covers_model_inputs_with_spec_citations() {
        let parsed: Value =
            serde_json::from_str(CSS_PROPERTY_VALUES_JSON).expect("valid css property values JSON");
        assert_eq!(parsed["version"].as_u64(), Some(1));
        let properties = parsed["properties"].as_object().expect("properties object");
        assert_eq!(properties.len(), table().properties.len());
        assert!(properties.len() > 700);
        for (name, entry) in properties {
            assert!(
                entry["href"]
                    .as_str()
                    .is_some_and(|href| href.starts_with("https://")),
                "{name} needs a spec citation"
            );
            assert!(
                entry["initial"]
                    .as_str()
                    .is_some_and(|initial| !initial.trim().is_empty()),
                "{name} needs initial-value text"
            );
            assert!(
                entry["inherited"]
                    .as_str()
                    .is_some_and(|inherited| !inherited.trim().is_empty()),
                "{name} needs inheritance text"
            );
        }
    }

    #[test]
    fn initial_and_inherited_facts_come_from_the_table() {
        assert_eq!(initial_value_text("background-color"), Some("transparent"));
        assert_eq!(initial_value_text("background-image"), Some("none"));
        assert_eq!(initial_value_text("transform-origin"), Some("50% 50%"));
        assert_eq!(inherited("color"), Some(true));
        assert_eq!(inherited("background-color"), Some(false));
        assert_eq!(inherited("text-decoration-line"), Some(false));
    }

    #[test]
    fn legacy_aliases_and_shorthand_longhands_use_spec_facts() {
        assert_eq!(
            initial_value_text("word-wrap"),
            initial_value_text("overflow-wrap")
        );
        assert_eq!(inherited("word-wrap"), inherited("overflow-wrap"));
        assert_eq!(inherited("white-space"), Some(true));
        assert_eq!(
            initial_value_text("background"),
            Some("see individual properties")
        );
    }
}
