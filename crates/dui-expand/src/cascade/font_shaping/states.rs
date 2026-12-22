//! The cascaded state of every property that feeds font shaping.

use super::evidence::{FONT_SHAPING_INPUT_PROPERTIES, FontInlineEvidence};
use crate::cascade::animation_override::css_animation_may_override;
use crate::cascade::cache::INFERRED_RULE_IDS_CACHE;
use crate::cascade::contribution::contribution;
use crate::cascade::custom_properties::{Substitution, substitute_vars};
use crate::cascade::decide_simple::decide_simple;
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{CandidateRuleIds, Decision, Tri};
use crate::cascade::identity::intern_candidate_rule_ids;
use crate::cascade::inherit::initial::inherited_initial_source;
use crate::cascade::media::style_condition_state;
use crate::cascade::rule_lookup::singleton;
use crate::cascade::shadow::declaration_value_without_importance;
use crate::cascade::substituted_value::css_token_stream_empty;
use crate::cascade::user_agent::{
    important_element_attached_challenger, winner_is_important, winner_is_user_agent_important,
};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(in crate::cascade) enum FontInputState {
    Value {
        value: sm::StyleValue,
        from: sm::StyleSource,
    },
    Unresolved {
        reason: String,
        from: Option<sm::StyleSource>,
    },
}

#[derive(Clone, Debug)]
enum FontInputLocal {
    Absent,
    Inherit,
    Initial,
    Value {
        value: sm::StyleValue,
        from: sm::StyleSource,
    },
    Unresolved {
        reason: String,
        from: Option<sm::StyleSource>,
    },
}

fn initial_font_input_states(tree: &ElementTree) -> BTreeMap<&'static str, FontInputState> {
    let mut out = BTreeMap::new();
    for css_property in FONT_SHAPING_INPUT_PROPERTIES {
        let initial = dui_css::property_values::initial_value_text(css_property)
            .unwrap_or("normal")
            .to_owned();
        let value = dui_css::declaration(css_property, &initial)
            .map(|(_, value)| value)
            .unwrap_or(sm::StyleValue::Unresolved {
                text: initial.clone(),
                reason: format!("Cannot parse the CSS initial value for {css_property}"),
                refinement: None,
            });
        out.insert(
            css_property,
            FontInputState::Value {
                value,
                from: inherited_initial_source(css_property, tree),
            },
        );
    }
    out
}

fn font_input_css_wide(value: &sm::StyleValue) -> Option<&str> {
    let sm::StyleValue::Keyword { value } = value else {
        return None;
    };
    matches!(
        value.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    )
    .then_some(value.as_str())
}

fn font_input_local_from_decision(css_property: &str, decision: Decision) -> FontInputLocal {
    match decision {
        Decision::Absent => FontInputLocal::Absent,
        Decision::Unresolved {
            reason,
            winner_from,
            ..
        } => FontInputLocal::Unresolved {
            reason: format!("{css_property} could not be resolved for font shaping: {reason}"),
            from: winner_from,
        },
        Decision::Winner { value, from, .. } => {
            if let Some(keyword) = font_input_css_wide(&value) {
                return match keyword {
                    "inherit" | "unset" => FontInputLocal::Inherit,
                    "initial" => FontInputLocal::Initial,
                    _ => FontInputLocal::Unresolved {
                        reason: format!(
                            "{css_property} uses a rollback keyword, which font shaping resolution does not prove"
                        ),
                        from: Some(from),
                    },
                };
            }
            if let sm::StyleValue::Unresolved { reason, .. } = &value {
                return FontInputLocal::Unresolved {
                    reason: format!(
                        "{css_property} could not be resolved for font shaping: {reason}"
                    ),
                    from: Some(from),
                };
            }
            FontInputLocal::Value { value, from }
        }
    }
}

fn font_input_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("font-input:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let properties = singleton(css_property);
    let ids = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .filter(|rule| contribution(rule, &properties, None).is_some())
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    ids
}

fn parse_font_input_value(css_property: &str, raw: &str) -> sm::StyleValue {
    dui_css::declaration(css_property, raw)
        .map(|(_, value)| value)
        .unwrap_or(sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: format!("Unsupported {css_property} value"),
            refinement: None,
        })
}

fn all_font_input_value(raw: &str) -> sm::StyleValue {
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    ) {
        sm::StyleValue::Keyword { value: lower }
    } else {
        sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: "Unsupported all shorthand value for font shaping".into(),
            refinement: None,
        }
    }
}

fn expanded_font_input_value(
    declaration_property: &str,
    css_property: &str,
    raw: &str,
    from: &sm::StyleSource,
) -> sm::StyleValue {
    if declaration_property == "all" {
        return all_font_input_value(raw);
    }
    if declaration_property == css_property {
        return parse_font_input_value(css_property, raw);
    }
    let expanded = dui_css::expand_declaration(declaration_property, raw, false, from.clone());
    expanded
        .longhands
        .iter()
        .chain(expanded.omitted_longhand_resets.iter())
        .find(|longhand| longhand.css_property == css_property)
        .map(|longhand| longhand.value.clone())
        .unwrap_or(sm::StyleValue::Unresolved {
            text: raw.into(),
            reason: format!(
                "Cannot decompose {declaration_property} for the font shaping input {css_property}"
            ),
            refinement: None,
        })
}

fn resolve_font_input_custom_properties(
    decision: Decision,
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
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
    let sm::StyleValue::Unresolved { text, reason, .. } = &value else {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    };
    if !text.to_ascii_lowercase().contains("var(") {
        return Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        };
    }
    let pending_shorthand =
        reason == "CSS custom property substitution is required before shorthand decomposition";
    let substitution = substitute_vars(
        text,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut BTreeSet::new(),
        0,
    );
    match substitution {
        Substitution::Invalid => Decision::Absent,
        Substitution::Unknown => Decision::Winner {
            value,
            from,
            rule_id,
            declaration_css_property,
        },
        Substitution::Value { text, .. } => {
            let text = declaration_value_without_importance(&text).to_owned();
            if css_token_stream_empty(&text) {
                return Decision::Absent;
            }
            let typed = if pending_shorthand || declaration_css_property != css_property {
                expanded_font_input_value(&declaration_css_property, css_property, &text, &from)
            } else {
                parse_font_input_value(css_property, &text)
            };
            Decision::Winner {
                value: typed,
                from,
                rule_id,
                declaration_css_property,
            }
        }
    }
}

#[derive(Clone, Debug)]
struct FontInlineContribution {
    pub(in crate::cascade) value: sm::StyleValue,
    pub(in crate::cascade) important: bool,
    pub(in crate::cascade) order: usize,
    declaration_property: String,
    invalid_reason: Option<String>,
    pub(in crate::cascade) from: sm::StyleSource,
}

fn font_inline_contributions(
    evidence: &FontInlineEvidence,
    css_property: &str,
) -> Vec<FontInlineContribution> {
    let mut out = Vec::new();
    for declaration in &evidence.declarations {
        // CSS Fonts 4 §6.11: `font-variant` sets its own longhands and resets nothing else.
        let writes = declaration.css_property == css_property
            || matches!(declaration.css_property.as_str(), "all" | "font")
            || (declaration.css_property == "font-variant"
                && css_property.starts_with("font-variant-"));
        if !writes {
            continue;
        }
        let value = expanded_font_input_value(
            &declaration.css_property,
            css_property,
            &declaration.raw_value,
            &declaration.from,
        );
        out.push(FontInlineContribution {
            value,
            important: declaration.important,
            order: declaration.order,
            declaration_property: declaration.css_property.clone(),
            invalid_reason: declaration.invalid_reason.clone(),
            from: declaration.from.clone(),
        });
    }
    out
}

fn resolve_inline_font_input_value(
    contribution: FontInlineContribution,
    css_property: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> FontInputLocal {
    let from = contribution.from.clone();
    if let Some(reason) = contribution.invalid_reason {
        return FontInputLocal::Unresolved {
            reason: format!("{css_property} element-attached value is invalid: {reason}"),
            from: Some(from),
        };
    }
    let mut value = contribution.value;
    if let sm::StyleValue::Unresolved { text, .. } = &value
        && text.contains("var(")
    {
        match substitute_vars(
            text,
            ElementCascadeCtx {
                table,
                tree,
                element,
                viewport,
                color_scheme,
            },
            &mut BTreeSet::new(),
            0,
        ) {
            Substitution::Invalid => return FontInputLocal::Inherit,
            Substitution::Unknown => {
                return FontInputLocal::Unresolved {
                    reason: format!(
                        "{css_property} element-attached value depends on an unresolved CSS custom property"
                    ),
                    from: Some(from),
                };
            }
            Substitution::Value { text, .. } => {
                let text = declaration_value_without_importance(&text);
                if css_token_stream_empty(text) {
                    return FontInputLocal::Inherit;
                }
                value = expanded_font_input_value(
                    &contribution.declaration_property,
                    css_property,
                    text,
                    &from,
                );
            }
        }
    }
    font_input_local_from_decision(
        css_property,
        Decision::Winner {
            value,
            from,
            rule_id: String::new(),
            declaration_css_property: contribution.declaration_property,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn font_input_stylesheet_decision(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> (Decision, Rc<CandidateRuleIds>) {
    let rule_ids = font_input_candidate_rule_ids(table, tree.table_identity, css_property);
    let properties = singleton(css_property);
    let decision = decide_simple(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &rule_ids,
        &properties,
        None,
        None,
        Some(rule_ids.identity),
    );
    let decision = resolve_font_input_custom_properties(
        decision,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    if [css_property, "font", "font-variant", "all"]
        .into_iter()
        .any(|animated| {
            css_animation_may_override(
                table,
                tree,
                element,
                viewport,
                color_scheme,
                settled_execution,
                animated,
            )
        })
    {
        let reason = format!(
            "{css_property} may be changed by CSS animation keyframe effects, which are not part of the font shaping proof"
        );
        return (
            Decision::Unresolved {
                reasons: vec![reason.clone()],
                reason,
                winner_from: None,
            },
            rule_ids,
        );
    }
    (decision, rule_ids)
}

#[allow(clippy::too_many_arguments)]
fn resolve_font_input_local(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    complete_web_input: bool,
    evidence: &FontInlineEvidence,
    css_property: &str,
) -> FontInputLocal {
    if !complete_web_input {
        return FontInputLocal::Unresolved {
            reason: format!(
                "{css_property} cannot be proven because web style input is incomplete"
            ),
            from: None,
        };
    }
    let (stylesheet, rule_ids) = font_input_stylesheet_decision(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        settled_execution,
        css_property,
    );
    if evidence.open {
        return FontInputLocal::Unresolved {
            reason: format!(
                "{css_property} cannot be proven because element-attached style evidence is open"
            ),
            from: evidence
                .declarations
                .first()
                .map(|declaration| declaration.from.clone()),
        };
    }
    let mut contributions = font_inline_contributions(evidence, css_property);
    contributions.sort_by_key(|contribution| (contribution.important, contribution.order));
    let Some(inline) = contributions.pop() else {
        return font_input_local_from_decision(css_property, stylesheet);
    };
    let inline_important = inline.important;
    let inline_local = resolve_inline_font_input_value(
        inline,
        css_property,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    let inline_wins = match &stylesheet {
        Decision::Absent => true,
        Decision::Winner { .. } => {
            !winner_is_important(table, tree.table_identity, &stylesheet)
                || (inline_important
                    && !winner_is_user_agent_important(table, tree.table_identity, &stylesheet))
        }
        Decision::Unresolved { .. } => !important_element_attached_challenger(
            table,
            &rule_ids,
            css_property,
            inline_important,
            tree,
            element,
            viewport,
            color_scheme,
        ),
    };
    if inline_wins {
        inline_local
    } else {
        font_input_local_from_decision(css_property, stylesheet)
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::cascade) fn compute_font_input_states(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    inline_evidence: &BTreeMap<usize, FontInlineEvidence>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    complete_web_input: bool,
) -> Vec<BTreeMap<&'static str, FontInputState>> {
    let initial = initial_font_input_states(tree);
    let empty_inline = FontInlineEvidence::default();
    // Pure synthetic document shell elements stand for surface outside the
    // extraction. Exactly like `inherited_context`, which drops an unproven shell
    // value instead of poisoning the subtree, an unresolved input decision on
    // them falls back to the inherited state; proven shell winners still apply.
    let real_indices: BTreeSet<usize> = tree.by_id.values().copied().collect();
    let mut states: Vec<BTreeMap<&'static str, FontInputState>> = Vec::new();
    for index in 0..tree.elements.len() {
        let inherited = tree
            .element(index)
            .parent
            .and_then(|parent| states.get(parent).cloned())
            .unwrap_or_else(|| initial.clone());
        let mut state = inherited;
        let evidence = inline_evidence.get(&index).unwrap_or(&empty_inline);
        let shell = !real_indices.contains(&index);
        for css_property in FONT_SHAPING_INPUT_PROPERTIES {
            let local = resolve_font_input_local(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                settled_execution,
                complete_web_input,
                evidence,
                css_property,
            );
            match local {
                FontInputLocal::Absent | FontInputLocal::Inherit => {}
                FontInputLocal::Initial => {
                    if let Some(initial) = initial.get(css_property) {
                        state.insert(css_property, initial.clone());
                    }
                }
                FontInputLocal::Value { value, from } => {
                    state.insert(css_property, FontInputState::Value { value, from });
                }
                FontInputLocal::Unresolved { reason, from } => {
                    if !shell {
                        state.insert(css_property, FontInputState::Unresolved { reason, from });
                    }
                }
            }
        }
        states.push(state);
    }
    states
}

pub(super) fn effective_style_declaration(
    element: &sm::Element,
    property: sm::StyleProperty,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Result<Option<&sm::StyleDeclaration>, String> {
    for declaration in element.style.iter().rev() {
        if declaration.property != property {
            continue;
        }
        match style_condition_state(declaration.when.as_ref(), viewport, color_scheme) {
            Tri::Yes => return Ok(Some(declaration)),
            Tri::Maybe => {
                return Err(format!(
                    "the computed {declaration:?} declaration is conditional on unresolved environment evidence"
                ));
            }
            Tri::No => {}
        }
    }
    Ok(None)
}
