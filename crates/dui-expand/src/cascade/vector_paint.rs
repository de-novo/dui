//! `currentcolor` in vector paints and gradient stop colours.

use super::animation_override::css_animation_may_override;
use super::candidates::Candidates;
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::Decision;
use super::presentation::svg_presentation_attribute_name;
use super::rule_lookup::singleton_cached;
use super::unmodeled::unmodeled_candidate_rule_ids;
use crate::cascade::inherit::font_state::InheritedContext;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// SVG 2 fill and stroke, and simple color styles, accept `currentcolor`, whose computed value is the keyword
/// itself: inheritance passes it down unchanged, and its used value is the element's
/// own computed color (CSS Color 4 §4.2). The cascade decision cannot know that color
/// — it may be inherited or element-attached rather than a rule-table winner — so the
/// keyword resolves here, where the inheritance pass has finalized the element's color.
/// An unproven color keeps the paint unresolved instead of painting a guessed black.
pub(super) fn resolve_vector_paint_current_color(
    element: &mut sm::Element,
    context: &InheritedContext,
) {
    let is_paint_keyword = |declaration: &sm::StyleDeclaration| {
        (matches!(
            declaration.property,
            sm::StyleProperty::FillPaint | sm::StyleProperty::StrokePaint
        ) || declaration
            .property
            .simple()
            .is_some_and(|style| matches!(style.value, sm::SimpleValue::Color(_))))
            && declaration.when.is_none()
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("currentcolor"))
    };
    if !element.style.iter().any(is_paint_keyword) {
        return;
    }
    let color = context
        .get(&sm::StyleProperty::Color)
        .map(|(value, _)| value.clone());
    for declaration in &mut element.style {
        if !is_paint_keyword(declaration) {
            continue;
        }
        declaration.value = match &color {
            Some(value @ sm::StyleValue::Color { .. }) => {
                if matches!(
                    declaration.property,
                    sm::StyleProperty::FillPaint | sm::StyleProperty::StrokePaint
                ) {
                    declaration.provenance = Some(sm::StyleDeclarationProvenance::CurrentColor);
                }
                value.clone()
            }
            _ => sm::StyleValue::Unresolved {
                text: "currentcolor".into(),
                reason: "currentcolor depends on an unproven user-agent or inherited color".into(),
                refinement: None,
            },
        };
    }
}

/// Resolve only the SVG presentation attribute itself, after selector matching
/// has captured its source spelling. A competing or undecided declaration must
/// never turn the losing attribute into evidence for a computed stop color.
pub(super) fn resolve_stop_color(
    element: &mut sm::Element,
    ctx: ElementCascadeCtx<'_>,
    settled: bool,
) {
    let record = ctx.tree.element(ctx.element);
    if !record.namespace.is_svg()
        || record.tag != "stop"
        || record.opaque_component
        || !element.prop_sources.is_empty()
        || element.props.contains_key("style")
        || element
            .props
            .contains_key("data-dui-execution-inline-style")
        || !element.unmodeled_style.is_empty()
        || !element.unresolved_style.is_empty()
    {
        return;
    }
    let mut attrs = element
        .props
        .iter_mut()
        .filter(|(name, _)| svg_presentation_attribute_name(name) == Some("stop-color"));
    let Some((
        _,
        sm::Expr::Literal {
            value: serde_json::Value::String(raw),
        },
    )) = attrs.next()
    else {
        return;
    };
    if attrs.next().is_some() || !raw.to_ascii_lowercase().contains("var(") {
        return;
    }
    let rules = unmodeled_candidate_rule_ids(ctx.table, ctx.tree.table_identity, "stop-color");
    let decision = ctx.decide_simple(Candidates::interned(
        &rules,
        &singleton_cached("stop-color"),
    ));
    if !matches!(decision, Decision::Winner { rule_id, .. } if rule_id == "svg:presentation-attributes")
        || css_animation_may_override(ctx, settled, "stop-color")
    {
        return;
    }
    if let Substitution::Value { text, .. } = substitute_vars(raw, ctx, &mut BTreeSet::new(), 0)
        && let Some(sm::StyleValue::Color { value, css: None }) = dui_css::value::color(&text)
    {
        *raw = value;
    }
}
