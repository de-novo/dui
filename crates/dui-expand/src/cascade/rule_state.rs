//! Whether a whole rule applies to an element: selector, media, containers and browser support.

use super::cache::{ELEMENT_STATE_ROWS, RULE_STATE_CACHE};
use super::element_tree::ElementTree;
use super::evidence::{ClassEvidence, Tri};
use super::identity::rule_selector_identity;
use super::media::media_state;
use super::precedence::rule_is_user_agent;
use crate::cascade::container::condition::container_condition_state;
use crate::cascade::selectors::matching::match_complex;
use crate::cascade::selectors::state::focus_state;
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(super) fn class_only_subject(rule: &sm::BuiltCssRule) -> bool {
    let selector = &rule.selector_ast;
    !selector.parse_error
        && selector.combinators.is_empty()
        && rule.containers.is_empty()
        && matches!(selector.compounds.as_slice(), [c] if !c.classes.is_empty()
            && c.tag.is_none() && c.namespace.is_none() && !c.universal
            && c.ids.is_empty() && c.attributes.is_empty() && c.pseudo_classes.is_empty())
}

/// Whether the rule draws the focus ring of the browser and nothing says that this element has
/// the focus. A page is shown without a focus unless it asks for one, so a script that may still
/// change attributes is no reason to doubt every outline.
fn is_unproven_focus_ring(rule: &sm::BuiltCssRule, tree: &ElementTree, element: usize) -> bool {
    let compound = rule.selector_ast.compounds.last();
    let focused = |compound: &sm::CssSelectorCompound| {
        let mut names = compound.pseudo_classes.iter().map(|pseudo| &pseudo.name);
        names.any(|name| name == "focus-visible")
    };
    rule_is_user_agent(rule)
        && compound.is_some_and(focused)
        && focus_state(tree, element) != Tri::Yes
}

/// Whether the selector names a pseudo-class of another browser. An unknown pseudo-class makes
/// the whole rule invalid (Selectors 4 §3.9), so Chrome ignores it.
fn is_for_another_browser(rule: &sm::BuiltCssRule) -> bool {
    let mut names = rule
        .selector_ast
        .compounds
        .iter()
        .flat_map(|compound| &compound.pseudo_classes)
        .map(|pseudo| pseudo.name.as_str());
    names.any(|name| {
        ["-moz-", "-ms-", "-o-"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
    })
}

pub(super) fn rule_state_uncached(
    rule: &sm::BuiltCssRule,
    rule_index: usize,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    let mut state = if dui_css::rule_targets_pseudo_element(rule)
        || crate::motion::is_starting_style(rule)
        || is_unproven_focus_ring(rule, tree, element)
        || is_for_another_browser(rule)
    {
        Tri::No
    } else {
        match_complex(
            &rule.selector_ast,
            rule_selector_identity(tree.table_identity, rule_index),
            tree,
            element,
            0,
        )
    };
    let mut reasons = Vec::new();
    if rule.selector_ast.parse_error {
        reasons.push("unsupported selector syntax".into());
    }
    if state == Tri::Maybe {
        let record = tree.element(element);
        if matches!(record.classes, ClassEvidence::PartiallyKnown(_)) {
            reasons.push("element class list is not fully proven".into());
        }
        if record.attrs_open {
            reasons.push("element attributes are not fully proven".into());
        }
    }
    for condition in &rule.when {
        let (media, media_reasons) = media_state(condition, viewport, color_scheme);
        state = state.and(media);
        reasons.extend(media_reasons);
    }
    for condition in &rule.containers {
        let container =
            container_condition_state(condition, table, tree, element, viewport, color_scheme);
        state = state.and(container.state);
        reasons.extend(container.reasons);
    }
    let unsupported_limits: Vec<_> = rule
        .match_limits
        .iter()
        .filter(|limit| {
            !(limit.starts_with("pseudo-element:")
                || limit.as_str() == "adjacent-sibling-combinator"
                || limit.as_str() == "general-sibling-combinator"
                || limit.as_str() == ":has()"
                    && rule.selector_ast.compounds.iter().any(|compound| {
                        compound
                            .pseudo_classes
                            .iter()
                            .any(|pseudo| pseudo.name == "has")
                    }))
        })
        .cloned()
        .collect();
    if !unsupported_limits.is_empty() {
        state = state.and(Tri::Maybe);
        reasons.push(format!(
            "unsupported selector or at-rule evidence: {}",
            unsupported_limits.join(", ")
        ));
    }
    reasons.sort();
    reasons.dedup();
    (state, reasons)
}

pub(super) fn rule_state(
    rule: &sm::BuiltCssRule,
    rule_index: usize,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> (Tri, Vec<String>) {
    // A completed row is exhaustive for this evaluation scope. Missing
    // rules are definite negatives, whose diagnostics are never consumed.
    if let Some(row) = ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow()
            .get(&(tree.evaluation_scope, element))
            .cloned()
    }) {
        return match row.binary_search_by_key(&rule_index, |(i, _, _)| *i) {
            Ok(i) => (row[i].1, row[i].2.as_ref().clone()),
            Err(_) => (Tri::No, Vec::new()),
        };
    }
    // Prepasses can visit a rule before its complete element row exists.
    // Reuse the same shared entry here, so a second copy per element does
    // not survive in RULE_STATE_CACHE for the duration of the pass.
    if class_only_subject(rule)
        && let Some((state, reasons)) = tree
            .subject_index
            .as_ref()
            .and_then(|index| index.shared_open_row(table, tree, element, viewport, color_scheme))
            .and_then(|row| row.states.get(rule_index))
            .and_then(Option::as_ref)
    {
        return (*state, reasons.as_ref().clone());
    }
    let key = (
        tree.evaluation_scope,
        rule_selector_identity(tree.table_identity, rule_index),
        element,
    );
    if let Some(cached) = RULE_STATE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let state = rule_state_uncached(
        rule,
        rule_index,
        table,
        tree,
        element,
        viewport,
        color_scheme,
    );
    RULE_STATE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, state.clone());
    });
    state
}
