//! Proves the writing mode and direction of an element.

use super::cache::WRITING_PROOF_CACHE;
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{Decision, InheritedKeyword, SelectorDirectionality, Tri, WritingProof};
use super::identity::rule_selector_identity;
use super::rule_lookup::{exact_rule_ids, rule_index_by_id, singleton};
use super::user_agent::{winner_is_important, winner_is_user_agent_important};
use crate::cascade::selectors::language::html_directionality;
use crate::cascade::selectors::matching::match_complex;
use crate::cascade::{directionality, writing_mode};
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// The `direction` the HTML user-agent rule gives an element that has a `dir`
/// attribute, is a `bdi`, or is a telephone input (HTML §15.3.6), or `None` when no such
/// rule applies and the element inherits its parent's computed `direction`.
pub(super) fn attribute_direction(
    tree: &ElementTree,
    element: usize,
    strict: bool,
) -> Option<InheritedKeyword> {
    let record = tree.element(element);
    // Chrome 158 applies the rule only to a `dir` in a valid state: an element with
    // `dir="foo"` inside a `direction: rtl` parent computes rtl, its inherited value.
    let applies = record.unknown_attrs.contains("dir")
        || record
            .attrs
            .get("dir")
            .is_some_and(|dir| matches!(dir.to_ascii_lowercase().as_str(), "ltr" | "rtl" | "auto"))
        || record.tag == "bdi"
        || (record.tag == "input"
            && record
                .attrs
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("tel")));
    if !applies {
        return None;
    }
    Some(match html_directionality(tree, element, strict) {
        SelectorDirectionality::Ltr => InheritedKeyword::Value("ltr".into()),
        SelectorDirectionality::Rtl => InheritedKeyword::Value("rtl".into()),
        SelectorDirectionality::Unknown => InheritedKeyword::Unknown,
    })
}

fn unmodeled_inherited_property_may_apply(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    css_property: &str,
) -> bool {
    for rule_id in exact_rule_ids(table, tree.table_identity, css_property).iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            return true;
        };
        let rule = &table.rules[rule_index];
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        if match_complex(
            &rule.selector_ast,
            rule_selector_identity(tree.table_identity, rule_index),
            tree,
            element,
            0,
        ) != Tri::No
        {
            return true;
        }
    }
    false
}

/// The computed value of `direction` or `writing-mode` for one element: its inline
/// declaration, the author and user-agent cascade, the HTML `dir` rule for `direction`,
/// and otherwise its parent's value (both are inherited; CSS Writing Modes 4 §2.1, §3.1).
#[allow(clippy::too_many_arguments)]
fn computed_axis_keyword(
    table: &sm::BuiltCssCascade,
    rule_ids: BTreeSet<String>,
    tree: &ElementTree,
    element: usize,
    property: &str,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    strict: bool,
) -> InheritedKeyword {
    // The browser's rules for `direction` only read the `dir` attribute, which
    // `attribute_direction` does too, also where the attribute is not completely known.
    let ids: Vec<_> = (rule_ids.into_iter())
        .filter(|id| property != "direction" || !id.starts_with("ua-"))
        .collect();
    let properties = singleton(property);
    let mut current = element;
    for _ in 0..tree.elements.len() {
        let record = tree.element(current);
        // The strict container variant distrusts open attribute evidence, possible
        // inline writing overrides and inherited unmodeled aliases (see
        // `inherited_keyword_container_proof`).
        let inline = if property == "direction" {
            &record.inline_direction
        } else {
            &record.inline_writing_mode
        };
        if strict
            && (record.attrs_open
                || (record.inline_axis_possible && *inline == directionality::InlineAxis::Absent)
                || (property == "writing-mode"
                    && unmodeled_inherited_property_may_apply(
                        table,
                        tree,
                        current,
                        "-webkit-writing-mode",
                    )))
        {
            return InheritedKeyword::Unknown;
        }
        let decision = decide_simple(
            ElementCascadeCtx {
                table,
                tree,
                element: current,
                viewport,
                color_scheme,
            },
            &ids,
            &properties,
            None,
            None,
            None,
        );
        let keyword = match inline {
            directionality::InlineAxis::Unknown => return InheritedKeyword::Unknown,
            directionality::InlineAxis::Value { keyword, important } => {
                // CSS Cascade 5 §6.1: an inline declaration outranks every normal
                // author rule; an important rule outranks a normal inline one.
                match &decision {
                    Decision::Winner { .. }
                        if winner_is_important(table, tree.table_identity, &decision)
                            && (!important
                                || winner_is_user_agent_important(
                                    table,
                                    tree.table_identity,
                                    &decision,
                                )) =>
                    {
                        None
                    }
                    Decision::Unresolved { .. } => return InheritedKeyword::Unknown,
                    Decision::Absent | Decision::Winner { .. } => Some(keyword.clone()),
                }
            }
            directionality::InlineAxis::Absent => None,
        };
        let keyword = match keyword {
            Some(keyword) => Some(keyword),
            None => match decision {
                Decision::Absent => None,
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } => Some(value),
                Decision::Winner { .. } | Decision::Unresolved { .. } => {
                    return InheritedKeyword::Unknown;
                }
            },
        };
        match keyword.as_deref() {
            Some("inherit" | "unset") => {}
            Some("initial") => return InheritedKeyword::Initial,
            Some("revert" | "revert-layer") => return InheritedKeyword::Unknown,
            Some(_) => return InheritedKeyword::Value(keyword.unwrap_or_default()),
            None => {
                if property == "direction"
                    && let Some(direction) = attribute_direction(tree, current, strict)
                {
                    return direction;
                }
            }
        }
        let Some(parent) = tree.element(current).parent else {
            return InheritedKeyword::Initial;
        };
        current = parent;
    }
    // A cycle cannot supply an inherited value.
    InheritedKeyword::Unknown
}

fn writing_proof_uncached(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    strict: bool,
) -> WritingProof {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let resolve = |rule_ids, property| {
        computed_axis_keyword(
            table,
            rule_ids,
            tree,
            element,
            property,
            viewport,
            color_scheme,
            strict,
        )
    };
    let flow = match resolve(writing_mode_rule_ids, "writing-mode") {
        InheritedKeyword::Initial => writing_mode::Flow::HorizontalTb,
        InheritedKeyword::Value(value) => match writing_mode::Flow::from_keyword(&value) {
            Some(flow) => flow,
            None => return WritingProof::Unknown,
        },
        InheritedKeyword::Unknown => return WritingProof::Unknown,
    };
    let rtl = match resolve(direction_rule_ids, "direction") {
        InheritedKeyword::Initial => false,
        InheritedKeyword::Value(value) if value == "ltr" => false,
        InheritedKeyword::Value(value) if value == "rtl" => true,
        InheritedKeyword::Value(_) | InheritedKeyword::Unknown => return WritingProof::Unknown,
    };
    WritingProof::Proven(writing_mode::WritingMode { flow, rtl })
}

pub(super) fn writing_proof(
    ctx: ElementCascadeCtx<'_>,
    direction_rule_ids: BTreeSet<String>,
    writing_mode_rule_ids: BTreeSet<String>,
    strict: bool,
) -> WritingProof {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let key = (tree.evaluation_scope, tree.table_identity, element, strict);
    if let Some(cached) = WRITING_PROOF_CACHE.with(|cache| cache.borrow().get(&key).copied()) {
        return cached;
    }
    let proof = writing_proof_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        direction_rule_ids,
        writing_mode_rule_ids,
        strict,
    );
    WRITING_PROOF_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, proof);
    });
    proof
}
