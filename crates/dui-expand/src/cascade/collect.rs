//! Decides every modeled property of an element.

use super::css_wide::{resolve_css_wide_keyword_before_mapping, unresolved_css_wide_decision};
use super::decide::{decide_declaration, union_model_rejection_reason};
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{Decision, Tri};
use super::line_widths::{border_width_keyword_value, outline_width_keyword_value};
use super::media::style_condition_state;
use super::presentation::presentation_properties;
use super::report::{BuiltCssCascadeRowReport, CASCADE_REASON, CascadeDecisionItem};
use super::rule_lookup::{inferred_candidate_rule_ids, inferred_reference, singleton};
use super::transform::{initial_grid_template_none_decision, initial_transform_none_decision};
use super::user_agent::{
    important_element_attached_challenger, user_agent_has_important_candidate,
    user_agent_properties, winner_is_important,
};
use super::value_text::css_wide_keyword_name;
use crate::cascade::settled_animation;
use crate::options::Viewport;
use dui_core::source_model as sm;
use dui_core::source_model::accepts_style_value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct CollectDecisionsCtx<'a> {
    pub(super) table: &'a sm::BuiltCssCascade,
    pub(super) completion_properties: &'a BTreeSet<sm::StyleProperty>,
    pub(super) direction_rule_ids: BTreeSet<String>,
    pub(super) writing_mode_rule_ids: BTreeSet<String>,
    pub(super) tree: &'a ElementTree,
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) decisions: &'a mut BTreeMap<String, Vec<CascadeDecisionItem>>,
    pub(super) rows: &'a mut Vec<BuiltCssCascadeRowReport>,
    pub(super) counts: &'a mut (u64, u64, u64),
    pub(super) residue: &'a mut BTreeMap<String, u64>,
    pub(super) settled_execution: bool,
}

pub(super) fn collect_decisions(node: &sm::Node, ctx: &mut CollectDecisionsCtx<'_>) {
    let CollectDecisionsCtx {
        table,
        completion_properties,
        direction_rule_ids,
        writing_mode_rule_ids,
        tree,
        viewport,
        color_scheme,
        decisions,
        rows,
        counts,
        residue,
        settled_execution,
    } = ctx;
    let (table, completion_properties, tree, viewport, color_scheme, settled_execution) = (
        *table,
        *completion_properties,
        *tree,
        *viewport,
        *color_scheme,
        *settled_execution,
    );
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        // Class-dependent extraction is hypothetical whenever the source class
        // expression is dynamic, including when execution-independent proof can
        // only enumerate part of the class set. Rechecking with tri-state evidence
        // either proves the same winner again or degrades the declaration to unknown;
        // it must not preserve a merely guessed concrete value.
        let dynamic_stylesheet = tree.element(element_index).dynamic_class;
        let element_presentation_properties = presentation_properties(tree.element(element_index));
        let mut node_decisions = Vec::new();
        for (style_index, declaration) in element.style.iter().enumerate() {
            let cascade_incomplete = matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == CASCADE_REASON);
            let value_incomplete = matches!(
                &declaration.value,
                sm::StyleValue::Unresolved { reason, .. }
                    if reason == "Cannot determine style value from built CSS"
                        || reason == "Unsupported CSS value"
                        || reason == "CSS custom property depends on the element cascade environment"
                        || reason == "Viewport width is unknown; media-dependent built CSS cannot be proven"
            ) && declaration.from.syntax == sm::StyleSyntax::Stylesheet;
            // A CSS-wide keyword is never a computed value, so extraction cannot
            // prove it final locally: it needs the cascade environment (inheritance,
            // origins, layers) before model mapping. Extraction either types it as
            // a pass-through keyword or as unresolved text inside a property-specific
            // parser; both forms re-enter the cascade decision here, generically.
            let css_wide_keyword_entry = declaration.from.syntax == sm::StyleSyntax::Stylesheet
                && css_wide_keyword_name(&declaration.value).is_some();
            let resolved_dynamic_stylesheet = dynamic_stylesheet
                && declaration.when.is_none()
                && declaration.from.syntax == sm::StyleSyntax::Stylesheet
                && !matches!(&declaration.value, sm::StyleValue::Unresolved { .. });
            let viewport_conditional_stylesheet = declaration.from.syntax
                == sm::StyleSyntax::Stylesheet
                && declaration.when.as_ref().is_some_and(|condition| {
                    condition.interaction.is_none()
                        && condition.expr.is_none()
                        && condition.equals.is_none()
                        && (condition.min_width.is_some() || condition.max_width.is_some())
                });
            let (reference, inferred_rule_ids) = if cascade_incomplete {
                let Some(reference) = &declaration.cascade else {
                    continue;
                };
                let rule_ids = inferred_candidate_rule_ids(
                    table,
                    tree.table_identity,
                    &reference.css_property,
                );
                (
                    reference.clone(),
                    (!rule_ids.is_empty()).then_some(rule_ids),
                )
            } else if value_incomplete
                || css_wide_keyword_entry
                || resolved_dynamic_stylesheet
                || viewport_conditional_stylesheet
            {
                let Some((reference, css_property)) = inferred_reference(declaration.property)
                else {
                    continue;
                };
                let rule_ids =
                    inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
                if rule_ids.is_empty()
                    && declaration.property != sm::StyleProperty::Transform
                    && !element_presentation_properties.contains(&declaration.property)
                    && !css_wide_keyword_entry
                {
                    continue;
                }
                (reference, Some(rule_ids))
            } else {
                continue;
            };
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                declaration.property,
                &reference,
                inferred_rule_ids.clone(),
                settled_execution,
            );
            // An element-attached explicit-inherit entry is itself declaration evidence.
            // When no cascade rule corroborates a winner for this element, the keyword
            // still stands as written and the inheritance passes resolve it against the
            // parent context; dropping it would erase the evidence. A corroborating rule
            // winner always takes priority, which is what corrects an extraction-time
            // guess between competing rules. The fallback is limited to `inherit`: every
            // other keyword can resolve to an absence-mapping value (for example the
            // transform initial `none`), where the absent decision is the correct end.
            let decision = if css_wide_keyword_entry
                && css_wide_keyword_name(&declaration.value) == Some("inherit")
                && matches!(decision, Decision::Absent)
            {
                let keyword_winner = Decision::Winner {
                    value: declaration.value.clone(),
                    from: declaration.from.clone(),
                    rule_id: String::new(),
                    declaration_css_property: reference.css_property.clone(),
                };
                let properties = singleton(&reference.css_property);
                let candidate_ids = inferred_rule_ids.as_deref().map_or(&[][..], |ids| &ids[..]);
                let cache_key = inferred_rule_ids.as_ref().map(|ids| ids.identity);
                let resolved = resolve_css_wide_keyword_before_mapping(
                    keyword_winner,
                    declaration.property,
                    &reference.css_property,
                    &properties,
                    None,
                    candidate_ids,
                    None,
                    cache_key,
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    0,
                );
                // The fallback bypasses the shared decision pipeline, so apply its two
                // terminal obligations here: a `none` initial value for a transform is
                // absence, and a winner outside the union model vocabulary stays
                // unresolved with the precise value class rather than entering the model.
                let resolved = initial_transform_none_decision(resolved);
                let resolved = initial_grid_template_none_decision(resolved, declaration.property);
                if let Decision::Winner { value, from, .. } = &resolved {
                    let explicit_inherit = matches!(
                        value,
                        sm::StyleValue::Keyword { value } if value.eq_ignore_ascii_case("inherit")
                    );
                    if !explicit_inherit
                        && !accepts_style_value(declaration.property, value)
                        && !border_width_keyword_value(declaration.property, value)
                        && !outline_width_keyword_value(declaration.property, value)
                    {
                        let reason = union_model_rejection_reason(
                            declaration.property,
                            &reference.css_property,
                            value,
                        );
                        unresolved_css_wide_decision(reason, from.clone())
                    } else {
                        resolved
                    }
                } else {
                    resolved
                }
            } else {
                decision
            };

            let (outcome, rule_id, reasons) = match &decision {
                Decision::Winner { rule_id, .. } => {
                    counts.0 += 1;
                    ("winner".to_owned(), Some(rule_id.clone()), Vec::new())
                }
                Decision::Absent => {
                    counts.1 += 1;
                    ("absent".to_owned(), None, Vec::new())
                }
                Decision::Unresolved {
                    reason, reasons, ..
                } => {
                    counts.2 += 1;
                    *residue.entry(reason.clone()).or_insert(0) += 1;
                    ("unresolved".to_owned(), None, reasons.clone())
                }
            };
            rows.push(BuiltCssCascadeRowReport {
                node_id: element.id.clone(),
                property: declaration.property,
                css_property: reference.css_property.clone(),
                outcome,
                rule_id,
                reasons,
                incompleteness: reference.incompleteness.clone(),
            });
            node_decisions.push((
                style_index,
                declaration.property,
                reference.css_property.clone(),
                decision,
            ));
        }
        // The cascade applies to every element, not only to declarations extraction
        // happened to attach locally. Complete absent properties from the shared rule
        // table. Only proven winners are added: uncertainty remains absent rather
        // than manufacturing a value or hiding inheritance and initial values.
        for property in completion_properties.iter().copied() {
            if node_decisions
                .iter()
                .any(|(_, existing, ..)| *existing == property)
            {
                continue;
            }
            if element.style.iter().any(|declaration| {
                declaration.property == property
                    && style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                        != Tri::No
            }) {
                continue;
            }
            let Some((reference, css_property)) = inferred_reference(property) else {
                continue;
            };
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, &css_property);
            // Transform and clip shapes compose several independent CSS properties
            // (translate/rotate/scale, clip-path/clip): the reference property alone
            // cannot prove that no contributing rule exists.
            if rule_ids.is_empty()
                && property != sm::StyleProperty::Transform
                && property != sm::StyleProperty::ClipShape
                && !element_presentation_properties.contains(&property)
                && !(settled_execution && settled_animation::may_supply(table, &css_property))
            {
                continue;
            }
            // A losing rule must not populate the alternate grid form
            // when the inline value wins. Keep possible important rivals.
            if css_property == "grid-template-columns"
                && let Some(inline) = element.style.iter().rev().find(|d| {
                    matches!(
                        d.property,
                        sm::StyleProperty::GridTemplateColumns
                            | sm::StyleProperty::GridColumnMinimum
                    ) && d.from.syntax == sm::StyleSyntax::Inline
                })
                && inline.when.is_none()
                && inline.property != property
                && dui_css::properties::grid_column_projection(&inline.value)
                    == Some(inline.property)
                && !important_element_attached_challenger(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: element_index,
                        viewport,
                        color_scheme,
                    },
                    &rule_ids,
                    &css_property,
                    inline.important == Some(true),
                )
            {
                continue;
            }
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                property,
                &reference,
                Some(rule_ids.clone()),
                settled_execution,
            );
            match &decision {
                Decision::Winner { rule_id, .. } => {
                    counts.0 += 1;
                    rows.push(BuiltCssCascadeRowReport {
                        node_id: element.id.clone(),
                        property,
                        css_property: reference.css_property.clone(),
                        outcome: "winner".to_owned(),
                        rule_id: Some(rule_id.clone()),
                        reasons: Vec::new(),
                        incompleteness: reference.incompleteness.clone(),
                    });
                    node_decisions.push((
                        usize::MAX,
                        property,
                        reference.css_property.clone(),
                        decision,
                    ));
                }
                Decision::Unresolved {
                    reason, reasons, ..
                } => {
                    let inferred_constituent_limit = matches!(
                        reason.as_str(),
                        "constituent longhands do not all have proven cascade values"
                            | "constituent longhands resolve to different values"
                    );
                    if !inferred_constituent_limit {
                        counts.2 += 1;
                        *residue.entry(reason.clone()).or_insert(0) += 1;
                        rows.push(BuiltCssCascadeRowReport {
                            node_id: element.id.clone(),
                            property,
                            css_property: reference.css_property.clone(),
                            outcome: "unresolved".to_owned(),
                            rule_id: None,
                            reasons: reasons.clone(),
                            incompleteness: reference.incompleteness.clone(),
                        });
                        node_decisions.push((
                            usize::MAX,
                            property,
                            reference.css_property.clone(),
                            decision,
                        ));
                    }
                }
                Decision::Absent => {}
            }
        }
        if !node_decisions.is_empty() {
            decisions.insert(element.id.clone(), node_decisions);
        }
    }
    for child in node.children() {
        collect_decisions(child, ctx);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_user_agent_decisions(
    node: &sm::Node,
    table: &sm::BuiltCssCascade,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    decisions: &mut BTreeMap<String, Vec<CascadeDecisionItem>>,
    rows: &mut Vec<BuiltCssCascadeRowReport>,
    counts: &mut (u64, u64, u64),
    settled_execution: bool,
) {
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let node_decisions = decisions.entry(element.id.clone()).or_default();
        for &(property, ref css_property) in user_agent_properties() {
            let has_possible = element
                .style
                .iter()
                .enumerate()
                .any(|(index, declaration)| {
                    if declaration.property != property
                        || style_condition_state(declaration.when.as_ref(), viewport, color_scheme)
                            == Tri::No
                    {
                        return false;
                    }
                    !node_decisions
                        .iter()
                        .any(|(decision_index, _, _, decision)| {
                            *decision_index == index && matches!(decision, Decision::Absent)
                        })
                });
            let important_can_beat_existing =
                has_possible && user_agent_has_important_candidate(css_property);
            if has_possible && !important_can_beat_existing {
                continue;
            }
            let rule_ids = inferred_candidate_rule_ids(table, tree.table_identity, css_property);
            if rule_ids.is_empty() {
                continue;
            }
            let Some((reference, _)) = inferred_reference(property) else {
                continue;
            };
            let decision = decide_declaration(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                direction_rule_ids.clone(),
                writing_mode_rule_ids.clone(),
                property,
                &reference,
                Some(rule_ids),
                settled_execution,
            );
            if has_possible && !winner_is_important(table, tree.table_identity, &decision) {
                continue;
            }
            if let Decision::Winner { rule_id, from, .. } = &decision
                && from.syntax == sm::StyleSyntax::UserAgent
            {
                counts.0 += 1;
                rows.push(BuiltCssCascadeRowReport {
                    node_id: element.id.clone(),
                    property,
                    css_property: reference.css_property.clone(),
                    outcome: "winner".to_owned(),
                    rule_id: Some(rule_id.clone()),
                    reasons: Vec::new(),
                    incompleteness: reference.incompleteness.clone(),
                });
                node_decisions.push((
                    usize::MAX,
                    property,
                    reference.css_property.clone(),
                    decision,
                ));
            }
        }
    }
    for child in node.children() {
        collect_user_agent_decisions(
            child,
            table,
            direction_rule_ids.clone(),
            writing_mode_rule_ids.clone(),
            tree,
            viewport,
            color_scheme,
            decisions,
            rows,
            counts,
            settled_execution,
        );
    }
}
