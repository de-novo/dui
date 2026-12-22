//! The signature of everything rule matching reads about an element, shared by equal elements.

use super::cache::{ELEMENT_CONTEXT_CACHE, ELEMENT_STATE_ROWS, RULE_STATE_CACHE};
use super::element_tree::ElementTree;
use super::evidence::{ElementCascadeSignature, ElementStateRows, Tri};
use super::identity::{
    intern_context, intern_element_signature, rule_selector_identity, shared_reasons,
};
use super::presentation::presentation_attribute_signature;
use super::rule_state::rule_state_uncached;
use super::subject_index::rightmost_positive_definitely_no;
use super::writing_proof::attribute_direction;
use crate::cascade::selectors::language::html_directionality;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::rc::Rc;

pub(super) fn element_context_id(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> usize {
    // A context includes its entire ancestor chain. Stop at the nearest
    // cached ancestor and populate every missing prefix exactly once.
    let mut chain = Vec::new();
    let mut current = Some(element);
    let mut context = 0;
    while let Some(index) = current {
        let key = (tree.table_identity, index);
        if let Some(parent) = ELEMENT_CONTEXT_CACHE.with(|cache| cache.borrow().get(&key).copied())
        {
            context = parent;
            break;
        }
        chain.push(index);
        current = tree.element(index).parent;
    }
    for index in chain.into_iter().rev() {
        let candidates = tree
            .subject_index
            .as_ref()
            .and_then(|indexer| indexer.candidates(tree.element(index)));
        let shared = tree.subject_index.as_ref().and_then(|indexer| {
            indexer.shared_open_row(table, tree, index, viewport, color_scheme)
        });
        let evaluate = |rule_index: usize| {
            if let Some((state, reasons)) = shared.and_then(|row| row.states[rule_index].as_ref()) {
                return (*state != Tri::No).then(|| (rule_index, *state, reasons.clone()));
            }
            let rule = &table.rules[rule_index];
            if rightmost_positive_definitely_no(rule, tree, index) {
                return None;
            }
            // Preserve any prepass result, but avoid copying a complete row
            // into a second per-rule cache while constructing it.
            let key = (
                tree.evaluation_scope,
                rule_selector_identity(tree.table_identity, rule_index),
                index,
            );
            let (state, reasons) = RULE_STATE_CACHE
                .with(|cache| cache.borrow_mut().remove(&key))
                .unwrap_or_else(|| {
                    rule_state_uncached(
                        rule,
                        rule_index,
                        table,
                        tree,
                        index,
                        viewport,
                        color_scheme,
                    )
                });
            (state != Tri::No).then(|| (rule_index, state, shared_reasons(reasons)))
        };
        let rule_states: ElementStateRows = Rc::new(match candidates {
            Some(indices) => indices.into_iter().filter_map(evaluate).collect(),
            None => (0..table.rules.len()).filter_map(evaluate).collect(),
        });
        let signature = ElementCascadeSignature {
            rule_states,
            direction_proof: attribute_direction(tree, index, false)
                .map(|_| html_directionality(tree, index, false)),
            inline_axes: (
                tree.element(index).inline_direction.clone(),
                tree.element(index).inline_writing_mode.clone(),
            ),
            inline_style_possible: tree.element(index).inline_style_possible
                || tree.element(index).attrs_open,
            inline_custom_properties: tree.element(index).inline_custom_properties.clone(),
            inline_animation_declarations: tree
                .element(index)
                .inline_animation_declarations
                .clone(),
            presentation_attributes: presentation_attribute_signature(tree.element(index)),
        };
        let (identity, states) = intern_element_signature(signature);
        ELEMENT_STATE_ROWS.with(|cache| {
            cache
                .borrow_mut()
                .insert((tree.evaluation_scope, index), states);
        });
        context = intern_context(identity, context);
        ELEMENT_CONTEXT_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .insert((tree.table_identity, index), context);
        });
    }
    context
}
