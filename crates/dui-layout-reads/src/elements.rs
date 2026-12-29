//! Indexes the elements and boxes of a document for the reads.

use super::{animation, style_values::style_value};
use dui_core::source_model as sm;
use serde_json::Value;
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone)]
pub(super) struct ElementEntry<'a> {
    pub(super) element: &'a sm::Element,
    pub(super) parent: Option<String>,
    pub(super) xpath: Option<String>,
    pub(super) inside_svg: bool,
    pub(super) has_text: bool,
    pub(super) manual_hyphen_possible: bool,
}

#[derive(Default)]
pub struct MeasurementElements<'a> {
    pub(super) elements: BTreeMap<String, ElementEntry<'a>>,
    pub(super) children: BTreeMap<String, Vec<String>>,
    pub(super) query_containers: BTreeSet<String>,
    pub(super) animation_effects: BTreeMap<String, animation::AnimationLayoutEffect>,
    pub(super) quote_content_elements: BTreeSet<String>,
    pub(super) quote_content_unknown: bool,
    pub(super) container_query_effects_accounted: bool,
    pub inline_containment: BTreeSet<String>,
    pub(super) proofs: Option<super::LayoutProofs>,
    /// Sections with `contentVisibility: auto` whose contents count as laid out.
    pub(super) shown_sections: BTreeSet<String>,
}

impl<'a> MeasurementElements<'a> {
    /// The document that `ctx` proved something about.
    pub(super) fn of(ctx: super::context::Context<'a>) -> Self {
        Self {
            elements: ctx.elements,
            children: ctx.children,
            query_containers: ctx.query_containers,
            animation_effects: ctx.animation_effects,
            quote_content_elements: ctx.quote_content_elements,
            quote_content_unknown: ctx.quote_content_unknown,
            container_query_effects_accounted: ctx.container_query_effects_accounted,
            ..Self::default()
        }
    }

    /// The same document with the contents of `sections` laid out, and nothing proven yet.
    pub(super) fn showing(&self, sections: &BTreeSet<String>) -> Self {
        Self {
            elements: self.elements.clone(),
            children: self.children.clone(),
            query_containers: self.query_containers.clone(),
            animation_effects: self.animation_effects.clone(),
            quote_content_elements: self.quote_content_elements.clone(),
            quote_content_unknown: self.quote_content_unknown,
            container_query_effects_accounted: self.container_query_effects_accounted,
            shown_sections: sections.clone(),
            ..Self::default()
        }
    }

    /// Only for the same expanded page, cascade decisions, boxes and text
    /// measurements that supplied these proofs to the container pass.
    pub fn resume(&mut self, proofs: super::LayoutProofs) {
        self.proofs = Some(proofs);
    }

    /// Where a transform animation puts each element that has one, `None` where that is not
    /// proven. `initial_rem` asks for the clock origin.
    pub fn transform_animation_elements(
        &self,
        cascade: Option<&sm::BuiltCssCascade>,
        initial_rem: Option<f64>,
    ) -> BTreeMap<String, Option<(f64, f64)>> {
        let rules = OnceCell::new();
        self.animation_effects
            .iter()
            .filter(|(_, effect)| **effect == animation::AnimationLayoutEffect::Transform)
            .map(|(id, _)| {
                let translation = cascade
                    .zip(self.elements.get(id))
                    .and_then(|(table, entry)| {
                        initial_rem
                            .and_then(|rem| {
                                let rules =
                                    rules.get_or_init(|| animation::TransformRules::of(table));
                                animation::first_frame(entry.element, table, rules, rem)
                            })
                            .or_else(|| animation::sampled_translation(entry.element, table))
                    });
                (id.clone(), translation)
            })
            .collect()
    }
}

pub(super) fn literal_text(parts: &[sm::Expr]) -> Option<String> {
    let mut out = String::new();
    for part in parts {
        let sm::Expr::Literal { value } = part else {
            return None;
        };
        match value {
            Value::String(text) => out.push_str(text),
            Value::Number(number) => out.push_str(&number.to_string()),
            Value::Bool(flag) => out.push_str(&flag.to_string()),
            Value::Null | Value::Array(_) | Value::Object(_) => return None,
        }
    }
    Some(out)
}

/// CSS `contain: content`.
pub(super) fn contains_content(element: &sm::Element) -> bool {
    matches!(
        style_value(element, sm::StyleProperty::Containment),
        Some(sm::StyleValue::Keyword { value }) if value == "layout style paint"
    )
}

pub(super) fn horizontal_axis(elements: &BTreeMap<String, ElementEntry<'_>>, id: &str) -> bool {
    let mut current = Some(id);
    while let Some(key) = current {
        let Some(entry) = elements.get(key) else {
            return false;
        };
        if entry.element.unmodeled_style.iter().any(|s| {
            matches!(
                s.css_property.as_str(),
                "writing-mode" | "-webkit-writing-mode"
            )
        }) {
            return false;
        }
        current = entry.parent.as_deref();
    }
    true
}

pub(super) fn literal_prop(element: &sm::Element, name: &str) -> Option<String> {
    element
        .props
        .get(name)
        .and_then(|expr| literal_text(std::slice::from_ref(expr)))
}
