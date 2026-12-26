//! The signature of everything rule matching reads about an element, shared by equal elements.

use super::cache::{ELEMENT_CONTEXT_CACHE, ELEMENT_STATE_ROWS, RULE_STATE_CACHE};
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{ElementCascadeSignature, ElementStateRows, Tri};
use super::identity::{
    intern_context, intern_element_signature, rule_selector_identity, shared_reasons,
};
use super::presentation::presentation_attribute_signature;
use super::rule_state::rule_state_uncached;
use super::subject_index::rightmost_positive_definitely_no;
use super::writing_proof::attribute_direction;
use crate::cascade::selectors::language::html_directionality;
use std::rc::Rc;

pub(super) fn element_context_id(ctx: ElementCascadeCtx<'_>) -> usize {
    // A context includes its entire ancestor chain. Stop at the nearest
    // cached ancestor and populate every missing prefix exactly once.
    let mut chain = Vec::new();
    let mut current = Some(ctx.element);
    let mut context = 0;
    while let Some(index) = current {
        let key = (ctx.tree.table_identity, index);
        if let Some(parent) = ELEMENT_CONTEXT_CACHE.with(|cache| cache.borrow().get(&key).copied())
        {
            context = parent;
            break;
        }
        chain.push(index);
        current = ctx.tree.element(index).parent;
    }
    for index in chain.into_iter().rev() {
        let candidates = ctx
            .tree
            .subject_index
            .as_ref()
            .and_then(|indexer| indexer.candidates(ctx.tree.element(index)));
        let shared = ctx
            .tree
            .subject_index
            .as_ref()
            .and_then(|indexer| indexer.shared_open_row(ctx.at(index)));
        let evaluate = |rule_index: usize| {
            if let Some((state, reasons)) = shared.and_then(|row| row.states[rule_index].as_ref()) {
                return (*state != Tri::No).then(|| (rule_index, *state, reasons.clone()));
            }
            let rule = &ctx.table.rules[rule_index];
            if rightmost_positive_definitely_no(rule, ctx.tree, index) {
                return None;
            }
            // Preserve any prepass result, but avoid copying a complete row
            // into a second per-rule cache while constructing it.
            let key = (
                ctx.tree.evaluation_scope,
                rule_selector_identity(ctx.tree.table_identity, rule_index),
                index,
            );
            let (state, reasons) = RULE_STATE_CACHE
                .with(|cache| cache.borrow_mut().remove(&key))
                .unwrap_or_else(|| rule_state_uncached(rule, rule_index, ctx.at(index)));
            (state != Tri::No).then(|| (rule_index, state, shared_reasons(reasons)))
        };
        let rule_states: ElementStateRows = Rc::new(match candidates {
            Some(indices) => indices.into_iter().filter_map(evaluate).collect(),
            None => (0..ctx.table.rules.len()).filter_map(evaluate).collect(),
        });
        let signature = ElementCascadeSignature {
            rule_states,
            direction_proof: attribute_direction(ctx.tree, index, false)
                .map(|_| html_directionality(ctx.tree, index, false)),
            inline_axes: (
                ctx.tree.element(index).inline_direction.clone(),
                ctx.tree.element(index).inline_writing_mode.clone(),
            ),
            inline_style_possible: ctx.tree.element(index).inline_possible.style
                || ctx.tree.element(index).attrs_open,
            transform_font: ctx.tree.element(index).size_input(),
            inline_transform: ctx
                .tree
                .element(index)
                .inline_transform
                .signature()
                .map(str::to_owned),
            inline_custom_properties: ctx.tree.element(index).inline_custom_properties.clone(),
            inline_animation_declarations: ctx
                .tree
                .element(index)
                .inline_animation_declarations
                .clone(),
            presentation_attributes: presentation_attribute_signature(ctx.tree.element(index)),
        };
        let (identity, states) = intern_element_signature(signature);
        ELEMENT_STATE_ROWS.with(|cache| {
            cache
                .borrow_mut()
                .insert((ctx.tree.evaluation_scope, index), states);
        });
        context = intern_context(identity, context);
        ELEMENT_CONTEXT_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .insert((ctx.tree.table_identity, index), context);
        });
    }
    context
}
