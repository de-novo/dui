//! Finds elements in the source model and the static path that leads to them.

use super::mapping_artifact::ArtifactSource;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The place of a node in the static tree of its component.
#[derive(Clone, Copy)]
pub(super) struct StaticNode<'a> {
    parent: Option<&'a str>,
    pub(super) element: Option<&'a sm::Element>,
}

pub(super) type StaticNodes<'a> = BTreeMap<&'a str, StaticNode<'a>>;

pub(super) fn static_nodes(component: &sm::Component) -> StaticNodes<'_> {
    fn add<'a>(node: &'a sm::Node, parent: Option<&'a str>, out: &mut StaticNodes<'a>) {
        let element = match node {
            sm::Node::Element(element) => Some(element),
            sm::Node::Fragment(_)
            | sm::Node::Layer(_)
            | sm::Node::Instance(_)
            | sm::Node::Text(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_)
            | sm::Node::Placeholder(_) => None,
        };
        out.insert(node.id(), StaticNode { parent, element });
        for child in node.children() {
            add(child, Some(node.id()), out);
        }
    }
    let mut nodes = StaticNodes::new();
    add(&component.root, None, &mut nodes);
    nodes
}

fn collect_elements<'a>(node: &'a sm::Node, out: &mut Vec<&'a sm::Element>) {
    if let sm::Node::Element(element) = node {
        out.push(element);
    }
    for child in node.children() {
        collect_elements(child, out);
    }
}

pub(super) fn resolve_source_element<'a>(
    model: &'a sm::SourceModel,
    source: &ArtifactSource,
) -> Result<&'a sm::Element, String> {
    let mut matches = Vec::new();
    for component in &model.components {
        let mut elements = Vec::new();
        collect_elements(&component.root, &mut elements);
        matches.extend(elements.into_iter().filter(|element| {
            element.location.file == source.file
                && element.location.start == source.start
                && element.location.end == source.end
                && source.line.is_none_or(|line| element.location.line == line)
                && source
                    .column
                    .is_none_or(|column| element.location.column == column)
        }));
    }
    match matches.as_slice() {
        [element] => Ok(*element),
        [] => Err(format!(
            "build element mapping source {}:{}..{} does not match a source element",
            source.file, source.start, source.end
        )),
        _ => Err(format!(
            "build element mapping source {}:{}..{} matches multiple source elements",
            source.file, source.start, source.end
        )),
    }
}

/// The path from the root to a node, when only elements lead there.
pub(super) fn static_element_chain<'a>(
    nodes: &StaticNodes<'a>,
    root: &str,
    leaf: &'a str,
) -> Option<Vec<&'a str>> {
    let mut chain = vec![leaf];
    let mut current = leaf;
    while current != root {
        let parent = nodes.get(current)?.parent?;
        nodes.get(parent)?.element?;
        chain.push(parent);
        current = parent;
    }
    chain.reverse();
    Some(chain)
}

pub(super) fn intrinsic_document_endpoint(element: &sm::Element) -> bool {
    element.module.is_none()
        && element
            .tag
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && element
            .tag
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(super) fn inert_external_component(element: &sm::Element) -> bool {
    element.module.is_some()
        && element.package.is_none()
        && element.role.is_none()
        && element.role_provenance.is_none()
        && element.prop_sources.is_empty()
        && element.props.is_empty()
        && element.class_evidence.is_none()
        && element.style.is_empty()
        && element.unresolved_style.is_empty()
        && element.unmodeled_style.is_empty()
        && element.generated_text.is_none()
        && element.generated_boxes.is_none()
        && element.children.len() == 1
}
