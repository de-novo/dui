//! The document around a screen and the proof of its ancestors.

use super::check::Check;
use super::scope::{StaticNodeInfo, StaticNodeKind, retain_static_node};
use super::text::{app_relative_path, lowercase_sha256, schema_relative_path};
use crate::source_model::document_ancestry::DocumentAncestryProof;
use crate::source_model::tree::Element;
use std::collections::{BTreeMap, BTreeSet};

fn document_xpath(value: &str) -> bool {
    if !value.starts_with('/') || value.len() == 1 {
        return false;
    }
    value.split('/').skip(1).all(|segment| {
        let Some(open) = segment.find('[') else {
            return false;
        };
        let tag = &segment[..open];
        let index = &segment[open..];
        !tag.is_empty()
            && tag
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
            && index.starts_with('[')
            && index.ends_with(']')
            && index[1..index.len() - 1].len() <= 8
            && !index[1..index.len() - 1].is_empty()
            && index[1..index.len() - 1]
                .bytes()
                .all(|byte| byte.is_ascii_digit())
            && !index[1..index.len() - 1].starts_with('0')
    })
}

fn direct_document_xpath(parent: &str, child: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child[parent.len()..].starts_with('/')
        && !child[parent.len() + 1..].contains('/')
}

pub(super) fn concrete_route_path(route: &str) -> bool {
    route.starts_with('/')
        && !route.contains(['*', '#', '?'])
        && !route.split('/').any(|segment| segment.starts_with(':'))
}

fn intrinsic_document_endpoint(element: &Element) -> bool {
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

fn inert_external_component(element: &Element) -> bool {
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

fn static_element_chain<'a>(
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

/// The static elements from a component root to the child endpoint of a proof.
struct ElementPath<'m> {
    chain: Vec<&'m str>,
    /// Position of the parent endpoint in the chain.
    parent: usize,
    infos: &'m BTreeMap<&'m str, StaticNodeInfo<'m>>,
}

impl<'m> ElementPath<'m> {
    fn child(&self) -> usize {
        self.chain.len() - 1
    }

    fn between(&self) -> &[&'m str] {
        &self.chain[self.parent + 1..self.child()]
    }
}

impl<'a> Check<'a> {
    pub(super) fn document_ancestry(&mut self) {
        let model = self.model;
        let files: BTreeMap<&str, &str> = model
            .files
            .iter()
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let mut infos_by_component = BTreeMap::new();
        for component in &model.components {
            let mut infos = BTreeMap::new();
            retain_static_node(&component.root, None, &mut infos);
            infos_by_component.insert(component.id.as_str(), infos);
        }
        let mut prior_key: Option<(String, String, String)> = None;
        for (index, proof) in model.document_ancestry.iter().enumerate() {
            let pointer = format!("/documentAncestry/{index}");
            self.document_ancestry_proof(
                &pointer,
                proof,
                &files,
                &infos_by_component,
                &mut prior_key,
            );
        }
    }

    fn document_ancestry_proof(
        &mut self,
        pointer: &str,
        proof: &DocumentAncestryProof,
        files: &BTreeMap<&str, &str>,
        infos_by_component: &BTreeMap<&str, BTreeMap<&str, StaticNodeInfo<'_>>>,
        prior_key: &mut Option<(String, String, String)>,
    ) {
        self.ancestry_build(pointer, proof, files);
        self.ancestry_endpoints(pointer, proof);
        let key = (
            proof.route.clone(),
            proof.parent.element.clone(),
            proof.child.element.clone(),
        );
        if let Some(prior) = prior_key
            && *prior >= key
        {
            let message = if *prior == key {
                "duplicate document ancestry proof".to_owned()
            } else {
                "document ancestry proofs must sort by route, parent and child".to_owned()
            };
            self.error(pointer, message);
        }
        *prior_key = Some(key);

        let Some(path) = self.ancestry_element_path(pointer, proof, infos_by_component) else {
            return;
        };
        self.ancestry_path_elements(pointer, proof, &path);
        for id in path.between() {
            if self.model.edges.iter().any(|edge| edge.from == *id)
                || self.model.motion.iter().any(|motion| motion.target == *id)
                || self
                    .model
                    .animations
                    .iter()
                    .any(|animation| animation.target == *id)
            {
                self.error(
                    format!("{pointer}/sourceInstancePath"),
                    format!("boundary {id:?} has edge or motion semantics and cannot be omitted"),
                );
            }
        }
    }

    fn ancestry_build_inputs(
        &mut self,
        pointer: &str,
        proof: &DocumentAncestryProof,
        files: &BTreeMap<&str, &str>,
    ) {
        for (input_index, input) in proof.build.inputs.iter().enumerate() {
            let input_pointer = format!("{pointer}/{input_index}");
            if !schema_relative_path(&input.path) {
                self.error(
                    format!("{input_pointer}/path"),
                    "invalid project-relative input path",
                );
            }
            if !lowercase_sha256(&input.sha256) {
                self.error(
                    format!("{input_pointer}/sha256"),
                    "expected a lowercase SHA-256 hex digest",
                );
            }
            match files.get(input.path.as_str()) {
                Some(sha256) if *sha256 == input.sha256 => {}
                Some(_) => self.error(
                    input_pointer,
                    "input digest does not match the source model file bytes",
                ),
                None => self.error(input_pointer, "input is not part of the source model files"),
            }
        }
        for (input_index, pair) in proof.build.inputs.windows(2).enumerate() {
            if let [left, right] = pair
                && left.path >= right.path
            {
                let message = if left.path == right.path {
                    format!("duplicate build input {:?}", right.path)
                } else {
                    format!(
                        "build inputs must sort by path at index {}",
                        input_index + 1
                    )
                };
                self.error(pointer, message);
            }
        }
    }

    fn ancestry_build(
        &mut self,
        pointer: &str,
        proof: &DocumentAncestryProof,
        files: &BTreeMap<&str, &str>,
    ) {
        if !app_relative_path(&proof.app) {
            self.error(
                format!("{pointer}/app"),
                "invalid project-relative app path",
            );
        }
        if !concrete_route_path(&proof.route) {
            self.error(
                format!("{pointer}/route"),
                "route must be a concrete route path starting with `/`",
            );
        }
        self.non_empty(format!("{pointer}/initialState"), &proof.initial_state);
        if !schema_relative_path(&proof.output) {
            self.error(
                format!("{pointer}/output"),
                "invalid project-relative output path",
            );
        }
        if !lowercase_sha256(&proof.document_sha256) {
            self.error(
                format!("{pointer}/documentSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        if !lowercase_sha256(&proof.build.id_sha256) {
            self.error(
                format!("{pointer}/build/idSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        if !lowercase_sha256(&proof.build.mapping_sha256) {
            self.error(
                format!("{pointer}/build/mappingSha256"),
                "expected a lowercase SHA-256 hex digest",
            );
        }
        self.ancestry_build_inputs(&format!("{pointer}/build/inputs"), proof, files);
    }

    fn ancestry_endpoints(&mut self, pointer: &str, proof: &DocumentAncestryProof) {
        for (name, endpoint) in [("parent", &proof.parent), ("child", &proof.child)] {
            self.non_empty(format!("{pointer}/{name}/element"), &endpoint.element);
            if !document_xpath(&endpoint.document) {
                self.error(
                    format!("{pointer}/{name}/document"),
                    "expected an occurrence XPath such as /html[1]/body[1]",
                );
            }
        }
        if proof.document_path.len() != 2
            || proof.document_path[0] != proof.parent.document
            || proof.document_path[1] != proof.child.document
            || !direct_document_xpath(&proof.parent.document, &proof.child.document)
        {
            self.error(
                format!("{pointer}/documentPath"),
                "a direct edge must contain exactly the parent then child document occurrences",
            );
        }
        if proof.source_instance_path.is_empty()
            || proof
                .source_instance_path
                .iter()
                .collect::<BTreeSet<_>>()
                .len()
                != proof.source_instance_path.len()
        {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "must be a non-empty path without repeated elements",
            );
        }
    }

    /// The static element path that joins the endpoints, or `None` after an error.
    fn ancestry_element_path<'m>(
        &mut self,
        pointer: &str,
        proof: &'m DocumentAncestryProof,
        infos_by_component: &'m BTreeMap<&str, BTreeMap<&'m str, StaticNodeInfo<'m>>>,
    ) -> Option<ElementPath<'m>> {
        let mut selected = None;
        for (component_id, infos) in infos_by_component {
            if infos.contains_key(proof.parent.element.as_str())
                || infos.contains_key(proof.child.element.as_str())
            {
                if selected.is_some() {
                    self.error(
                        format!("{pointer}/sourceInstancePath"),
                        "endpoint elements must not span component definitions",
                    );
                }
                selected = Some((*component_id, infos));
            }
        }
        let Some((component_id, infos)) = selected else {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "endpoint elements do not exist in the source model",
            );
            return None;
        };
        if !infos.contains_key(proof.parent.element.as_str())
            || !infos.contains_key(proof.child.element.as_str())
        {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "both endpoints must belong to the same component definition",
            );
            return None;
        }
        let component = self.model.component(component_id)?;
        let chain = static_element_chain(infos, component.root.id(), &proof.child.element);
        let Some(chain) = chain else {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "the child endpoint has no statically present element-only path from the component root",
            );
            return None;
        };
        let expected: Vec<&str> = proof
            .source_instance_path
            .iter()
            .map(String::as_str)
            .collect();
        if chain != expected {
            self.error(
                format!("{pointer}/sourceInstancePath"),
                "must equal the complete static element path from the component root to the child endpoint",
            );
            return None;
        }
        let Some(parent_index) = chain
            .iter()
            .position(|id| *id == proof.parent.element.as_str())
        else {
            self.error(
                format!("{pointer}/parent/element"),
                "the parent endpoint is outside the child endpoint's static element path",
            );
            return None;
        };
        let child_index = chain.len() - 1;
        if parent_index >= child_index {
            self.error(
                format!("{pointer}/parent/element"),
                "the parent endpoint must precede the child endpoint",
            );
            return None;
        }
        Some(ElementPath {
            chain,
            parent: parent_index,
            infos,
        })
    }

    fn ancestry_path_elements(
        &mut self,
        pointer: &str,
        proof: &DocumentAncestryProof,
        path: &ElementPath<'_>,
    ) {
        let child_index = path.child();
        let mut required_files = BTreeSet::new();
        for (chain_index, id) in path.chain.iter().enumerate() {
            let Some(info) = path.infos.get(id) else {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "path element does not exist in the same component",
                );
                continue;
            };
            let Some(element) = info.element else {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "every path step must be an element",
                );
                continue;
            };
            required_files.insert(element.location.file.as_str());
            if chain_index == path.parent || chain_index == child_index {
                if !intrinsic_document_endpoint(element) {
                    self.error(
                        format!("{pointer}/sourceInstancePath/{chain_index}"),
                        "document ancestry endpoints must be intrinsic elements",
                    );
                }
            } else if chain_index > path.parent
                && chain_index < child_index
                && !inert_external_component(element)
            {
                self.error(
                    format!("{pointer}/sourceInstancePath/{chain_index}"),
                    "only inert external component boundaries may intervene in a proven direct edge",
                );
            }
        }
        for file in required_files {
            if !proof.build.inputs.iter().any(|input| input.path == file) {
                self.error(
                    format!("{pointer}/build/inputs"),
                    format!(
                        "proof-critical source file {file:?} is not bound into the build inputs"
                    ),
                );
            }
        }
    }
}
