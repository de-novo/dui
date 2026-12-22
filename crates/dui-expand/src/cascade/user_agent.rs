//! User-agent rules: the properties they set and their important declarations.

use super::contribution::{contribution, shorthand_covers};
use super::element_tree::ElementTree;
use super::evidence::{CandidateRuleIds, Decision, Tri};
use super::logical_competitors::logical_competitors;
use super::property_names::{model_property_for_css_property, style_css_property};
use super::rule_lookup::{rule_by_id, rule_index_by_id};
use super::rule_state::rule_state;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn user_agent_properties() -> &'static [(sm::StyleProperty, String)] {
    static PROPERTIES: std::sync::OnceLock<Vec<(sm::StyleProperty, String)>> =
        std::sync::OnceLock::new();
    PROPERTIES.get_or_init(|| {
        let mut out = BTreeSet::new();
        for rule in &dui_css::ua::html_user_agent_cascade().model.rules {
            for declaration in &rule.declarations {
                for longhand in declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                {
                    if let Some(property) = model_property_for_css_property(&longhand.css_property)
                        && let Some(css_property) = style_css_property(property)
                    {
                        out.insert((property, css_property.to_owned()));
                    }
                }
            }
        }
        out.into_iter().collect()
    })
}

thread_local! {
    static UA_IMPORTANT_CACHE: RefCell<BTreeMap<String, bool>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn user_agent_has_important_candidate_uncached(css_property: &str) -> bool {
    dui_css::ua::html_user_agent_cascade()
        .model
        .rules
        .iter()
        .any(|rule| {
            rule.important
                && rule.declarations.iter().any(|declaration| {
                    declaration
                        .longhands
                        .iter()
                        .any(|longhand| longhand.css_property == css_property)
                        || shorthand_covers(&declaration.css_property, css_property)
                })
        })
}

pub(super) fn user_agent_has_important_candidate(css_property: &str) -> bool {
    if let Some(cached) = UA_IMPORTANT_CACHE.with(|cache| cache.borrow().get(css_property).copied())
    {
        return cached;
    }
    let value = user_agent_has_important_candidate_uncached(css_property);
    UA_IMPORTANT_CACHE.with(|cache| {
        cache.borrow_mut().insert(css_property.to_owned(), value);
    });
    value
}

pub(super) fn winner_is_important(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: &Decision,
) -> bool {
    match decision {
        Decision::Winner { rule_id, .. } => {
            rule_by_id(table, table_id, rule_id).is_some_and(|rule| rule.important)
        }
        Decision::Absent | Decision::Unresolved { .. } => false,
    }
}

pub(super) fn winner_is_user_agent_important(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    decision: &Decision,
) -> bool {
    winner_is_important(table, table_id, decision)
        && matches!(
            decision,
            Decision::Winner { from, .. } if from.syntax == sm::StyleSyntax::UserAgent
        )
}

/// Whether a rule-table `!important` declaration that can outrank an element-attached
/// declaration remains applicable or uncertain. Inline normal declarations lose to every
/// important rule; inline important declarations lose only to user-agent important rules
/// (CSS Cascade 5 §6.1, element-attached styles).
#[allow(clippy::too_many_arguments)]
pub(super) fn important_element_attached_challenger(
    table: &sm::BuiltCssCascade,
    candidate_rule_ids: &CandidateRuleIds,
    css_property: &str,
    inline_important: bool,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> bool {
    let mut properties = BTreeSet::from([css_property.to_owned()]);
    if let Some(competitors) = logical_competitors(css_property) {
        properties.extend(competitors.iter().cloned());
    }
    for rule_id in candidate_rule_ids.iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            continue;
        };
        let rule = &table.rules[rule_index];
        if !rule.important {
            continue;
        }
        let user_agent = rule
            .declarations
            .first()
            .is_some_and(|declaration| declaration.from.syntax == sm::StyleSyntax::UserAgent);
        if inline_important && !user_agent {
            continue;
        }
        if contribution(rule, &properties, Some(css_property)).is_none() {
            continue;
        }
        let (state, _) = rule_state(
            rule,
            rule_index,
            table,
            tree,
            element,
            viewport,
            color_scheme,
        );
        if state != Tri::No {
            return true;
        }
    }
    false
}
