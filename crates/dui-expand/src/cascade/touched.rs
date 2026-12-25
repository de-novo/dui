//! The properties that the rules matching an element can set.
//!
//! A page's sheets set some two hundred properties and an element meets a few of them. A
//! browser goes from the rules of an element to the properties; so does the completion of
//! undeclared properties, and it asks the whole cascade only where it can answer something.

use super::cache::ELEMENT_STATE_ROWS;
use super::element_context::element_context_id;
use super::element_ctx::{CascadePass, ElementCascadeCtx};
use super::evidence::{AnimationLookup, AnimationOverrideEvidence, WritingProof};
use super::property_names::style_css_property;
use super::rule_lookup::{
    cached_candidate_rule_indices, exact_rule_ids, inferred_candidate_rule_ids,
};
use super::settled_animation;
use super::writing_proof::writing_proof;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The properties that a model property composes with its own.
fn composed_with(property: sm::StyleProperty) -> &'static [&'static str] {
    if property == sm::StyleProperty::Transform {
        &["translate", "scale", "rotate", "offset-path"]
    } else if property == sm::StyleProperty::ClipShape {
        &["clip", "position"]
    } else {
        &[]
    }
}

/// Which rules of a table may set which of the asked properties.
pub(super) struct TouchedProperties {
    places: BTreeMap<sm::StyleProperty, usize>,
    /// Places of a property with a rule that the table does not hold.
    always: Vec<u64>,
    /// Places that need no rule of an element with animations: a keyframe may set the property.
    animated: Vec<u64>,
    /// One set of places for every rule of the table, one after the other.
    by_rule: Vec<u64>,
    settled_execution: bool,
    /// Whether every sheet of the page could be read.
    knows_all_rules: bool,
}

fn mark(set: &mut [u64], place: usize) {
    set[place / 64] |= 1 << (place % 64);
}

impl TouchedProperties {
    pub(super) fn of(
        pass: CascadePass<'_>,
        properties: impl IntoIterator<Item = sm::StyleProperty>,
    ) -> Self {
        let CascadePass { table, tree, .. } = pass;
        let table_id = tree.table_identity;
        let properties: BTreeSet<_> = properties.into_iter().collect();
        let width = properties.len().div_ceil(64);
        let mut out = Self {
            places: BTreeMap::new(),
            always: vec![0; width],
            animated: vec![0; width],
            settled_execution: pass.settled_execution,
            by_rule: vec![0; width * table.rules.len()],
            knows_all_rules: table.unknown_sheets.is_empty(),
        };
        for (place, property) in properties.into_iter().enumerate() {
            let Some(css_property) = style_css_property(property) else {
                continue;
            };
            out.places.insert(property, place);
            let own = inferred_candidate_rule_ids(table, table_id, css_property);
            let parts = composed_with(property)
                .iter()
                .map(|part| exact_rule_ids(table, table_id, part));
            for ids in std::iter::once(own).chain(parts) {
                let indices = cached_candidate_rule_indices(table, table_id, &ids, ids.identity);
                for index in &indices.by_place {
                    match index {
                        Some(index) => mark(&mut out.by_rule[index * width..][..width], place),
                        None => mark(&mut out.always, place),
                    }
                }
            }
            let animated =
                |name: &&str| settled_animation::keyframes_may_set(table, table_id, name);
            if std::iter::once(&css_property)
                .chain(composed_with(property))
                .any(animated)
            {
                mark(&mut out.animated, place);
            }
        }
        out
    }

    /// The properties that something in the page may set on this element. `None` when a rule
    /// that cannot be read or an unproven writing mode leaves all of them open.
    pub(super) fn on(&self, ctx: ElementCascadeCtx<'_>) -> Option<TouchedOn<'_>> {
        if !self.knows_all_rules || matches!(writing_proof(ctx, false), WritingProof::Unknown) {
            return None;
        }
        element_context_id(ctx);
        let row = ELEMENT_STATE_ROWS.with(|cache| {
            let key = (ctx.tree.evaluation_scope, ctx.element);
            cache.borrow().get(&key).cloned()
        })?;
        let mut set = self.always.clone();
        let width = set.len();
        let of_rules = row
            .iter()
            .map(|(rule, ..)| &self.by_rule[rule * width..][..width]);
        let of_keyframes = self.may_animate(ctx).then_some(self.animated.as_slice());
        for places in of_rules.chain(of_keyframes) {
            for (all, own) in set.iter_mut().zip(places) {
                *all |= own;
            }
        }
        Some(TouchedOn {
            places: &self.places,
            set,
        })
    }

    /// Whether an animation of the element may override a declaration or give a value itself.
    fn may_animate(&self, ctx: ElementCascadeCtx<'_>) -> bool {
        let settled_execution = self.settled_execution;
        let overrides =
            ctx.animation_override_evidence(AnimationLookup::Property { settled_execution });
        !matches!(*overrides, AnimationOverrideEvidence::None)
            || settled_animation::element_animations(ctx).is_some()
    }
}

pub(super) struct TouchedOn<'a> {
    places: &'a BTreeMap<sm::StyleProperty, usize>,
    set: Vec<u64>,
}

impl TouchedOn<'_> {
    pub(super) fn contains(&self, property: sm::StyleProperty) -> bool {
        self.places
            .get(&property)
            .is_none_or(|place| self.set[place / 64] & (1 << (place % 64)) != 0)
    }
}
