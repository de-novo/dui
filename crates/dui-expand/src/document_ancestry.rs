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
    let scope = ProofScope {
        values,
        settled_execution,
        edge_or_motion: model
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
            .collect(),
        files: model
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect(),
    };
    for proof in &model.document_ancestry {
        if route.as_deref() != Some(proof.route.as_str()) {
            continue;
        }
        match scope.apply(root, proof) {
            Ok(()) => outcome.applied += 1,
            Err(reason) => outcome.reject(reason),
        }
    }
    outcome
}

/// What a proof has to agree with.
struct ProofScope<'a> {
    values: &'a InputValues,
    settled_execution: bool,
    edge_or_motion: BTreeSet<&'a str>,
    files: BTreeMap<&'a str, &'a str>,
}

impl ProofScope<'_> {
    /// Removes the external components between the two proven elements, or says why the proof
    /// cannot be used.
    fn apply(
        &self,
        root: &mut sm::Node,
        proof: &sm::DocumentAncestryProof,
    ) -> Result<(), &'static str> {
        self.check_state(proof)?;
        self.check_build_inputs(proof)?;
        let (parent, child) = endpoint_paths(root, proof)?;
        let intermediates = self.omitted_ancestors(root, proof, &parent, &child)?;
        let is_element =
            |path: &[usize]| matches!(node_at_path(root, path), Some(sm::Node::Element(_)));
        if !is_element(&parent) || !is_element(&child) {
            return Err("intervening-intrinsic");
        }
        if let Some(sm::Node::Element(child)) = node_at_path_mut(root, &child) {
            child.omitted_component_ancestors.extend(intermediates);
        }
        if flatten_direct_chain(root, &parent, &child) {
            Ok(())
        } else {
            Err("endpoint-ancestry-missing")
        }
    }

    fn check_state(&self, proof: &sm::DocumentAncestryProof) -> Result<(), &'static str> {
        if self.settled_execution {
            return Err("settled-execution");
        }
        if self.values.state.as_deref() != Some(proof.initial_state.as_str()) {
            return Err("state-mismatch");
        }
        if !self.values.slots.is_empty() || !self.values.expressions.is_empty() {
            return Err("state-values-unproven");
        }
        Ok(())
    }

    fn check_build_inputs(&self, proof: &sm::DocumentAncestryProof) -> Result<(), &'static str> {
        let inputs = &proof.build.inputs;
        let distinct: BTreeSet<&str> = inputs.iter().map(|input| input.path.as_str()).collect();
        let current = inputs.len() == self.files.len()
            && distinct.len() == inputs.len()
            && inputs.iter().all(|input| {
                self.files.get(input.path.as_str()).copied() == Some(input.sha256.as_str())
            });
        if current {
            Ok(())
        } else {
            Err("stale-build-input")
        }
    }

    /// The inert external components between the endpoints, exactly as the source names them.
    fn omitted_ancestors(
        &self,
        root: &sm::Node,
        proof: &sm::DocumentAncestryProof,
        parent: &[usize],
        child: &[usize],
    ) -> Result<Vec<sm::OmittedComponentAncestor>, &'static str> {
        let position = |id: &str| proof.source_instance_path.iter().position(|it| it == id);
        let expected = position(&proof.parent.element)
            .zip(position(&proof.child.element))
            .and_then(|(parent, child)| proof.source_instance_path.get(parent + 1..child))
            .filter(|expected| expected.len() == child.len().saturating_sub(parent.len() + 1))
            .ok_or("source-path-mismatch")?;
        expected
            .iter()
            .enumerate()
            .map(|(position, expected)| {
                let path = &child[..parent.len() + 1 + position];
                let Some(sm::Node::Element(element)) = node_at_path(root, path) else {
                    return Err("intervening-intrinsic");
                };
                if expanded_source_id(&element.id) != Some(expected.as_str()) {
                    return Err("source-path-mismatch");
                }
                if !inert_external_element(element)
                    || self.edge_or_motion.contains(expected.as_str())
                {
                    return Err("effectful-external-boundary");
                }
                Ok(sm::OmittedComponentAncestor {
                    id: expected.clone(),
                    tag: element.tag.clone(),
                    module: element.module.clone(),
                    package: element.package.clone(),
                    location: element.location.clone(),
                })
            })
            .collect()
    }
}

/// Where the only occurrence of the parent and of the child inside it are.
fn endpoint_paths(
    root: &sm::Node,
    proof: &sm::DocumentAncestryProof,
) -> Result<(Vec<usize>, Vec<usize>), &'static str> {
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
        return Err("missing-endpoint-occurrence");
    }
    let ([parent], [child]) = (parents.as_slice(), children.as_slice()) else {
        return Err("ambiguous-endpoint-occurrence");
    };
    if !strict_prefix(parent, child) {
        return Err("endpoint-ancestry-missing");
    }
    Ok((parent.clone(), child.clone()))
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
