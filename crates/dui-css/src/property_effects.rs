//! Spec-derived CSS property paint/layout effect classification.
//!
//! Reads the embedded clean-room table in `rules/css-property-effects.v1.json`.
//! Any CSS property absent from the table is treated conservatively as possibly
//! affecting both paint and layout (`affects_paint: true, affects_layout: true`).
//! This module contains no hardcoded CSS property name lists and performs no I/O.

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const CSS_PROPERTY_EFFECTS_PATH: &str = "dui-css/rules/css-property-effects.v1.json";
pub const CSS_PROPERTY_EFFECTS_JSON: &str = include_str!("../rules/css-property-effects.v1.json");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PropertyEffect {
    pub affects_paint: bool,
    pub affects_layout: bool,
}

impl PropertyEffect {
    pub const CONSERVATIVE: Self = Self {
        affects_paint: true,
        affects_layout: true,
    };

    pub fn degrades(self) -> bool {
        self.affects_paint || self.affects_layout
    }
}

fn parse_effects(text: &str) -> BTreeMap<String, PropertyEffect> {
    let mut out = BTreeMap::new();
    let mut in_properties = false;
    let mut current_property: Option<String> = None;
    let mut current_paint: Option<bool> = None;
    let mut current_layout: Option<bool> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if !in_properties {
            if line == "\"properties\": {" {
                in_properties = true;
            }
            continue;
        }
        if current_property.is_none() {
            if line.starts_with('}') {
                break;
            }
            if let Some(rest) = line.strip_prefix('"')
                && let Some((name, after)) = rest.split_once("\": {")
                && after.trim().is_empty()
            {
                current_property = Some(name.to_ascii_lowercase());
                current_paint = None;
                current_layout = None;
            }
            continue;
        }
        if line.starts_with('}') {
            if let Some(name) = current_property.take() {
                out.insert(
                    name,
                    PropertyEffect {
                        affects_paint: current_paint.unwrap_or(true),
                        affects_layout: current_layout.unwrap_or(true),
                    },
                );
            }
            current_paint = None;
            current_layout = None;
            continue;
        }
        let cleaned = line.trim_end_matches(',');
        if let Some((key, value)) = cleaned.split_once(": ") {
            match key.trim_matches('"') {
                "affectsPaint" => {
                    if value == "true" {
                        current_paint = Some(true);
                    } else if value == "false" {
                        current_paint = Some(false);
                    }
                }
                "affectsLayout" => {
                    if value == "true" {
                        current_layout = Some(true);
                    } else if value == "false" {
                        current_layout = Some(false);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn table() -> &'static BTreeMap<String, PropertyEffect> {
    static TABLE: OnceLock<BTreeMap<String, PropertyEffect>> = OnceLock::new();
    TABLE.get_or_init(|| parse_effects(CSS_PROPERTY_EFFECTS_JSON))
}

/// Classify a CSS property from the checked-in spec table. Properties absent from the
/// table default conservatively to affecting both paint and layout.
pub fn classify(css_property: &str) -> PropertyEffect {
    let key = css_property.trim().to_ascii_lowercase();
    table()
        .get(&key)
        .copied()
        .unwrap_or(PropertyEffect::CONSERVATIVE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn embedded_table_is_valid_json_with_spec_citations_and_matches_parser() {
        let parsed: Value =
            serde_json::from_str(CSS_PROPERTY_EFFECTS_JSON).expect("valid property effects JSON");
        assert_eq!(parsed["version"].as_u64(), Some(1));
        let properties = parsed["properties"]
            .as_object()
            .expect("properties object in css-property-effects.v1.json");
        assert!(!properties.is_empty());
        assert_eq!(table().len(), properties.len());
        for (name, entry) in properties {
            let paint = entry["affectsPaint"]
                .as_bool()
                .expect("affectsPaint boolean");
            let layout = entry["affectsLayout"]
                .as_bool()
                .expect("affectsLayout boolean");
            let spec = entry["spec"].as_str().expect("spec citation string");
            assert!(
                !spec.trim().is_empty(),
                "property {name} must carry a CSS spec citation"
            );
            let actual = classify(name);
            assert_eq!(
                actual,
                PropertyEffect {
                    affects_paint: paint,
                    affects_layout: layout,
                },
                "parser mismatch for {name}"
            );
        }
    }

    #[test]
    fn interaction_only_properties_do_not_degrade_while_unknown_properties_do() {
        for property in [
            "cursor",
            "pointer-events",
            "user-select",
            "transition",
            "transition-duration",
            "will-change",
        ] {
            let effect = classify(property);
            assert!(
                !effect.degrades(),
                "{property} should not degrade paint or layout"
            );
        }
        for property in [
            "filter",
            "clip-path",
            "mix-blend-mode",
            "unknown-future-prop",
        ] {
            let effect = classify(property);
            assert!(
                effect.affects_paint && effect.affects_layout && effect.degrades(),
                "{property} must default conservatively to degrading paint and layout"
            );
        }
    }
}
