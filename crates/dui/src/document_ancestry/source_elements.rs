//! Finds elements in the source model and the static path that leads to them.

use super::mapping_artifact::ArtifactSource;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum StaticNodeKind {
    Element,
    Other,
}

#[derive(Clone, Copy)]
pub(super) struct StaticNodeInfo<'a> {
    pub(super) kind: StaticNodeKind,
    pub(super) parent: Option<&'a str>,
    pub(super) element: Option<&'a sm::Element>,
}

pub(super) fn retain_static_node<'a>(
    node: &'a sm::Node,
    parent: Option<&'a str>,
    out: &mut BTreeMap<&'a str, StaticNodeInfo<'a>>,
) {
    let (kind, element) = match node {
        sm::Node::Element(element) => (StaticNodeKind::Element, Some(element)),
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
        | sm::Node::Placeholder(_) => (StaticNodeKind::Other, None),
    };
    out.insert(
        node.id(),
        StaticNodeInfo {
            kind,
            parent,
            element,
        },
    );
    let id = node.id();
    match node {
        sm::Node::Element(element) => {
            for child in &element.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &layer.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &instance.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    retain_static_node(child, Some(id), out);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &list.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &function.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &create.children {
                retain_static_node(child, Some(id), out);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn collect_elements<'a>(node: &'a sm::Node, out: &mut Vec<&'a sm::Element>) {
    if let sm::Node::Element(element) = node {
        out.push(element);
    }
    match node {
        sm::Node::Element(element) => {
            for child in &element.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &layer.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &instance.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_elements(child, out);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &list.children {
                collect_elements(child, out);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &function.children {
                collect_elements(child, out);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &create.children {
                collect_elements(child, out);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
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

pub(super) fn static_element_chain<'a>(
    infos: &BTreeMap<&'a str, StaticNodeInfo<'a>>,
    root: &str,
    leaf: &'a str,
) -> Option<Vec<&'a str>> {
    let mut chain = vec![leaf];
    let mut current = leaf;
    while current != root {
        let info = infos.get(current)?;
        let parent = info.parent?;
        if infos.get(parent)?.kind != StaticNodeKind::Element {
            return None;
        }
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
