//! `initial`, `inherit`, `unset`, `revert` and `revert-layer` before a value is mapped to the
//! model.

use super::cache::uniform_shorthand_parts;
use super::contribution::contribution;
use super::decide_simple::decide_simple_with_rollback;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{CascadeRollback, Decision};
use super::precedence::{cascade_layer_order_position, rule_is_user_agent};
use super::property_names::style_css_property;
use super::rule_lookup::rule_by_id;
use super::substitution::resolve_custom_properties;
use super::value_text::css_wide_keyword_name;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) fn initial_model_value(
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
) -> Option<sm::StyleValue> {
    if property == sm::StyleProperty::FontSize {
        return Some(sm::StyleValue::Length {
            value: viewport
                .map(|viewport| viewport.initial_font_size)
                .unwrap_or(16.0),
            unit: sm::LengthUnit::Px,
        });
    }
    let css_property = style_css_property(property)?;
    spec_initial_css_value(css_property, "initial").ok()
}

pub(super) fn unresolved_css_wide_decision(reason: String, from: sm::StyleSource) -> Decision {
    Decision::Unresolved {
        reason: reason.clone(),
        reasons: vec![reason],
        winner_from: Some(from),
    }
}

pub(crate) fn css_initial_value(
    css_property: &str,
    keyword: &str,
) -> Result<sm::StyleValue, String> {
    let Some(initial) = dui_css::property_values::initial_value_text(css_property) else {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the spec initial value for `{css_property}`, but the property-values table does not record one"
        ));
    };
    if initial.eq_ignore_ascii_case("see individual properties")
        || initial.eq_ignore_ascii_case("not defined for shorthand properties")
    {
        return Err(format!(
            "CSS-wide keyword {keyword} requires the exact longhand of `{css_property}` because the shorthand initial value is `{initial}`"
        ));
    }
    let lower = initial.to_ascii_lowercase();
    if lower.contains("depends on user agent") || lower.contains("implementation-dependent") {
        return Err(format!(
            "CSS-wide keyword {keyword} resolves to `{initial}` for `{css_property}`, which is user-agent-dependent and not locally proven"
        ));
    }
    let value = dui_css::cascade::typed_value(css_property, initial);
    if css_wide_keyword_name(&value).is_some() {
        return Err(format!(
            "CSS-wide keyword {keyword} has a recursive CSS-wide initial value `{initial}` for `{css_property}`"
        ));
    }
    Ok(match value {
        sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } => {
            // A bare identifier in a property grammar is always that property's keyword.
            // When the extraction-time parser only accepts a narrower keyword subset, the
            // spec initial is still the keyword itself; the union-model vocabulary gate
            // downstream decides whether the model can express it and names the value
            // class precisely when it cannot. A parser that already proved a partial
            // refinement keeps that evidence instead of degrading it to either form.
            if css_ident(initial) && refinement.is_none() {
                sm::StyleValue::Keyword { value: lower }
            } else if refinement.is_some() {
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement,
                }
            } else {
                sm::StyleValue::Unresolved {
                    text,
                    reason: format!(
                        "CSS-wide keyword {keyword} resolves to the spec initial value `{initial}` for `{css_property}`; that initial value requires property-specific decomposition"
                    ),
                    refinement: None,
                }
            }
        }
        value => value,
    })
}

/// CSS Values 4 §4.1 identifier shape, restricted to the ASCII subset used by
/// property-grammar keywords in the spec property-values table.
fn css_ident(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_' || first == '-')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn spec_initial_css_value(css_property: &str, keyword: &str) -> Result<sm::StyleValue, String> {
    if let Some(parts) = uniform_shorthand_parts(css_property) {
        let mut values = Vec::new();
        for part in parts.iter() {
            values.push(css_initial_value(part, keyword)?);
        }
        let Some(first) = values.first().cloned() else {
            return Err(format!(
                "CSS-wide keyword {keyword} requires at least one longhand for `{css_property}`"
            ));
        };
        if values.iter().any(|value| *value != first) {
            return Err(format!(
                "CSS-wide keyword {keyword} requires one uniform initial value for `{css_property}`, but its longhand initial values differ"
            ));
        }
        return Ok(first);
    }
    css_initial_value(css_property, keyword)
}

pub(super) fn css_initial_decision(
    css_property: &str,
    keyword: &str,
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    match css_initial_value(css_property, keyword) {
        Ok(value) => Decision::Winner {
            value,
            from: from.clone(),
            rule_id: rule_id.to_owned(),
            declaration_css_property: declaration_css_property.to_owned(),
        },
        Err(reason) => unresolved_css_wide_decision(reason, from.clone()),
    }
}

fn css_property_inherited(css_property: &str) -> Result<bool, String> {
    dui_css::property_values::inherited(css_property).ok_or_else(|| {
        format!(
            "CSS-wide keyword resolution requires the spec inheritance fact for `{css_property}`, but the property-values table does not prove one"
        )
    })
}

pub(super) fn explicit_inherit_decision(
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    Decision::Winner {
        value: sm::StyleValue::Keyword {
            value: "inherit".into(),
        },
        from: from.clone(),
        rule_id: rule_id.to_owned(),
        declaration_css_property: declaration_css_property.to_owned(),
    }
}

fn defaulted_css_wide_decision(
    css_property: &str,
    keyword: &str,
    parent_exists: bool,
    from: &sm::StyleSource,
    rule_id: &str,
    declaration_css_property: &str,
) -> Decision {
    match css_property_inherited(css_property) {
        Ok(true) if parent_exists => {
            explicit_inherit_decision(from, rule_id, declaration_css_property)
        }
        Ok(_) => css_initial_decision(
            css_property,
            keyword,
            from,
            rule_id,
            declaration_css_property,
        ),
        Err(reason) => unresolved_css_wide_decision(reason, from.clone()),
    }
}

struct WinningCascadeOrigin {
    user_agent: bool,
    presentational: bool,
    layer_position: i64,
}

fn winning_cascade_origin(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    rule_id: &str,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Result<WinningCascadeOrigin, String> {
    let table_rule = rule_by_id(table, tree.table_identity, rule_id);
    let presentation_rule = tree.element(element).presentation_rule.as_deref();
    let (rule, presentational) = match (table_rule, presentation_rule) {
        (Some(rule), _) => (rule, false),
        (None, Some(rule)) if rule.id == rule_id => (rule, true),
        _ => {
            return Err(format!(
                "rollback winner rule {rule_id} is missing from the cascade table"
            ));
        }
    };
    if contribution(rule, css_properties, shorthand_alias).is_none() {
        return Err(format!(
            "rollback winner rule {rule_id} no longer contributes the cascaded longhand"
        ));
    }
    let layer_position = if presentational {
        0
    } else {
        cascade_layer_order_position(table, rule.layer.as_deref()).ok_or_else(|| {
            format!(
                "rollback winner rule {rule_id} uses a cascade layer that is not defined in the built-CSS table"
            )
        })?
    };
    Ok(WinningCascadeOrigin {
        user_agent: rule_is_user_agent(rule),
        presentational,
        layer_position,
    })
}

fn rollback_candidate_layers_provable(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    candidate_rule_ids: &[String],
    extra_rule_ids: Option<&BTreeSet<String>>,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
) -> Result<(), String> {
    let candidates = candidate_rule_ids
        .iter()
        .map(String::as_str)
        .chain(extra_rule_ids.into_iter().flatten().map(String::as_str))
        .collect::<BTreeSet<_>>();
    for rule_id in candidates {
        let Some(rule) = rule_by_id(table, tree.table_identity, rule_id) else {
            continue;
        };
        if contribution(rule, css_properties, shorthand_alias).is_none() {
            continue;
        }
        if let Some(layer) = rule.layer.as_deref()
            && cascade_layer_order_position(table, Some(layer)).is_none()
        {
            return Err(format!(
                "rollback cannot compare candidate rule {rule_id} because its cascade layer `{layer}` is not defined in the built-CSS table"
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn resolve_css_wide_keyword_before_mapping(
    decision: Decision,
    property: sm::StyleProperty,
    css_property: &str,
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    candidate_rule_ids: &[String],
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    depth: u8,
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
    let Some(keyword) = css_wide_keyword_name(&value) else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    let parent_exists = tree.element(element).parent.is_some();
    match keyword {
        "initial" => {
            return css_initial_decision(
                css_property,
                keyword,
                &from,
                &rule_id,
                &declaration_css_property,
            );
        }
        "inherit" => {
            return if parent_exists {
                explicit_inherit_decision(&from, &rule_id, &declaration_css_property)
            } else {
                css_initial_decision(
                    css_property,
                    keyword,
                    &from,
                    &rule_id,
                    &declaration_css_property,
                )
            };
        }
        "unset" => {
            return match css_property_inherited(css_property) {
                Ok(true) if parent_exists => {
                    explicit_inherit_decision(&from, &rule_id, &declaration_css_property)
                }
                Ok(_) => css_initial_decision(
                    css_property,
                    keyword,
                    &from,
                    &rule_id,
                    &declaration_css_property,
                ),
                Err(reason) => unresolved_css_wide_decision(reason, from),
            };
        }
        _ => {}
    }
    if depth >= 32 {
        let reason = format!(
            "CSS-wide keyword {keyword} requires rollback beyond the proven cascade-depth limit for `{css_property}`"
        );
        return unresolved_css_wide_decision(reason, from);
    }
    let origin = match winning_cascade_origin(
        table,
        tree,
        element,
        &rule_id,
        css_properties,
        shorthand_alias,
    ) {
        Ok(origin) => origin,
        Err(reason) => return unresolved_css_wide_decision(reason, from),
    };
    if keyword == "revert" && origin.user_agent {
        // There is no earlier origin below the user-agent level in this model, so
        // reverting a user-agent declaration is exactly `unset` (CSS Cascade 5 §7.3.1).
        return defaulted_css_wide_decision(
            css_property,
            keyword,
            parent_exists,
            &from,
            &rule_id,
            &declaration_css_property,
        );
    }
    if keyword == "revert-layer" && origin.presentational {
        let reason = format!(
            "CSS-wide keyword revert-layer in a presentational hint for `{css_property}` has no cascade-layer position to roll back"
        );
        return unresolved_css_wide_decision(reason, from);
    }
    if let Err(reason) = rollback_candidate_layers_provable(
        table,
        tree,
        candidate_rule_ids,
        extra_rule_ids,
        css_properties,
        shorthand_alias,
    ) {
        return unresolved_css_wide_decision(reason, from);
    }
    let rollback = if keyword == "revert" {
        CascadeRollback::AuthorOrigin
    } else {
        CascadeRollback::Layer {
            user_agent: origin.user_agent,
            position: origin.layer_position,
        }
    };
    let rolled_back = decide_simple_with_rollback(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        rollback,
    );
    match rolled_back {
        Decision::Winner { .. } => {
            let rolled_back = resolve_custom_properties(
                rolled_back,
                property,
                css_properties,
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
            );
            resolve_css_wide_keyword_before_mapping(
                rolled_back,
                property,
                css_property,
                css_properties,
                shorthand_alias,
                candidate_rule_ids,
                extra_rule_ids,
                candidate_cache_key,
                table,
                tree,
                element,
                viewport,
                color_scheme,
                depth + 1,
            )
        }
        Decision::Absent => defaulted_css_wide_decision(
            css_property,
            keyword,
            parent_exists,
            &from,
            &rule_id,
            &declaration_css_property,
        ),
        Decision::Unresolved {
            reason,
            reasons,
            winner_from: _,
        } => {
            let primary = format!(
                "CSS-wide keyword {keyword} cannot be resolved because the rolled-back cascade value for `{css_property}` is undecidable: {reason}"
            );
            let mut all = vec![primary.clone()];
            all.extend(reasons);
            Decision::Unresolved {
                reason: primary,
                reasons: all,
                winner_from: Some(from),
            }
        }
    }
}
