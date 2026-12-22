//! Builds the element tree from the expanded node tree of one screen.

use super::document_facts::{
    add_static_synthetic, add_synthetic, document_fact_axis, document_node_facts,
    static_document_facts,
};
use super::element_facts::{element_facts, source_has_dynamic_class};
use super::element_tree::{ElementRecord, ElementTree};
use super::evidence::{ClassEvidence, Tri};
use super::inline_evidence::{
    inline_animation_declarations, inline_axis_override_possible,
    inline_container_property_possible, inline_custom_properties,
    inline_logical_size_override_possible, inline_style_possible, literal,
};
use super::presentation::{html_presentation_rule, svg_presentation_rule};
use super::source_index::{SourceElementKey, source_element_key};
use crate::cascade::{directionality, generated, settled_animation};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(super) fn build_tree(
    root: &sm::Node,
    source_index: &BTreeMap<SourceElementKey, &sm::Node>,
    color_scheme: Option<sm::ColorScheme>,
    dom_facts: &BTreeMap<String, crate::dom_facts::DomFacts>,
    mount_ancestors: &[sm::DocumentElementFacts],
    font_minimums: Option<sm::FontSizeMinimums>,
    scrollbar: Option<sm::ScrollbarEnvironment>,
) -> ElementTree {
    let mut elements = Vec::new();
    let mut root_classes = BTreeSet::new();
    if let Some(scheme) = color_scheme {
        root_classes.insert(
            match scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
            .to_owned(),
        );
    }
    let html = add_synthetic(
        &mut elements,
        "document:html",
        "html",
        BTreeSet::new(),
        None,
    );
    let body = add_synthetic(
        &mut elements,
        "document:body",
        "body",
        BTreeSet::new(),
        Some(html),
    );
    let chain_html = mount_ancestors
        .iter()
        .find(|fact| fact.tag.eq_ignore_ascii_case("html"));
    let chain_body = mount_ancestors
        .iter()
        .find(|fact| fact.tag.eq_ignore_ascii_case("body"));
    let (html_classes, html_attrs, html_unknown, html_open) = chain_html
        .map(static_document_facts)
        .unwrap_or_else(|| document_node_facts(source_index, "html"));
    elements[html].classes = html_classes;
    match &mut elements[html].classes {
        ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
            for class in &root_classes {
                classes.insert(class.clone());
            }
        }
        ClassEvidence::Finite { yes, .. } => {
            for class in &root_classes {
                yes.insert(class.clone());
            }
        }
    }
    let html_inline_style_possible = html_open || html_attrs.contains_key("style");
    elements[html].attrs = html_attrs;
    elements[html].unknown_attrs = html_unknown;
    elements[html].attrs_open = html_open;
    elements[html].inline_style_possible = html_inline_style_possible;
    elements[html].inline_axis_possible = html_inline_style_possible;
    elements[html].inline_animation_possible = html_inline_style_possible;
    elements[html].inline_logical_size_possible = html_inline_style_possible;
    elements[html].inline_container_type_possible = html_inline_style_possible;
    elements[html].inline_container_name_possible = html_inline_style_possible;
    if let Some(fact) = chain_html {
        elements[html].inline_direction = document_fact_axis(fact, "direction");
        elements[html].inline_writing_mode = document_fact_axis(fact, "writing-mode");
    }
    let (body_classes, body_attrs, body_unknown, body_open) = chain_body
        .map(static_document_facts)
        .unwrap_or_else(|| document_node_facts(source_index, "body"));
    let body_inline_style_possible = body_open || body_attrs.contains_key("style");
    elements[body].classes = body_classes;
    elements[body].attrs = body_attrs;
    elements[body].unknown_attrs = body_unknown;
    elements[body].attrs_open = body_open;
    elements[body].inline_style_possible = body_inline_style_possible;
    elements[body].inline_axis_possible = body_inline_style_possible;
    elements[body].inline_animation_possible = body_inline_style_possible;
    elements[body].inline_logical_size_possible = body_inline_style_possible;
    elements[body].inline_container_type_possible = body_inline_style_possible;
    elements[body].inline_container_name_possible = body_inline_style_possible;
    if let Some(fact) = chain_body {
        elements[body].inline_direction = document_fact_axis(fact, "direction");
        elements[body].inline_writing_mode = document_fact_axis(fact, "writing-mode");
    }
    let mut mount_parent = body;
    if chain_html.is_some() && chain_body.is_some() {
        let body_position = mount_ancestors
            .iter()
            .position(|fact| fact.tag.eq_ignore_ascii_case("body"))
            .unwrap_or(1);
        for fact in mount_ancestors.iter().skip(body_position + 1) {
            mount_parent = add_static_synthetic(&mut elements, fact, Some(mount_parent));
        }
    }
    let mut by_id = BTreeMap::new();
    let mut uncertain_children: BTreeMap<usize, bool> = BTreeMap::new();

    fn visit(
        node: &sm::Node,
        parent: usize,
        elements: &mut Vec<ElementRecord>,
        by_id: &mut BTreeMap<String, usize>,
        source_index: &BTreeMap<SourceElementKey, &sm::Node>,
        uncertain_children: &mut BTreeMap<usize, bool>,
        dom_facts: &BTreeMap<String, crate::dom_facts::DomFacts>,
    ) {
        match node {
            sm::Node::Element(element) => {
                let source = source_index.get(&source_element_key(element)).copied();
                let facts = dom_facts.get(&element.id);
                let instance_attrs_closed = facts.map(|facts| facts.attrs_closed);
                let host = facts.and_then(|facts| facts.host.as_deref());
                let (mut classes, attrs, unknown_attrs, mut attrs_open) =
                    element_facts(element, source, instance_attrs_closed);
                if let Some(closed) = instance_attrs_closed {
                    attrs_open = !closed;
                    let class_value_proven = ["className", "class"].iter().any(|name| {
                        element
                            .props
                            .get(*name)
                            .and_then(literal)
                            .is_some_and(|value| value.is_string())
                    });
                    let source_class_unproven = source
                        .is_some_and(|source| {
                            matches!(source, sm::Node::Element(source_element) if ["className", "class"].iter().any(|name| source_element.props.contains_key(*name)))
                        })
                        && !class_value_proven;
                    if closed
                        && !source_class_unproven
                        && element
                            .class_evidence
                            .as_ref()
                            .is_none_or(|evidence| evidence.closed)
                        && let ClassEvidence::PartiallyKnown(known) = &classes
                    {
                        classes = ClassEvidence::Closed(known.clone());
                    }
                }
                // A fully evaluated style supersedes source spreads. Serialized
                // props alone cannot prove this because unknown fields are omitted.
                let style_source =
                    source.filter(|_| !facts.is_some_and(|facts| facts.style_complete));
                let index = elements.len();
                let generated = super::generated_tags::is_generated(&element.tag);
                let empty = if generated::source_childless(element) {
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
                elements.push(ElementRecord {
                    tag: host.unwrap_or(&element.tag).to_ascii_lowercase(),
                    opaque_component: host.is_none() && (element.module.is_some()
                        || element.tag.chars().next().is_some_and(char::is_uppercase)),
                    classes,
                    attrs,
                    unknown_attrs,
                    attrs_open,
                    dynamic_class: source.is_some_and(source_has_dynamic_class),
                    parent: Some(parent),
                    children: Vec::new(),
                    positional_unknown: false,
                    children_unknown: false,
                    rendered: Tri::Maybe,
                    inline_style_possible: inline_style_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_style_possible(source)),
                    inline_axis_possible: inline_axis_override_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_axis_override_possible(source)),
                    inline_animation_possible: settled_animation::inline_animation_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if settled_animation::inline_animation_possible(source)),
                    inline_logical_size_possible: inline_logical_size_override_possible(element)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_logical_size_override_possible(source)),
                    inline_container_type_possible: inline_container_property_possible(element, true)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_container_property_possible(source, true)),
                    inline_container_name_possible: inline_container_property_possible(element, false)
                        || matches!(style_source, Some(sm::Node::Element(source)) if inline_container_property_possible(source, false)),
                    inline_display: element.style.iter().any(|declaration| {
                        declaration.property == sm::StyleProperty::Display
                            && declaration.from.syntax != sm::StyleSyntax::Stylesheet
                    }),
                    inline_custom_properties: inline_custom_properties(element),
                    inline_animation_declarations: inline_animation_declarations(element),
                    empty,
                    strong_text: directionality::auto_text_evidence(element),
                    inline_direction: directionality::inline_axis(element, "direction"),
                    inline_writing_mode: directionality::inline_axis(element, "writing-mode"),
                    svg_namespace: false,
                    location: Some(element.location.clone()),
                    presentation_rule: None,
                });
                if generated {
                    // A generated box has a parent to inherit from and match through,
                    // but no DOM position: it is nobody's child, sibling or attribute owner.
                    let record = &mut elements[index];
                    record.classes = ClassEvidence::Closed(BTreeSet::new());
                    record.attrs = BTreeMap::new();
                    record.unknown_attrs = BTreeSet::new();
                    record.attrs_open = false;
                } else {
                    elements[parent].children.push(index);
                }
                by_id.insert(element.id.clone(), index);
                for child in &element.children {
                    visit(
                        child,
                        index,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Text(_) => {}
            sm::Node::Fragment(fragment) => {
                for child in &fragment.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Layer(layer) => {
                for child in &layer.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Placeholder(_) => {
                uncertain_children.insert(parent, true);
            }
            sm::Node::Instance(instance) => {
                uncertain_children.insert(parent, true);
                for child in &instance.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Branch(branch) => {
                uncertain_children.insert(parent, true);
                for arm in &branch.arms {
                    for child in &arm.children {
                        visit(
                            child,
                            parent,
                            elements,
                            by_id,
                            source_index,
                            uncertain_children,
                            dom_facts,
                        );
                    }
                }
            }
            sm::Node::List(list) => {
                uncertain_children.insert(parent, true);
                for child in &list.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::RenderFunction(function) => {
                uncertain_children.insert(parent, true);
                for child in &function.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::CreateElement(create) => {
                uncertain_children.insert(parent, true);
                for child in &create.children {
                    visit(
                        child,
                        parent,
                        elements,
                        by_id,
                        source_index,
                        uncertain_children,
                        dom_facts,
                    );
                }
            }
            sm::Node::Outlet(_) | sm::Node::Invoke(_) => {
                uncertain_children.insert(parent, true);
            }
        }
    }
    // Static HTML extraction uses the real `<body>` element as the component root. Treat it as
    // the synthetic document body rather than nesting a second body inside it, so cascade
    // decisions are written back to the actual root node.
    if let sm::Node::Element(root_element) = root
        && root_element.tag.eq_ignore_ascii_case("html")
    {
        by_id.insert(root_element.id.clone(), html);
        elements[html].inline_style_possible = inline_style_possible(root_element);
        elements[html].inline_axis_possible = inline_axis_override_possible(root_element);
        elements[html].inline_animation_possible =
            settled_animation::inline_animation_possible(root_element);
        elements[html].inline_logical_size_possible =
            inline_logical_size_override_possible(root_element);
        elements[html].inline_container_type_possible =
            inline_container_property_possible(root_element, true);
        elements[html].inline_container_name_possible =
            inline_container_property_possible(root_element, false);
        elements[html].inline_display = root_element.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && declaration.from.syntax != sm::StyleSyntax::Stylesheet
        });
        elements[html].inline_custom_properties = inline_custom_properties(root_element);
        elements[html].inline_animation_declarations = inline_animation_declarations(root_element);
        // The direction facts every other element gets in `visit`.
        elements[html].strong_text = directionality::auto_text_evidence(root_element);
        elements[html].inline_direction = directionality::inline_axis(root_element, "direction");
        elements[html].inline_writing_mode =
            directionality::inline_axis(root_element, "writing-mode");
        elements[html].empty = if generated::source_childless(root_element) {
            Tri::Yes
        } else {
            Tri::No
        };
        let (classes, attrs, unknown_attrs, attrs_open) = element_facts(root_element, None, None);
        elements[html].classes = classes;
        match &mut elements[html].classes {
            ClassEvidence::Closed(classes) | ClassEvidence::PartiallyKnown(classes) => {
                for class in &root_classes {
                    classes.insert(class.clone());
                }
            }
            ClassEvidence::Finite { yes, .. } => {
                for class in &root_classes {
                    yes.insert(class.clone());
                }
            }
        }
        elements[html].attrs = attrs;
        elements[html].unknown_attrs = unknown_attrs;
        elements[html].attrs_open = attrs_open;
        for child in &root_element.children {
            if let sm::Node::Element(body_element) = child
                && body_element.tag.eq_ignore_ascii_case("body")
            {
                by_id.insert(body_element.id.clone(), body);
                elements[body].inline_style_possible = inline_style_possible(body_element);
                elements[body].inline_axis_possible = inline_axis_override_possible(body_element);
                elements[body].inline_animation_possible =
                    settled_animation::inline_animation_possible(body_element);
                elements[body].inline_logical_size_possible =
                    inline_logical_size_override_possible(body_element);
                elements[body].inline_container_type_possible =
                    inline_container_property_possible(body_element, true);
                elements[body].inline_container_name_possible =
                    inline_container_property_possible(body_element, false);
                elements[body].inline_display = body_element.style.iter().any(|declaration| {
                    declaration.property == sm::StyleProperty::Display
                        && declaration.from.syntax != sm::StyleSyntax::Stylesheet
                });
                elements[body].inline_custom_properties = inline_custom_properties(body_element);
                elements[body].inline_animation_declarations =
                    inline_animation_declarations(body_element);
                // The direction facts every other element gets in `visit`.
                elements[body].strong_text = directionality::auto_text_evidence(body_element);
                elements[body].inline_direction =
                    directionality::inline_axis(body_element, "direction");
                elements[body].inline_writing_mode =
                    directionality::inline_axis(body_element, "writing-mode");
                elements[body].empty = if generated::source_childless(body_element) {
                    Tri::Yes
                } else {
                    Tri::No
                };
                let (classes, attrs, unknown_attrs, attrs_open) =
                    element_facts(body_element, None, None);
                elements[body].classes = classes;
                elements[body].attrs = attrs;
                elements[body].unknown_attrs = unknown_attrs;
                elements[body].attrs_open = attrs_open;
                for grandchild in &body_element.children {
                    visit(
                        grandchild,
                        body,
                        &mut elements,
                        &mut by_id,
                        source_index,
                        &mut uncertain_children,
                        dom_facts,
                    );
                }
            } else {
                visit(
                    child,
                    html,
                    &mut elements,
                    &mut by_id,
                    source_index,
                    &mut uncertain_children,
                    dom_facts,
                );
            }
        }
    } else if let sm::Node::Element(root_element) = root
        && root_element.tag.eq_ignore_ascii_case("body")
    {
        by_id.insert(root_element.id.clone(), body);
        elements[body].inline_style_possible = inline_style_possible(root_element);
        elements[body].inline_axis_possible = inline_axis_override_possible(root_element);
        elements[body].inline_animation_possible =
            settled_animation::inline_animation_possible(root_element);
        elements[body].inline_logical_size_possible =
            inline_logical_size_override_possible(root_element);
        elements[body].inline_container_type_possible =
            inline_container_property_possible(root_element, true);
        elements[body].inline_container_name_possible =
            inline_container_property_possible(root_element, false);
        elements[body].inline_display = root_element.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Display
                && declaration.from.syntax != sm::StyleSyntax::Stylesheet
        });
        elements[body].inline_custom_properties = inline_custom_properties(root_element);
        elements[body].inline_animation_declarations = inline_animation_declarations(root_element);
        // The direction facts every other element gets in `visit`.
        elements[body].strong_text = directionality::auto_text_evidence(root_element);
        elements[body].inline_direction = directionality::inline_axis(root_element, "direction");
        elements[body].inline_writing_mode =
            directionality::inline_axis(root_element, "writing-mode");
        elements[body].empty = if generated::source_childless(root_element) {
            Tri::Yes
        } else {
            Tri::No
        };
        let (classes, attrs, unknown_attrs, attrs_open) = element_facts(root_element, None, None);
        elements[body].classes = classes;
        elements[body].attrs = attrs;
        elements[body].unknown_attrs = unknown_attrs;
        elements[body].attrs_open = attrs_open;
        for child in &root_element.children {
            visit(
                child,
                body,
                &mut elements,
                &mut by_id,
                source_index,
                &mut uncertain_children,
                dom_facts,
            );
        }
    } else {
        visit(
            root,
            mount_parent,
            &mut elements,
            &mut by_id,
            source_index,
            &mut uncertain_children,
            dom_facts,
        );
    }
    for (parent, uncertain) in uncertain_children {
        if uncertain {
            let mut ancestor = Some(parent);
            while let Some(index) = ancestor {
                elements[index].children_unknown = true;
                ancestor = elements[index].parent;
            }
            let children = elements[parent].children.clone();
            for child in children {
                elements[child].positional_unknown = true;
            }
            if elements[parent].empty == Tri::Yes {
                elements[parent].empty = Tri::Maybe;
            }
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
        by_id,
        table_identity: 0,
        evaluation_scope: 0,
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums,
        scrollbar,
        execution_quiet_ms: None,
        scroll_markers: Default::default(),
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
