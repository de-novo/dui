//! Declarations that set a property under another name: shorthands, prefixed axes and shared
//! declarations.

use super::cache::CANDIDATE_RULE_IDS_CACHE;
use super::corner_radius;
use super::evidence::{CandidateRuleIds, Decision};
use super::identity::intern_candidate_rule_ids;
use super::property_names::model_properties_for_css_property;
use super::shadow::declaration_value_without_importance;
use super::substituted_value::evaluate_shorthand_components;
use super::value_text::style_value_css_text;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Chrome's prefixed per-axis longhands of `transform-origin` and `border-spacing`.
fn prefixed_axis_longhand(css_property: &str) -> bool {
    matches!(
        css_property,
        "-webkit-transform-origin-x"
            | "-webkit-transform-origin-y"
            | "-webkit-transform-origin-z"
            | "-webkit-border-horizontal-spacing"
            | "-webkit-border-vertical-spacing"
    )
}

pub(super) fn project_shared_css_declaration(
    decision: Decision,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> Decision {
    let Decision::Winner {
        value,
        from,
        rule_id,
        declaration_css_property,
    } = decision
    else {
        return decision;
    };
    if prefixed_axis_longhand(&declaration_css_property) {
        // The other axis keeps the value of an earlier declaration, which one shared
        // decision does not carry (see `writing_independent_competitors`).
        let reason = format!(
            "the winning `{declaration_css_property}` sets one axis of a value the model keeps as one declaration for every axis"
        );
        return Decision::Unresolved {
            reasons: vec![reason.clone()],
            reason,
            winner_from: Some(from),
        };
    }
    if matches!(
        property,
        sm::StyleProperty::GridTemplateColumns | sm::StyleProperty::GridColumnMinimum
    ) && let Some(projection) = dui_css::properties::grid_column_projection(&value)
        && projection != property
    {
        return Decision::Absent;
    }
    if let Some(radius) = corner_radius::project(property, &value, viewport) {
        return radius.map_or(Decision::Absent, |value| Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        });
    }
    let shared = model_properties_for_css_property(&declaration_css_property);
    if shared.len() < 2 || !shared.contains(&property) {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let Some(raw) = style_value_css_text(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let raw = declaration_value_without_importance(&raw).trim().to_owned();
    let evaluated = evaluate_shorthand_components(&raw, viewport);
    let projected =
        dui_css::value::shorthand(&declaration_css_property, &evaluated).and_then(|parts| {
            parts
                .into_iter()
                .find(|(part, _)| *part == property)
                .map(|(_, value)| value)
        });
    Decision::Winner {
        value: projected.unwrap_or(value),
        from,
        rule_id,
        declaration_css_property,
    }
}

pub(super) fn base_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    candidate_set_id: &str,
) -> Option<Rc<CandidateRuleIds>> {
    let key = (table_id, format!("candidate-set:{candidate_set_id}"));
    if let Some(cached) = CANDIDATE_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(cached);
    }
    let set = table
        .candidate_sets
        .iter()
        .find(|set| set.id == candidate_set_id)?;
    let ids: Vec<String> = set
        .rule_ids
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    CANDIDATE_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    Some(ids)
}
