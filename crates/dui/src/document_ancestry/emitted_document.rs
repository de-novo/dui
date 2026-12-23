//! Finds elements and their parents in an emitted HTML document.

use dui_core::html_parser::{HtmlDocument, HtmlNodeKind};
use std::collections::BTreeMap;

pub(super) fn document_xpaths(document: &HtmlDocument) -> BTreeMap<String, usize> {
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

pub(super) fn document_parents(document: &HtmlDocument) -> BTreeMap<usize, usize> {
    let mut parents = BTreeMap::new();
    for (index, node) in document.nodes.iter().enumerate() {
        for child in &node.children {
            parents.insert(*child, index);
        }
    }
    parents
}

pub(super) fn direct_document_xpath(parent: &str, child: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child[parent.len()..].starts_with('/')
        && !child[parent.len() + 1..].contains('/')
}
