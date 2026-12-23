//! Finds elements and their parents in an emitted HTML document.

use super::mapping_artifact::ArtifactProof;
use dui_core::html_parser::{HtmlDocument, HtmlNodeKind, HtmlRecovery, parse_with_recovery};
use std::collections::BTreeMap;

/// An emitted document whose elements are found by XPath.
pub(super) struct EmittedDocument {
    document: HtmlDocument,
    xpaths: BTreeMap<String, usize>,
    parents: BTreeMap<usize, usize>,
}

impl EmittedDocument {
    pub(super) fn parse(html: &str) -> Result<Self, String> {
        let (document, recovery) = parse_with_recovery(html);
        if !matches!(
            recovery,
            HtmlRecovery::None | HtmlRecovery::RedundantDataAttributes
        ) {
            return Err(
                "route document requires structural recovery, so no ancestry proof is complete"
                    .into(),
            );
        }
        Ok(Self {
            xpaths: document_xpaths(&document),
            parents: document_parents(&document),
            document,
        })
    }

    /// The parent and child elements of the single document edge a proof asserts.
    pub(super) fn direct_edge(&self, proof: &ArtifactProof) -> Result<(usize, usize), String> {
        let (parent, child) = (&proof.parent.document, &proof.child.document);
        if proof.document_path.len() != 2
            || proof.document_path[0] != *parent
            || proof.document_path[1] != *child
            || !direct_document_xpath(parent, child)
        {
            return Err("document ancestry proof does not assert one direct document edge".into());
        }
        let ends = (self.xpaths.get(parent), self.xpaths.get(child));
        let (Some(&parent), Some(&child)) = ends else {
            return Err(
                "document ancestry endpoint occurrence is absent from the emitted document".into(),
            );
        };
        if self.parents.get(&child) != Some(&parent) {
            return Err("document ancestry endpoints are not direct parent and child in the emitted document".into());
        }
        Ok((parent, child))
    }

    pub(super) fn tag(&self, element: usize) -> Option<&str> {
        self.document.nodes[element].tag()
    }
}

fn document_xpaths(document: &HtmlDocument) -> BTreeMap<String, usize> {
    fn child_paths(document: &HtmlDocument, index: usize, path: &str) -> Vec<(usize, String)> {
        let mut ordinals: BTreeMap<&str, usize> = BTreeMap::new();
        let mut out = Vec::new();
        for child in &document.nodes[index].children {
            let Some(tag) = document.nodes[*child].tag() else {
                continue;
            };
            let ordinal = ordinals.entry(tag).or_insert(0);
            *ordinal += 1;
            out.push((*child, format!("{path}/{tag}[{ordinal}]")));
        }
        out
    }

    let mut out = BTreeMap::new();
    let Some((root, _)) = document
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| matches!(node.kind, HtmlNodeKind::Document))
    else {
        return out;
    };
    let mut pending: Vec<(usize, String)> =
        child_paths(document, root, "").into_iter().rev().collect();
    while let Some((index, path)) = pending.pop() {
        out.insert(path.clone(), index);
        pending.extend(child_paths(document, index, &path).into_iter().rev());
    }
    out
}

fn document_parents(document: &HtmlDocument) -> BTreeMap<usize, usize> {
    let mut parents = BTreeMap::new();
    for (index, node) in document.nodes.iter().enumerate() {
        for child in &node.children {
            parents.insert(*child, index);
        }
    }
    parents
}

fn direct_document_xpath(parent: &str, child: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child[parent.len()..].starts_with('/')
        && !child[parent.len() + 1..].contains('/')
}
