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
    /// Whether some value of the property can make the element the containing block of
    /// absolutely positioned descendants (CSS Positioned Layout 3 §2.1), and therefore the
    /// `offsetParent` of positioned and static descendants (CSSOM View §7). Entries default
    /// to `false`; the table flags the properties that can, and properties absent from the
    /// table default conservatively to `true`.
    pub contains_positioned: bool,
    /// Whether the property only applies to scroll containers (CSS Overflow 3 §3), so its
    /// layout effect is limited to elements whose `overflow` makes them one. Entries
    /// default to `false`, as do properties absent from the table.
    pub scroll_container_only: bool,
    /// The rendering condition the property's layout effect needs, when the spec limits
    /// it to one. `None` (the default, and the value for properties absent from the
    /// table) means the effect is unconditional.
    pub layout_depends_on: Option<LayoutCondition>,
    /// Whether the property belongs to the transform family whose value participates in
    /// the current transformation matrix (CSS Transforms 2 §6) rather than changing box
    /// layout. Derived from the table's `category` field.
    pub transform_family: bool,
}

/// A rendering condition a property's layout effect depends on (the table's
/// `layoutDependsOn` value).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayoutCondition {
    /// `classic-scrollbars`: the property sizes scrollbars or their gutter, which take
    /// space only for classic scrollbars; overlay scrollbars take none.
    ClassicScrollbars,
    /// `text-inflation`: the property only adjusts the user agent's automatic text size
    /// adjustment (text inflation).
    TextInflation,
    /// `font-shaping`: the property only selects glyphs or font variations, so its layout
    /// effect is limited to the advances of the element's text.
    FontShaping,
}

impl LayoutCondition {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "classic-scrollbars" => Some(Self::ClassicScrollbars),
            "text-inflation" => Some(Self::TextInflation),
            "font-shaping" => Some(Self::FontShaping),
            _ => None,
        }
    }
}

impl PropertyEffect {
    pub const CONSERVATIVE: Self = Self {
        affects_paint: true,
        affects_layout: true,
        contains_positioned: true,
        scroll_container_only: false,
        layout_depends_on: None,
        transform_family: false,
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
    let mut current_contains: Option<bool> = None;
    let mut current_scroll_only: Option<bool> = None;
    let mut current_condition: Option<LayoutCondition> = None;
    let mut current_transform_family = false;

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
                current_contains = None;
                current_scroll_only = None;
                current_condition = None;
                current_transform_family = false;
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
                        contains_positioned: current_contains.unwrap_or(false),
                        scroll_container_only: current_scroll_only.unwrap_or(false),
                        layout_depends_on: current_condition,
                        transform_family: current_transform_family,
                    },
                );
            }
            current_paint = None;
            current_layout = None;
            current_contains = None;
            current_scroll_only = None;
            current_condition = None;
            current_transform_family = false;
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
                "containsPositioned" => {
                    if value == "true" {
                        current_contains = Some(true);
                    } else if value == "false" {
                        current_contains = Some(false);
                    }
                }
                "scrollContainerOnly" => {
                    if value == "true" {
                        current_scroll_only = Some(true);
                    } else if value == "false" {
                        current_scroll_only = Some(false);
                    }
                }
                "layoutDependsOn" => {
                    current_condition = LayoutCondition::parse(value.trim_matches('"'));
                }
                "category" => {
                    current_transform_family = value.trim_matches('"') == "transform";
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
            let contains = match entry.get("containsPositioned") {
                Some(value) => value.as_bool().expect("containsPositioned boolean"),
                None => false,
            };
            let scroll_only = match entry.get("scrollContainerOnly") {
                Some(value) => value.as_bool().expect("scrollContainerOnly boolean"),
                None => false,
            };
            let condition = entry.get("layoutDependsOn").map(|value| {
                let text = value.as_str().expect("layoutDependsOn string");
                let condition = LayoutCondition::parse(text)
                    .unwrap_or_else(|| panic!("unknown layoutDependsOn {text} for {name}"));
                assert!(layout, "{name}: layoutDependsOn needs affectsLayout");
                condition
            });
            let transform_family =
                entry.get("category").and_then(serde_json::Value::as_str) == Some("transform");
            let actual = classify(name);
            assert_eq!(
                actual,
                PropertyEffect {
                    affects_paint: paint,
                    affects_layout: layout,
                    contains_positioned: contains,
                    scroll_container_only: scroll_only,
                    layout_depends_on: condition,
                    transform_family,
                },
                "parser mismatch for {name}"
            );
        }
    }

    #[test]
    fn transform_family_is_paint_time_evidence_not_layout() {
        for property in [
            "transform",
            "-webkit-transform",
            "translate",
            "rotate",
            "scale",
        ] {
            let effect = classify(property);
            assert!(effect.transform_family, "{property}");
            assert!(effect.affects_paint, "{property}");
            assert!(!effect.affects_layout, "{property}");
        }
        assert!(classify("transform-origin").transform_family);
        assert!(!classify("width").transform_family);
    }

    #[test]
    fn svg_paint_and_color_policy_still_degrade_pixels_but_not_layout() {
        for property in [
            "clip-rule",
            "mask-type",
            "fill-rule",
            "fill-opacity",
            "stroke-opacity",
            "paint-order",
            "color-interpolation",
            "stop-color",
            "stop-opacity",
            "forced-color-adjust",
        ] {
            let effect = classify(property);
            assert!(effect.affects_paint && effect.degrades(), "{property}");
            assert!(
                !effect.affects_layout && !effect.contains_positioned,
                "{property}"
            );
        }
        for property in [
            "contain",
            "transform-box",
            "stroke-linejoin",
            "unknown-geometry",
        ] {
            assert!(classify(property).affects_layout, "{property}");
        }
    }

    #[test]
    fn widget_accent_changes_paint_only() {
        let effect = classify("accent-color");
        assert!(effect.affects_paint);
        assert!(!effect.affects_layout);
        assert!(!effect.contains_positioned);
    }

    #[test]
    fn scroll_container_properties_are_scoped_and_others_are_not() {
        for property in ["scrollbar-width", "scrollbar-gutter"] {
            let effect = classify(property);
            assert!(
                effect.affects_layout && effect.scroll_container_only,
                "{property}"
            );
        }
        for property in ["width", "unknown-future-prop", "backdrop-filter"] {
            assert!(!classify(property).scroll_container_only, "{property}");
        }
        assert!(classify("-webkit-backdrop-filter").contains_positioned);
    }

    #[test]
    fn conditional_layout_effects_name_their_condition() {
        for (property, condition) in [
            ("scrollbar-width", LayoutCondition::ClassicScrollbars),
            ("scrollbar-gutter", LayoutCondition::ClassicScrollbars),
            ("-webkit-text-size-adjust", LayoutCondition::TextInflation),
            ("font-feature-settings", LayoutCondition::FontShaping),
            ("font-variant-numeric", LayoutCondition::FontShaping),
        ] {
            let effect = classify(property);
            assert!(effect.affects_layout, "{property}");
            assert_eq!(effect.layout_depends_on, Some(condition), "{property}");
        }
        for property in ["width", "unknown-future-prop", "zoom"] {
            assert_eq!(classify(property).layout_depends_on, None, "{property}");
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
            "scroll-timeline",
            "scroll-timeline-name",
            "scroll-timeline-axis",
            "will-change",
        ] {
            let effect = classify(property);
            assert!(
                !effect.degrades(),
                "{property} should not degrade paint or layout"
            );
        }
        let clip_path = classify("clip-path");
        assert!(
            clip_path.affects_paint && !clip_path.affects_layout && clip_path.degrades(),
            "clip-path is paint-only in the spec-derived effects table"
        );
        let filter = classify("filter");
        assert!(
            filter.affects_paint && !filter.affects_layout && filter.degrades(),
            "filter is paint-only after layout in Filter Effects 1 §2"
        );
        for property in ["mix-blend-mode", "unknown-future-prop"] {
            let effect = classify(property);
            assert!(
                effect.affects_paint && effect.affects_layout && effect.degrades(),
                "{property} must default conservatively to degrading paint and layout"
            );
        }
    }

    #[test]
    fn paint_only_properties_keep_degrading_without_affecting_layout() {
        for property in [
            "outline-color",
            "text-overflow",
            "clip",
            "fill",
            "text-decoration-skip-ink",
            "text-underline-position",
            "text-decoration-color",
            "background-blend-mode",
            "mask",
            "mask-image",
            "mask-composite",
            "mask-mode",
            "mask-repeat",
            "mask-origin",
            "mask-clip",
            "mask-position",
            "mask-size",
            "-webkit-mask",
            "-webkit-mask-clip",
            "-webkit-mask-composite",
            "-webkit-mask-image",
            "-webkit-mask-origin",
            "-webkit-mask-position",
            "-webkit-mask-position-x",
            "-webkit-mask-position-y",
            "-webkit-mask-repeat",
            "-webkit-mask-size",
        ] {
            let effect = classify(property);
            assert!(effect.affects_paint && !effect.affects_layout, "{property}");
            assert!(
                effect.degrades() && !effect.contains_positioned,
                "{property}"
            );
        }
        assert!(classify("will-change").contains_positioned);
        assert!(!classify("cursor").contains_positioned);
        assert!(classify("filter").contains_positioned);
    }
}
