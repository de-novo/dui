//! The `::marker` declarations that win on one list item.

use crate::cascade::contribution::{Contribution, Rank, contribution};
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::evidence::Tri;
use crate::cascade::generated_tags::pseudo_owner_rule;
use crate::cascade::precedence::rank;
use crate::cascade::rule_state::rule_state_uncached;
use crate::cascade::subject_index::subject_mismatch;
use dui_core::source_model as sm;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub(super) struct MarkerWinner {
    pub(super) value: sm::StyleValue,
    pub(super) priority: Rank,
}

#[derive(Default)]
pub(super) struct MarkerOverrides {
    pub(super) values: BTreeMap<String, MarkerWinner>,
    pub(super) unsupported: BTreeMap<String, MarkerWinner>,
    pub(super) uncertain: Vec<String>,
}

const FONT_PROPERTIES: [&str; 9] = [
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "white-space",
    "text-transform",
    "font-variant-numeric",
];

const UNSUPPORTED_GEOMETRY_PROPERTIES: [&str; 30] = [
    "font-feature-settings",
    "font-kerning",
    "font-language-override",
    "font-optical-sizing",
    "font-palette",
    "font-stretch",
    "font-synthesis",
    "font-synthesis-position",
    "font-synthesis-small-caps",
    "font-synthesis-style",
    "font-synthesis-weight",
    "font-size-adjust",
    "font-variant",
    "font-variant-alternates",
    "font-variant-caps",
    "font-variant-east-asian",
    "font-variant-emoji",
    "font-variant-ligatures",
    "font-variant-position",
    "font-variation-settings",
    "font-width",
    "text-combine-upright",
    "unicode-bidi",
    "direction",
    "word-spacing",
    "tab-size",
    "word-break",
    "overflow-wrap",
    "line-break",
    "hyphens",
];

/// CSS Lists 3 §3.1.1 also applies animation and transition properties to the
/// marker box. `font` is included because the local shorthand expansion omits
/// its reset-only subproperties (notably font-variant-numeric), so even a
/// syntactically simple shorthand is not proven marker evidence here.
fn dynamic_unsupported_geometry_property(property: &str) -> bool {
    property == "font"
        || property == "animation"
        || property.starts_with("animation-")
        || property == "transition"
        || property.starts_with("transition-")
}

fn unsupported_geometry_property(property: &str) -> bool {
    UNSUPPORTED_GEOMETRY_PROPERTIES.contains(&property)
        || dynamic_unsupported_geometry_property(property)
}

fn rule_has_marker_tail(rule: &sm::BuiltCssRule) -> bool {
    rule.selector_ast
        .compounds
        .last()
        .and_then(|subject| subject.pseudo_classes.last())
        .is_some_and(|pseudo| pseudo.name == "marker")
}

fn rule_touches_properties(rule: &sm::BuiltCssRule, properties: &BTreeSet<String>) -> bool {
    rule.declarations.iter().any(|declaration| {
        properties.contains(declaration.css_property.as_str())
            || declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
                .any(|longhand| properties.contains(longhand.css_property.as_str()))
    })
}

/// `font` is the one relevant shorthand whose successful local expansion has
/// no shorthand-named longhand. Keep a cascade participant for it anyway: its
/// reset-only font subproperties affect the marker even when the expanded
/// font-size and font-family values are individually proven.
fn shorthand_marker_contribution<'a>(
    rule: &'a sm::BuiltCssRule,
    property: &str,
) -> Option<Contribution<'a>> {
    if property != "font" {
        return None;
    }
    let (declaration_index, declaration) = rule
        .declarations
        .iter()
        .enumerate()
        .rev()
        .find(|(_, declaration)| declaration.css_property == property)?;
    Some(Contribution {
        value: Cow::Owned(sm::StyleValue::Unresolved {
            text: declaration.from.text.clone(),
            reason: "font shorthand reset-only marker subproperties are not modeled".into(),
            refinement: None,
        }),
        from: &declaration.from,
        declaration_css_property: declaration.css_property.as_str(),
        declaration_index,
        important: declaration.important,
    })
}

pub(super) fn collect_marker_overrides(ctx: ElementCascadeCtx<'_>) -> MarkerOverrides {
    let mut out = MarkerOverrides::default();
    let mut properties = BTreeSet::from(["content".to_owned(), "color".to_owned()]);
    properties.extend(
        FONT_PROPERTIES
            .iter()
            .map(|property| (*property).to_owned()),
    );
    properties.extend(
        UNSUPPORTED_GEOMETRY_PROPERTIES
            .iter()
            .map(|property| (*property).to_owned()),
    );
    // Animation and transition longhand families are open-ended across CSS
    // levels. Add exactly the family members present in this sheet so their
    // declarations participate in normal cascade ordering instead of using a
    // textual global guard.
    for rule in ctx
        .table
        .rules
        .iter()
        .filter(|rule| rule_has_marker_tail(rule))
    {
        for declaration in &rule.declarations {
            for property in std::iter::once(&declaration.css_property)
                .chain(
                    declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .map(|longhand| &longhand.css_property),
                )
                .map(String::as_str)
            {
                if unsupported_geometry_property(property) {
                    properties.insert(property.to_owned());
                }
            }
        }
    }
    for (rule_index, rule) in ctx.table.rules.iter().enumerate() {
        if !rule_touches_properties(rule, &properties) || !rule_has_marker_tail(rule) {
            continue;
        }
        let Some((slot, owner)) = pseudo_owner_rule(rule) else {
            out.uncertain.push(
                "a ::marker rule whose originating selector is unproven may affect marker geometry"
                    .to_owned(),
            );
            continue;
        };
        if slot != 2 || subject_mismatch(&rule.selector_ast, ctx.tree, ctx.element, 0) {
            continue;
        }
        let state = rule_state_uncached(&owner, ctx.table.rules.len() + rule_index, ctx).0;
        if state == Tri::No {
            continue;
        }
        if state == Tri::Maybe {
            out.uncertain.push(
                "a ::marker rule whose match is unproven may affect marker geometry".to_owned(),
            );
            continue;
        }
        for property in properties.iter().map(String::as_str) {
            let set = BTreeSet::from([property.to_owned()]);
            let Some(candidate) = contribution(rule, &set, None)
                .or_else(|| shorthand_marker_contribution(rule, property))
            else {
                continue;
            };
            let priority = rank(ctx.table, rule, &candidate);
            let winner = MarkerWinner {
                value: candidate.value.clone().into_owned(),
                priority,
            };
            let target = if property == "content"
                || property == "color"
                || FONT_PROPERTIES.contains(&property)
            {
                &mut out.values
            } else {
                &mut out.unsupported
            };
            let replace = target
                .get(property)
                .is_none_or(|old| priority > old.priority);
            if replace {
                target.insert(property.to_owned(), winner);
            }
        }
    }
    out
}

pub(super) fn css_wide_keyword(value: &sm::StyleValue) -> Option<&str> {
    let sm::StyleValue::Keyword { value } = value else {
        return None;
    };
    match value.to_ascii_lowercase().as_str() {
        "inherit" | "initial" | "revert" | "revert-layer" | "unset" => Some(value.as_str()),
        _ => None,
    }
}
