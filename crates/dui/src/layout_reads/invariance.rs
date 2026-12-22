//! Layout-equivalence invariance evidence for live `IntersectionObserver` snapshots (#1203).
//!
//! A live intersection snapshot can be reused after a DOM mutation only when the
//! mutation is proven not to change the outer geometry of any unaffected target:
//! - non-empty-to-non-empty text mutations strictly inside a proven fixed
//!   `contain: content` box (`contained_subtrees`) cannot change the box's outer
//!   border box or any box outside it;
//! - non-presentational attribute or `class` mutations whose names/tokens appear in
//!   no layout-affecting rule in a complete compiled CSS cascade cannot change layout
//!   boxes; if they appear only in subtree-scoped visual rules (transforms,
//!   transform-only animations, or containing-block-forming paint properties without
//!   sibling combinators or `:has()`), they invalidate only the mutated element's own
//!   subtree and leave unrelated targets valid.
//!
//! Any incomplete cascade, parse error, `attr()` reference, custom property, layout
//! property, or unrepresented selector feature stays conservative so the worker falls
//! back to fresh snapshots or explicit unknowns.

use std::collections::BTreeSet;

use dui_core::source_model as sm;
use serde_json::{Value, json};

use super::animation::{self, KeyframeClass};

#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd, Ord)]
enum RuleEffect {
    PaintOnly,
    SubtreeVisual,
    Layout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectorReach {
    Subtree,
    Global,
}

/// Proof metadata attached to a live rectangle reply for `IntersectionObserver` reuse.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SnapshotInvariance {
    pub(crate) contained_subtrees: BTreeSet<String>,
    pub(crate) attributes_complete: bool,
    pub(crate) animation_preserves_layout: bool,
    pub(crate) layout_attributes: BTreeSet<String>,
    pub(crate) subtree_visual_attributes: BTreeSet<String>,
    pub(crate) layout_classes: BTreeSet<String>,
    pub(crate) subtree_visual_classes: BTreeSet<String>,
}

impl SnapshotInvariance {
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "containedSubtrees": self.contained_subtrees,
            "attributesComplete": self.attributes_complete,
            "animationPreservesLayout": self.animation_preserves_layout,
            "layoutAttributes": self.layout_attributes,
            "subtreeVisualAttributes": self.subtree_visual_attributes,
            "layoutClasses": self.layout_classes,
            "subtreeVisualClasses": self.subtree_visual_classes,
        })
    }

    fn record_attribute(&mut self, name: String, effect: RuleEffect, reach: SelectorReach) {
        match (effect, reach) {
            (RuleEffect::PaintOnly, _) => {}
            (RuleEffect::Layout, _) | (RuleEffect::SubtreeVisual, SelectorReach::Global) => {
                self.subtree_visual_attributes.remove(&name);
                self.layout_attributes.insert(name);
            }
            (RuleEffect::SubtreeVisual, SelectorReach::Subtree) => {
                if !self.layout_attributes.contains(&name) {
                    self.subtree_visual_attributes.insert(name);
                }
            }
        }
    }

    fn record_class(&mut self, name: String, effect: RuleEffect, reach: SelectorReach) {
        match (effect, reach) {
            (RuleEffect::PaintOnly, _) => {}
            (RuleEffect::Layout, _) | (RuleEffect::SubtreeVisual, SelectorReach::Global) => {
                self.subtree_visual_classes.remove(&name);
                self.layout_classes.insert(name);
            }
            (RuleEffect::SubtreeVisual, SelectorReach::Subtree) => {
                if !self.layout_classes.contains(&name) {
                    self.subtree_visual_classes.insert(name);
                }
            }
        }
    }
}

pub(crate) fn build_invariance<'a>(
    contained_subtrees: BTreeSet<String>,
    cascade: Option<&sm::BuiltCssCascade>,
    empty_cascade_complete: bool,
    elements: impl Iterator<Item = &'a sm::Element>,
) -> SnapshotInvariance {
    let mut inv = SnapshotInvariance {
        contained_subtrees,
        attributes_complete: false,
        ..SnapshotInvariance::default()
    };
    let animation_bound = match cascade {
        Some(table) => {
            if !table.unknown_sheets.is_empty() {
                return inv;
            }
            inv.attributes_complete = true;
            let bound = cascade_animation_bound(table);
            for rule in &table.rules {
                if rule.selector_ast.parse_error
                    || rule.match_limits.iter().any(|limit| {
                        matches!(limit.as_str(), "selector-parse-error" | "css-parse-error")
                    })
                {
                    inv.attributes_complete = false;
                    return inv;
                }
                let effect = classify_rule_declarations(rule, bound);
                for decl in &rule.declarations {
                    if effect != RuleEffect::PaintOnly
                        && !scan_attr_functions(&decl.from.text, effect, &mut inv)
                    {
                        inv.attributes_complete = false;
                        return inv;
                    }
                    for lh in decl
                        .longhands
                        .iter()
                        .chain(decl.omitted_longhand_resets.iter())
                    {
                        if !collect_style_value_attr_refs(&lh.value, effect, &mut inv) {
                            inv.attributes_complete = false;
                            return inv;
                        }
                    }
                }
                if effect == RuleEffect::PaintOnly {
                    continue;
                }
                if !walk_selector(&rule.selector_ast, effect, false, &mut inv) {
                    inv.attributes_complete = false;
                    return inv;
                }
            }
            bound
        }
        None if empty_cascade_complete => {
            inv.attributes_complete = true;
            RuleEffect::PaintOnly
        }
        None => return inv,
    };
    inv.animation_preserves_layout = animation_bound != RuleEffect::Layout;
    // Inline styles on elements can also reference `attr(...)`.
    for element in elements {
        for decl in &element.style {
            if !collect_style_value_attr_refs(&decl.value, RuleEffect::Layout, &mut inv) {
                inv.attributes_complete = false;
                return inv;
            }
        }
        for decl in &element.unmodeled_style {
            let prop_effect = classify_property(&decl.css_property, animation_bound);
            if prop_effect != RuleEffect::PaintOnly
                && !scan_attr_functions(&decl.text, prop_effect, &mut inv)
            {
                inv.attributes_complete = false;
                return inv;
            }
        }
    }
    inv
}

fn cascade_animation_bound(table: &sm::BuiltCssCascade) -> RuleEffect {
    let mut effect = RuleEffect::PaintOnly;
    for frames in &table.keyframes {
        if frames.properties_unknown {
            return RuleEffect::Layout;
        }
        for prop in &frames.properties {
            let next = match animation::keyframe_property_class(prop) {
                KeyframeClass::Paint => RuleEffect::PaintOnly,
                KeyframeClass::Transform => RuleEffect::SubtreeVisual,
                KeyframeClass::Layout => RuleEffect::Layout,
            };
            effect = effect.max(next);
        }
    }
    effect
}

fn classify_rule_declarations(rule: &sm::BuiltCssRule, animation_bound: RuleEffect) -> RuleEffect {
    let mut effect = RuleEffect::PaintOnly;
    for decl in &rule.declarations {
        if decl.longhands.is_empty() && decl.omitted_longhand_resets.is_empty() {
            effect = effect.max(classify_property(&decl.css_property, animation_bound));
        } else {
            for lh in decl
                .longhands
                .iter()
                .chain(decl.omitted_longhand_resets.iter())
            {
                effect = effect.max(classify_property(&lh.css_property, animation_bound));
            }
            // If the shorthand itself is `--*` or `all` or an animation property, include it.
            if decl.css_property == "all"
                || decl.css_property.starts_with("--")
                || animation::is_animation_property(&decl.css_property)
            {
                effect = effect.max(classify_property(&decl.css_property, animation_bound));
            }
        }
        if effect == RuleEffect::Layout {
            break;
        }
    }
    effect
}

fn classify_property(property: &str, animation_bound: RuleEffect) -> RuleEffect {
    if property == "all" || property.starts_with("--") {
        return RuleEffect::Layout;
    }
    if animation::is_animation_property(property) {
        return animation_bound;
    }
    let effect = dui_css::property_effects::classify(property);
    if effect.affects_layout {
        RuleEffect::Layout
    } else if effect.transform_family || effect.contains_positioned {
        RuleEffect::SubtreeVisual
    } else {
        RuleEffect::PaintOnly
    }
}

fn walk_selector(
    ast: &sm::CssSelectorAst,
    effect: RuleEffect,
    force_global: bool,
    inv: &mut SnapshotInvariance,
) -> bool {
    if ast.parse_error {
        return false;
    }
    for (index, compound) in ast.compounds.iter().enumerate() {
        let has_sibling_right = ast.combinators.get(index..).is_some_and(|combinators| {
            combinators.iter().any(|combinator| {
                matches!(
                    combinator,
                    sm::CssCombinator::AdjacentSibling | sm::CssCombinator::GeneralSibling
                )
            })
        });
        let reach = if force_global || has_sibling_right {
            SelectorReach::Global
        } else {
            SelectorReach::Subtree
        };
        for attr in &compound.attributes {
            inv.record_attribute(attr.name.to_ascii_lowercase(), effect, reach);
        }
        for class in &compound.classes {
            inv.record_class(class.clone(), effect, reach);
        }
        for pseudo in &compound.pseudo_classes {
            let name = pseudo.name.to_ascii_lowercase();
            let is_relational = matches!(name.as_str(), "has" | "nth-child" | "nth-last-child");
            if !pseudo.selectors.is_empty() {
                let nested_global = force_global || has_sibling_right || is_relational;
                for sub in &pseudo.selectors {
                    if !walk_selector(sub, effect, nested_global, inv) {
                        return false;
                    }
                }
            } else if let Some(arg) = pseudo.argument.as_deref() {
                // Reject unparsed selector-list functional pseudo-classes conservatively.
                if matches!(
                    name.as_str(),
                    "has" | "is" | "where" | "not" | "matches" | "-webkit-any" | "-moz-any"
                ) {
                    return false;
                }
                if matches!(name.as_str(), "nth-child" | "nth-last-child")
                    && arg.to_ascii_lowercase().contains(" of ")
                {
                    return false;
                }
            }
        }
    }
    true
}

fn collect_style_value_attr_refs(
    value: &sm::StyleValue,
    effect: RuleEffect,
    inv: &mut SnapshotInvariance,
) -> bool {
    if effect == RuleEffect::PaintOnly {
        return true;
    }
    match value {
        sm::StyleValue::Unresolved {
            text, refinement, ..
        } => {
            if !scan_attr_functions(text, effect, inv) {
                return false;
            }
            if let Some(inner) = refinement {
                return collect_style_value_attr_refs(inner, effect, inv);
            }
            true
        }
        sm::StyleValue::Token {
            resolved: Some(inner),
            ..
        } => collect_style_value_attr_refs(inner, effect, inv),
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Token { resolved: None, .. } => true,
    }
}

fn scan_attr_functions(text: &str, effect: RuleEffect, inv: &mut SnapshotInvariance) -> bool {
    if text.contains('\\') {
        return false;
    }
    let bytes = text.as_bytes();
    let lower = text.to_ascii_lowercase();
    let mut cursor = 0;
    while let Some(offset) = lower[cursor..].find("attr(") {
        let start = cursor + offset;
        let preceded_by_ident = start > 0 && is_css_ident_byte(bytes[start - 1]);
        cursor = start + 5;
        if preceded_by_ident {
            continue;
        }
        let rest = &text[cursor..];
        let trimmed = rest.trim_start();
        let name_len = trimmed
            .bytes()
            .take_while(|&b| is_css_ident_byte(b))
            .count();
        if name_len == 0
            || !trimmed[name_len..]
                .starts_with(|c: char| c.is_ascii_whitespace() || matches!(c, ')' | ','))
        {
            return false;
        }
        let name = trimmed[..name_len].to_ascii_lowercase();
        inv.record_attribute(name, effect, SelectorReach::Global);
    }
    true
}

fn is_css_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cascade_from_css(css: &str) -> sm::BuiltCssCascade {
        let sheet = dui_css::StylesheetFile::parse("test.css", css.to_owned()).expect("parse css");
        dui_css::cascade::parse_file(&sheet).model
    }

    #[test]
    fn classifies_paint_subtree_visual_and_layout_attributes_and_classes() {
        let cascade = cascade_from_css(
            r#"
            @keyframes fadeInUp {
                0% { opacity: 0; transform: translateY(2rem); }
                100% { opacity: 1; transform: translateY(0); }
            }
            [data-theme="dark"] .card { color: white; background-color: black; }
            .intersect-fade { animation: fadeInUp 700ms ease both; }
            [no-intersect] { animation: none; opacity: 0; }
            .flipped { transform: translateY(20px); }
            [data-shift="on"] ~ .target { margin-top: 240px; }
            [data-flip] ~ .later { transform: translateY(40px); }
            .wrap:has([data-open]) .item { transform: scale(0.9); }
            [style] .shifted { margin-top: 240px; }
            .tall { height: 200px; }
            "#,
        );
        let inv = build_invariance(
            BTreeSet::from(["/html[1]/body[1]/main[1]/section[1]".to_owned()]),
            Some(&cascade),
            false,
            std::iter::empty(),
        );
        assert!(inv.attributes_complete);
        assert!(
            !inv.layout_attributes.contains("data-theme")
                && !inv.subtree_visual_attributes.contains("data-theme")
        );
        assert!(inv.subtree_visual_attributes.contains("no-intersect"));
        assert!(!inv.layout_attributes.contains("no-intersect"));
        assert!(inv.subtree_visual_classes.contains("intersect-fade"));
        assert!(inv.subtree_visual_classes.contains("flipped"));
        assert!(inv.animation_preserves_layout);
        assert!(inv.layout_attributes.contains("style"));
        assert!(inv.layout_attributes.contains("data-shift"));
        assert!(inv.layout_attributes.contains("data-flip"));
        assert!(inv.layout_attributes.contains("data-open"));
        assert!(inv.layout_classes.contains("tall"));
        assert!(inv.layout_classes.contains("target"));
        assert!(inv.subtree_visual_classes.contains("later"));
        assert!(!inv.layout_classes.contains("later"));
    }

    #[test]
    fn layout_animating_keyframes_promotes_animation_rules_to_layout() {
        let cascade = cascade_from_css(
            r#"
            @keyframes grow {
                from { height: 40px; }
                to { height: 120px; }
            }
            [no-intersect] { animation: none; }
            "#,
        );
        let inv = build_invariance(BTreeSet::new(), Some(&cascade), false, std::iter::empty());
        assert!(inv.attributes_complete);
        assert!(!inv.animation_preserves_layout);
        assert!(inv.layout_attributes.contains("no-intersect"));
    }

    #[test]
    fn attr_function_in_content_marks_referenced_attribute_as_layout() {
        let cascade = cascade_from_css(r#".badge::before { content: attr(data-count); }"#);
        let inv = build_invariance(BTreeSet::new(), Some(&cascade), false, std::iter::empty());
        assert!(inv.attributes_complete);
        assert!(inv.layout_attributes.contains("data-count"));
    }

    #[test]
    fn unknown_sheets_mark_attributes_incomplete() {
        let mut cascade = cascade_from_css(".card { color: red; }");
        cascade.unknown_sheets.push(sm::BuiltCssUnknownSheet {
            position: 0,
            href: Some("https://example.invalid/missing.css".into()),
            reason: "unreadable".into(),
            when: vec![],
        });
        let inv = build_invariance(BTreeSet::new(), Some(&cascade), false, std::iter::empty());
        assert!(!inv.attributes_complete);
    }

    #[test]
    fn custom_property_rules_mark_selector_tokens_as_layout() {
        let cascade = cascade_from_css("[data-density] { --gap: 24px; }");
        let inv = build_invariance(BTreeSet::new(), Some(&cascade), false, std::iter::empty());
        assert!(inv.attributes_complete);
        assert!(inv.layout_attributes.contains("data-density"));
    }
}
