//! Document facts and the synthetic `html`, `body` and mount elements they stand for.

use super::element_facts::element_facts;
use super::element_tree::ElementRecord;
use super::evidence::{ClassEvidence, Tri};
use super::source_index::SourceElementKey;
use crate::cascade::directionality;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn document_node_facts(
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    tag: &str,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    for &node in source_index.values() {
        if let sm::Node::Element(element) = node
            && element.tag.eq_ignore_ascii_case(tag)
        {
            let (classes, attrs, unknown_attrs, open) = element_facts(element, Some(node), None);
            if !open {
                let known = match &classes {
                    ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                        classes.clone()
                    }
                    ClassEvidence::Finite { yes, .. } => yes.clone(),
                };
                return (ClassEvidence::Closed(known), attrs, unknown_attrs, false);
            }
            return (classes, attrs, unknown_attrs, open);
        }
    }
    (
        ClassEvidence::PartiallyKnown(BTreeSet::new()),
        BTreeMap::new(),
        BTreeSet::new(),
        true,
    )
}

pub(super) fn add_synthetic(
    elements: &mut Vec<ElementRecord>,
    _id: &str,
    tag: &str,
    classes: BTreeSet<String>,
    parent: Option<usize>,
) -> usize {
    let index = elements.len();
    elements.push(ElementRecord {
        tag: tag.into(),
        opaque_component: false,
        classes: ClassEvidence::PartiallyKnown(classes),
        attrs: BTreeMap::new(),
        unknown_attrs: BTreeSet::new(),
        attrs_open: true,
        dynamic_class: false,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        children_unknown: false,
        rendered: Tri::Maybe,
        inline_display: false,
        inline_style_possible: true,
        inline_axis_possible: true,
        inline_animation_possible: true,
        inline_logical_size_possible: true,
        inline_container_type_possible: true,
        inline_container_name_possible: true,
        inline_custom_properties: BTreeMap::new(),
        inline_animation_declarations: Vec::new(),
        empty: Tri::No,
        strong_text: None,
        inline_direction: directionality::InlineAxis::Absent,
        inline_writing_mode: directionality::InlineAxis::Absent,
        svg_namespace: false,
        location: None,
        presentation_rule: None,
    });
    if let Some(parent) = parent {
        elements[parent].children.push(index);
    }
    index
}

pub(super) fn static_document_facts(
    fact: &sm::DocumentElementFacts,
) -> (
    ClassEvidence,
    BTreeMap<String, String>,
    BTreeSet<String>,
    bool,
) {
    let classes = fact.classes.iter().cloned().collect::<BTreeSet<_>>();
    (
        if fact.closed {
            ClassEvidence::Closed(classes)
        } else {
            ClassEvidence::PartiallyKnown(BTreeSet::new())
        },
        if fact.closed {
            fact.attributes.clone()
        } else {
            BTreeMap::new()
        },
        if fact.closed {
            BTreeSet::new()
        } else {
            fact.attributes.keys().cloned().collect()
        },
        !fact.closed,
    )
}

/// The inline `direction` or `writing-mode` of a static document element fact: read from
/// its literal `style` attribute, unknown when that attribute exists but is not literal.
pub(super) fn document_fact_axis(
    fact: &sm::DocumentElementFacts,
    css_property: &str,
) -> directionality::InlineAxis {
    match (fact.closed, fact.attributes.get("style")) {
        (true, Some(text)) => directionality::style_attribute_axis(text, css_property),
        (false, Some(_)) => directionality::InlineAxis::Unknown,
        (_, None) => directionality::InlineAxis::Absent,
    }
}

pub(super) fn add_static_synthetic(
    elements: &mut Vec<ElementRecord>,
    fact: &sm::DocumentElementFacts,
    parent: Option<usize>,
) -> usize {
    let index = elements.len();
    elements.push(ElementRecord {
        tag: fact.tag.to_ascii_lowercase(),
        opaque_component: false,
        classes: if fact.closed {
            ClassEvidence::Closed(fact.classes.iter().cloned().collect())
        } else {
            ClassEvidence::PartiallyKnown(BTreeSet::new())
        },
        attrs: if fact.closed {
            fact.attributes.clone()
        } else {
            BTreeMap::new()
        },
        unknown_attrs: if fact.closed {
            BTreeSet::new()
        } else {
            fact.attributes.keys().cloned().collect()
        },
        attrs_open: !fact.closed,
        dynamic_class: false,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        children_unknown: false,
        rendered: Tri::Maybe,
        inline_display: false,
        inline_style_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_axis_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_animation_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_logical_size_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_container_type_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_container_name_possible: !fact.closed || fact.attributes.contains_key("style"),
        inline_custom_properties: BTreeMap::new(),
        inline_animation_declarations: Vec::new(),
        empty: Tri::Yes,
        strong_text: None,
        inline_direction: document_fact_axis(fact, "direction"),
        inline_writing_mode: document_fact_axis(fact, "writing-mode"),
        svg_namespace: false,
        location: Some(fact.location.clone()),
        presentation_rule: None,
    });
    if let Some(parent) = parent {
        elements[parent].children.push(index);
    }
    index
}
