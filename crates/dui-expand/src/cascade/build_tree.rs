//! Builds the element tree from the expanded node tree of one screen.

use super::document_facts::{
    add_element, add_static_synthetic, document_fact_axis, document_node_facts,
    static_document_facts,
};
use super::element_facts::{CLASS_PROPS, element_facts, source_has_dynamic_class};
use super::element_tree::{AttributeFacts, ElementRecord, ElementTree};
use super::evidence::{ClassEvidence, Tri};
use super::inline_evidence::{
    InlinePossible, inline_animation_declarations, inline_custom_properties, literal,
};
use super::presentation::{html_presentation_rule, svg_presentation_rule};
use super::source_index::{SourceElementKey, source_element_key};
use crate::cascade::{directionality, generated};
use crate::dom_facts::DomFacts;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

struct TreeBuilder<'a> {
    source_index: &'a BTreeMap<SourceElementKey, &'a sm::Node>,
    dom_facts: &'a BTreeMap<String, DomFacts>,
    elements: Vec<ElementRecord>,
    by_id: BTreeMap<String, usize>,
    /// Elements whose children the model cannot enumerate.
    uncertain_children: BTreeSet<usize>,
}

pub(super) fn build_tree(
    root: &sm::Node,
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    color_scheme: Option<sm::ColorScheme>,
    dom_facts: &BTreeMap<String, DomFacts>,
    mount_ancestors: &[sm::DocumentElementFacts],
) -> ElementTree {
    let mut builder = TreeBuilder {
        source_index,
        dom_facts,
        elements: Vec::new(),
        by_id: BTreeMap::new(),
        uncertain_children: BTreeSet::new(),
    };
    let scheme_class = color_scheme.map(|scheme| match scheme {
        sm::ColorScheme::Light => "light",
        sm::ColorScheme::Dark => "dark",
    });
    let html = builder.document_element("html", mount_ancestors, None);
    let body = builder.document_element("body", mount_ancestors, Some(html));
    let is_tagged = |element: &sm::Element, tag: &str| element.tag.eq_ignore_ascii_case(tag);
    // Static HTML extraction uses the real `<body>` element as the component root. Treat it as
    // the synthetic document body rather than nesting a second body inside it, so cascade
    // decisions are written back to the actual root node.
    match root {
        sm::Node::Element(element) if is_tagged(element, "html") => {
            builder.adopt(html, element);
            for child in &element.children {
                if let sm::Node::Element(child) = child
                    && is_tagged(child, "body")
                {
                    builder.adopt(body, child);
                    builder.visit_all(&child.children, body);
                } else {
                    builder.visit(child, html);
                }
            }
        }
        sm::Node::Element(element) if is_tagged(element, "body") => {
            builder.adopt(body, element);
            builder.visit_all(&element.children, body);
        }
        root => {
            let parent = builder.mount_parent(mount_ancestors, body);
            builder.visit(root, parent);
        }
    }
    if let Some(class) = scheme_class {
        match &mut builder.elements[html].classes {
            ClassEvidence::Closed(classes)
            | ClassEvidence::PartiallyKnown(classes)
            | ClassEvidence::Finite { yes: classes, .. } => classes.insert(class.to_owned()),
        };
    }
    builder.finish()
}

fn document_fact<'a>(
    mount_ancestors: &'a [sm::DocumentElementFacts],
    tag: &str,
) -> Option<&'a sm::DocumentElementFacts> {
    mount_ancestors
        .iter()
        .find(|fact| fact.tag.eq_ignore_ascii_case(tag))
}

impl TreeBuilder<'_> {
    /// The `html` or `body` element, which a screen has even when its source writes neither.
    fn document_element(
        &mut self,
        tag: &str,
        mount_ancestors: &[sm::DocumentElementFacts],
        parent: Option<usize>,
    ) -> usize {
        let fact = document_fact(mount_ancestors, tag);
        let mut element = ElementRecord::unproven(tag.to_owned(), parent);
        element.set_attributes(match fact {
            Some(fact) => static_document_facts(fact),
            None => document_node_facts(self.source_index, tag),
        });
        element.inline_possible =
            InlinePossible::all(element.attrs_open || element.attrs.contains_key("style"));
        if let Some(fact) = fact {
            element.inline_direction = document_fact_axis(fact, "direction");
            element.inline_writing_mode = document_fact_axis(fact, "writing-mode");
        }
        add_element(&mut self.elements, element)
    }

    /// The innermost element the app mounts into, after the ones between it and the body.
    fn mount_parent(&mut self, mount_ancestors: &[sm::DocumentElementFacts], body: usize) -> usize {
        let is_body = |fact: &sm::DocumentElementFacts| fact.tag.eq_ignore_ascii_case("body");
        let Some(body_position) = mount_ancestors.iter().position(is_body) else {
            return body;
        };
        if document_fact(mount_ancestors, "html").is_none() {
            return body;
        }
        mount_ancestors[body_position + 1..]
            .iter()
            .fold(body, |parent, fact| {
                add_static_synthetic(&mut self.elements, fact, Some(parent))
            })
    }

    /// Makes `element` the synthetic document element at `index`.
    fn adopt(&mut self, index: usize, element: &sm::Element) {
        self.by_id.insert(element.id.clone(), index);
        let record = &mut self.elements[index];
        record.read_inline_style(element);
        record.empty = if generated::source_childless(element) {
            Tri::Yes
        } else {
            Tri::No
        };
        record.set_attributes(element_facts(element, None, None));
    }

    fn visit_all(&mut self, nodes: &[sm::Node], parent: usize) {
        for node in nodes {
            self.visit(node, parent);
        }
    }

    fn visit(&mut self, node: &sm::Node, parent: usize) {
        let countable = match node {
            sm::Node::Element(element) => return self.visit_element(element, parent),
            sm::Node::Text(_) | sm::Node::Fragment(_) | sm::Node::Layer(_) => true,
            sm::Node::Placeholder(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Outlet(_)
            | sm::Node::Invoke(_) => false,
        };
        if !countable {
            self.uncertain_children.insert(parent);
        }
        for child in node.children() {
            self.visit(child, parent);
        }
    }

    fn visit_element(&mut self, element: &sm::Element, parent: usize) {
        let source = self.source_index.get(&source_element_key(element)).copied();
        let facts = self.dom_facts.get(&element.id);
        let host = facts.and_then(|facts| facts.host.as_deref());
        let tag = host.unwrap_or(&element.tag).to_ascii_lowercase();
        let mut record = ElementRecord::unproven(tag, Some(parent));
        record.opaque_component = host.is_none()
            && (element.module.is_some()
                || element.tag.chars().next().is_some_and(char::is_uppercase));
        record.dynamic_class = source.is_some_and(source_has_dynamic_class);
        record.location = Some(element.location.clone());
        record.empty = if generated::source_childless(element) {
            Tri::Yes
        } else if element
            .children
            .iter()
            .any(|child| matches!(child, sm::Node::Placeholder(_)))
        {
            Tri::Maybe
        } else {
            Tri::No
        };
        record.read_inline_style(element);
        // A fully evaluated style supersedes source spreads. Serialized
        // props alone cannot prove this because unknown fields are omitted.
        if let Some(sm::Node::Element(source)) = source
            && !facts.is_some_and(|facts| facts.style_complete)
        {
            record.inline_possible = record.inline_possible.or(InlinePossible::of(source));
        }
        // A generated box has a parent to inherit from and match through,
        // but no DOM position: it is nobody's child, sibling or attribute owner.
        let index = if super::generated_tags::is_generated(&element.tag) {
            record.classes = ClassEvidence::Closed(BTreeSet::new());
            record.attrs_open = false;
            self.elements.push(record);
            self.elements.len() - 1
        } else {
            record.set_attributes(instance_facts(
                element,
                source,
                facts.map(|facts| facts.attrs_closed),
            ));
            add_element(&mut self.elements, record)
        };
        self.by_id.insert(element.id.clone(), index);
        self.visit_all(&element.children, index);
    }

    fn finish(self) -> ElementTree {
        let mut elements = self.elements;
        for parent in self.uncertain_children {
            let mut ancestor = Some(parent);
            while let Some(index) = ancestor {
                elements[index].children_unknown = true;
                ancestor = elements[index].parent;
            }
            for child in elements[parent].children.clone() {
                elements[child].positional_unknown = true;
            }
            if elements[parent].empty == Tri::Yes {
                elements[parent].empty = Tri::Maybe;
            }
        }
        mark_svg_namespace(&mut elements);
        let presentation_rules: Vec<_> = elements
            .iter()
            .enumerate()
            .map(|(at, element)| {
                svg_presentation_rule(element).or_else(|| html_presentation_rule(&elements, at))
            })
            .collect();
        for (element, rule) in elements.iter_mut().zip(presentation_rules) {
            element.presentation_rule = rule.map(Rc::new);
        }
        ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements,
            by_id: self.by_id,
            table_identity: 0,
            evaluation_scope: 0,
            container_inline_sizes: BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            execution_quiet_ms: None,
            scroll_markers: Default::default(),
        }
    }
}

/// The attributes of an element of the expanded tree. When its expansion proved that its
/// attributes are all known, a class list that every source agrees on is known too.
fn instance_facts(
    element: &sm::Element,
    source: Option<&sm::Node>,
    attrs_closed: Option<bool>,
) -> AttributeFacts {
    let mut facts = element_facts(element, source, attrs_closed);
    let Some(closed) = attrs_closed else {
        return facts;
    };
    facts.open = !closed;
    let class_value_proven = CLASS_PROPS.iter().any(|name| {
        let value = element.props.get(*name).and_then(literal);
        value.is_some_and(serde_json::Value::is_string)
    });
    let source_names_class = matches!(source, Some(sm::Node::Element(source))
        if CLASS_PROPS.iter().any(|name| source.props.contains_key(*name)));
    let evidence_closed = element
        .class_evidence
        .as_ref()
        .is_none_or(|evidence| evidence.closed);
    if closed
        && (class_value_proven || !source_names_class)
        && evidence_closed
        && let ClassEvidence::PartiallyKnown(known) = facts.classes
    {
        facts.classes = ClassEvidence::Closed(known);
    }
    facts
}

impl ElementRecord {
    /// What the element's own `style` attribute declares and what its text direction reads.
    fn read_inline_style(&mut self, element: &sm::Element) {
        self.inline_possible = InlinePossible::of(element);
        self.inline_display = element.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && declaration.from.syntax != sm::StyleSyntax::Stylesheet
        });
        self.inline_custom_properties = inline_custom_properties(element);
        self.inline_animation_declarations = inline_animation_declarations(element);
        self.strong_text = directionality::auto_text_evidence(element);
        self.inline_direction = directionality::inline_axis(element, "direction");
        self.inline_writing_mode = directionality::inline_axis(element, "writing-mode");
    }
}

pub(super) fn mark_svg_namespace(elements: &mut [ElementRecord]) {
    for index in 0..elements.len() {
        let mut svg = elements[index].tag == "svg";
        let mut parent = elements[index].parent;
        while let Some(ancestor) = parent {
            if elements[ancestor].tag.eq_ignore_ascii_case("foreignobject") {
                svg = false;
                break;
            }
            if elements[ancestor].tag == "svg" {
                svg = true;
                break;
            }
            parent = elements[ancestor].parent;
        }
        elements[index].svg_namespace = svg;
    }
}
