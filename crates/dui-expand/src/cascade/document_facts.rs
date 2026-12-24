//! Document facts and the synthetic `html`, `body` and mount elements they stand for.

use super::element_facts::element_facts;
use super::element_tree::{AttributeFacts, ElementRecord};
use super::evidence::{ClassEvidence, Tri};
use super::inline_evidence::InlinePossible;
use super::source_index::SourceElementKey;
use crate::cascade::directionality;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The attributes the source writes on its first `tag` element.
pub(super) fn document_node_facts(
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    tag: &str,
) -> AttributeFacts {
    for &node in source_index.values() {
        if let sm::Node::Element(element) = node
            && element.tag.eq_ignore_ascii_case(tag)
        {
            let facts = element_facts(element, Some(node), None);
            if facts.open {
                return facts;
            }
            let known = match facts.classes {
                ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => classes,
                ClassEvidence::Finite { yes, .. } => yes,
            };
            return AttributeFacts {
                classes: ClassEvidence::Closed(known),
                ..facts
            };
        }
    }
    AttributeFacts {
        classes: ClassEvidence::PartiallyKnown(BTreeSet::new()),
        attrs: BTreeMap::new(),
        unknown_attrs: BTreeSet::new(),
        open: true,
    }
}

/// Appends an element to the tree and to the children of its parent.
pub(super) fn add_element(elements: &mut Vec<ElementRecord>, element: ElementRecord) -> usize {
    let index = elements.len();
    if let Some(parent) = element.parent {
        elements[parent].children.push(index);
    }
    elements.push(element);
    index
}

pub(super) fn static_document_facts(fact: &sm::DocumentElementFacts) -> AttributeFacts {
    if fact.closed {
        AttributeFacts {
            classes: ClassEvidence::Closed(fact.classes.iter().cloned().collect()),
            attrs: fact.attributes.clone(),
            unknown_attrs: BTreeSet::new(),
            open: false,
        }
    } else {
        AttributeFacts {
            classes: ClassEvidence::PartiallyKnown(BTreeSet::new()),
            attrs: BTreeMap::new(),
            unknown_attrs: fact.attributes.keys().cloned().collect(),
            open: true,
        }
    }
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

/// Appends the element a static document fact describes.
pub(super) fn add_static_synthetic(
    elements: &mut Vec<ElementRecord>,
    fact: &sm::DocumentElementFacts,
    parent: Option<usize>,
) -> usize {
    let mut element = ElementRecord::unproven(fact.tag.to_ascii_lowercase(), parent);
    element.set_attributes(static_document_facts(fact));
    element.inline_possible =
        InlinePossible::all(element.attrs_open || element.attrs.contains_key("style"));
    element.inline_direction = document_fact_axis(fact, "direction");
    element.inline_writing_mode = document_fact_axis(fact, "writing-mode");
    element.empty = Tri::Yes;
    element.location = Some(fact.location.clone());
    add_element(elements, element)
}
