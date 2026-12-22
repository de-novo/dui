//! Occurrence-specific document-ancestry projection before cascade and layout.
//!
//! The transform is intentionally narrow. It never infers identity from a tag, id, text or
//! subtree shape: the source model must carry digest-bound build element mapping evidence,
//! the target expansion must be the same route and pre-script state, and the state-specific
//! expanded tree must still contain exactly one occurrence of both intrinsic endpoints.

use crate::options::InputValues;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct DocumentAncestryApplication {
    pub(crate) applied: u64,
    pub(crate) rejected: BTreeMap<String, u64>,
}

impl DocumentAncestryApplication {
    fn reject(&mut self, reason: &'static str) {
        *self.rejected.entry(reason.to_owned()).or_insert(0) += 1;
    }
}

fn unique_route(model: &sm::SourceModel, component: &str) -> Option<String> {
    let routes: BTreeSet<&str> = model
        .screens
        .iter()
        .filter(|screen| screen.component == component)
        .filter_map(|screen| screen.route.as_deref())
        .collect();
    (routes.len() == 1).then(|| routes.into_iter().next().unwrap_or_default().to_owned())
}

fn expanded_source_id(id: &str) -> Option<&str> {
    let rest = id.strip_prefix("__dui-dom-instance/")?;
    let separator = rest.find('#')?;
    if separator == 0 || !rest[..separator].bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(&rest[separator + 1..])
}

fn node_children(node: &sm::Node) -> Option<&[sm::Node]> {
    match node {
        sm::Node::Element(node) => Some(&node.children),
        sm::Node::Fragment(node) => Some(&node.children),
        sm::Node::Layer(node) => Some(&node.children),
        sm::Node::Instance(node) => Some(&node.children),
        sm::Node::RenderFunction(node) => Some(&node.children),
        sm::Node::CreateElement(node) => Some(&node.children),
        sm::Node::Text(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => None,
    }
}

fn node_children_mut(node: &mut sm::Node) -> Option<&mut [sm::Node]> {
    match node {
        sm::Node::Element(node) => Some(&mut node.children),
        sm::Node::Fragment(node) => Some(&mut node.children),
        sm::Node::Layer(node) => Some(&mut node.children),
        sm::Node::Instance(node) => Some(&mut node.children),
        sm::Node::RenderFunction(node) => Some(&mut node.children),
        sm::Node::CreateElement(node) => Some(&mut node.children),
        sm::Node::Text(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => None,
    }
}

fn node_at_path<'a>(mut node: &'a sm::Node, path: &[usize]) -> Option<&'a sm::Node> {
    for index in path {
        let children = node_children(node)?;
        node = children.get(*index)?;
    }
    Some(node)
}

fn node_at_path_mut<'a>(mut node: &'a mut sm::Node, path: &[usize]) -> Option<&'a mut sm::Node> {
    for index in path {
        let children = node_children_mut(node)?;
        node = children.get_mut(*index)?;
    }
    Some(node)
}

fn collect_occurrences(
    node: &sm::Node,
    path: &mut Vec<usize>,
    parent: &str,
    child: &str,
    parents: &mut Vec<Vec<usize>>,
    children_paths: &mut Vec<Vec<usize>>,
) {
    if let sm::Node::Element(element) = node
        && let Some(source) = expanded_source_id(&element.id)
    {
        if source == parent {
            parents.push(path.clone());
        }
        if source == child {
            children_paths.push(path.clone());
        }
    }
    let Some(children) = node_children(node) else {
        return;
    };
    for (index, child_node) in children.iter().enumerate() {
        path.push(index);
        collect_occurrences(child_node, path, parent, child, parents, children_paths);
        path.pop();
    }
}

fn strict_prefix(prefix: &[usize], path: &[usize]) -> bool {
    prefix.len() < path.len() && path.starts_with(prefix)
}

fn inert_external_element(element: &sm::Element) -> bool {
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
        && element.omitted_component_ancestors.is_empty()
}

fn flatten_within(parent: &mut sm::Element, path: &[usize]) {
    let Some((&index, rest)) = path.split_first() else {
        return;
    };
    if !rest.is_empty()
        && let Some(sm::Node::Element(child)) = parent.children.get_mut(index)
    {
        flatten_within(child, rest);
    }
    // When more than one index remains the node at `index` is an intermediate external
    // component, not the intrinsic endpoint. Replace it with its already flattened children.
    if !rest.is_empty()
        && let Some(sm::Node::Element(child)) = parent.children.get_mut(index)
    {
        let children = std::mem::take(&mut child.children);
        parent.children.splice(index..=index, children);
    }
}

fn flatten_direct_chain(root: &mut sm::Node, parent_path: &[usize], child_path: &[usize]) -> bool {
    let Some(sm::Node::Element(parent)) = node_at_path_mut(root, parent_path) else {
        return false;
    };
    flatten_within(parent, &child_path[parent_path.len()..]);
    true
}

/// Apply every proof scoped to this target. Proofs for other routes are outside this
/// expansion's scope rather than rejected evidence. A scoped proof that cannot be used is
/// counted explicitly and leaves the conservative source tree unchanged.
pub(crate) fn apply_document_ancestry_proofs(
    root: &mut sm::Node,
    model: &sm::SourceModel,
    component: &str,
    values: &InputValues,
    settled_execution: bool,
) -> DocumentAncestryApplication {
    let mut outcome = DocumentAncestryApplication::default();
    if model.document_ancestry.is_empty() {
        return outcome;
    }
    let route = unique_route(model, component);
    let edge_or_motion: BTreeSet<&str> = model
        .edges
        .iter()
        .map(|edge| edge.from.as_str())
        .chain(model.motion.iter().map(|motion| motion.target.as_str()))
        .chain(
            model
                .animations
                .iter()
                .map(|animation| animation.target.as_str()),
        )
        .collect();
    let files: BTreeMap<&str, &str> = model
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.sha256.as_str()))
        .collect();
    for proof in &model.document_ancestry {
        if route.as_deref() != Some(proof.route.as_str()) {
            continue;
        }
        if settled_execution {
            outcome.reject("settled-execution");
            continue;
        }
        if values.state.as_deref() != Some(proof.initial_state.as_str()) {
            outcome.reject("state-mismatch");
            continue;
        }
        if !values.slots.is_empty() || !values.expressions.is_empty() {
            outcome.reject("state-values-unproven");
            continue;
        }
        let distinct_inputs = proof
            .build
            .inputs
            .iter()
            .map(|input| input.path.as_str())
            .collect::<BTreeSet<_>>();
        if proof.build.inputs.len() != files.len()
            || distinct_inputs.len() != proof.build.inputs.len()
            || !proof
                .build
                .inputs
                .iter()
                .all(|input| files.get(input.path.as_str()).copied() == Some(input.sha256.as_str()))
        {
            outcome.reject("stale-build-input");
            continue;
        }
        let mut parents = Vec::new();
        let mut children = Vec::new();
        collect_occurrences(
            root,
            &mut Vec::new(),
            &proof.parent.element,
            &proof.child.element,
            &mut parents,
            &mut children,
        );
        if parents.is_empty() || children.is_empty() {
            outcome.reject("missing-endpoint-occurrence");
            continue;
        }
        if parents.len() != 1 || children.len() != 1 {
            outcome.reject("ambiguous-endpoint-occurrence");
            continue;
        }
        let parent_path = parents[0].clone();
        let child_path = children[0].clone();
        if !strict_prefix(&parent_path, &child_path) {
            outcome.reject("endpoint-ancestry-missing");
            continue;
        }
        let Some(parent_index) = proof
            .source_instance_path
            .iter()
            .position(|id| id == &proof.parent.element)
        else {
            outcome.reject("source-path-mismatch");
            continue;
        };
        let Some(child_index) = proof
            .source_instance_path
            .iter()
            .position(|id| id == &proof.child.element)
        else {
            outcome.reject("source-path-mismatch");
            continue;
        };
        if parent_index >= child_index {
            outcome.reject("source-path-mismatch");
            continue;
        }
        let expected_intermediates = &proof.source_instance_path[parent_index + 1..child_index];
        let intermediate_len = child_path.len().saturating_sub(parent_path.len() + 1);
        if intermediate_len != expected_intermediates.len() {
            outcome.reject("source-path-mismatch");
            continue;
        }
        let mut intermediates = Vec::new();
        let mut invalid = None;
        for (position, expected) in expected_intermediates.iter().enumerate() {
            let path = &child_path[..parent_path.len() + 1 + position];
            let Some(sm::Node::Element(element)) = node_at_path(root, path) else {
                invalid = Some("intervening-intrinsic");
                break;
            };
            if expanded_source_id(&element.id) != Some(expected.as_str()) {
                invalid = Some("source-path-mismatch");
                break;
            }
            if !inert_external_element(element) {
                invalid = Some("effectful-external-boundary");
                break;
            }
            if edge_or_motion.contains(expected.as_str()) {
                invalid = Some("effectful-external-boundary");
                break;
            }
            intermediates.push(sm::OmittedComponentAncestor {
                id: expected.clone(),
                tag: element.tag.clone(),
                module: element.module.clone(),
                package: element.package.clone(),
                location: element.location.clone(),
            });
        }
        if let Some(reason) = invalid {
            outcome.reject(reason);
            continue;
        }
        let endpoint_is_element =
            matches!(node_at_path(root, &parent_path), Some(sm::Node::Element(_)))
                && matches!(node_at_path(root, &child_path), Some(sm::Node::Element(_)));
        if !endpoint_is_element {
            outcome.reject("intervening-intrinsic");
            continue;
        }
        if let Some(sm::Node::Element(child)) = node_at_path_mut(root, &child_path) {
            child.omitted_component_ancestors.extend(intermediates);
        }
        if flatten_direct_chain(root, &parent_path, &child_path) {
            outcome.applied += 1;
        } else {
            outcome.reject("endpoint-ancestry-missing");
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_instance_ids_keep_the_complete_source_id() {
        assert_eq!(
            expanded_source_id("__dui-dom-instance/12#app/layout.tsx#Layout@0.0"),
            Some("app/layout.tsx#Layout@0.0")
        );
        assert_eq!(expanded_source_id("runtime-dom@1"), None);
    }

    #[test]
    fn direct_document_xpaths_are_strict_child_steps() {
        assert!(super::strict_prefix(&[0, 1], &[0, 1, 2]));
        assert!(!super::strict_prefix(&[0, 1], &[0, 1]));
    }
}
