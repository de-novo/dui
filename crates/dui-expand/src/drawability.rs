//! How many nodes of an expanded model can be drawn.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn count_reason(counts: &mut BTreeMap<String, u64>, reason: &str) {
    *counts.entry(reason.to_owned()).or_insert(0) += 1;
}

fn count_unresolved_declarations(
    declarations: &[sm::StyleDeclaration],
    counts: &mut BTreeMap<String, u64>,
) {
    for declaration in declarations {
        if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
            count_reason(counts, reason);
        }
    }
}

fn count_node_drawability(
    node: &sm::Node,
    declarations: &mut BTreeMap<String, u64>,
    unmapped: &mut BTreeMap<String, u64>,
) {
    match node {
        sm::Node::Fragment(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Element(node) => {
            count_unresolved_declarations(&node.style, declarations);
            for entry in &node.unresolved_style {
                count_reason(unmapped, &entry.reason);
            }
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Layer(node) => {
            count_unresolved_declarations(&node.style, declarations);
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Instance(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Text(_) => {}
        sm::Node::Branch(node) => {
            for arm in &node.arms {
                for child in &arm.children {
                    count_node_drawability(child, declarations, unmapped);
                }
            }
        }
        sm::Node::List(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Outlet(_) => {}
        sm::Node::RenderFunction(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Invoke(_) => {}
        sm::Node::CreateElement(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Placeholder(_) => {}
    }
}

pub(crate) fn model_drawability_counts(
    model: &sm::SourceModel,
) -> (BTreeMap<String, u64>, BTreeMap<String, u64>) {
    let mut declarations = BTreeMap::new();
    let mut unmapped = BTreeMap::new();
    for component in &model.components {
        count_node_drawability(&component.root, &mut declarations, &mut unmapped);
    }
    if let Some(document_style) = &model.document_style {
        for classes in document_style.display_classes.values() {
            for class in classes {
                count_unresolved_declarations(
                    std::slice::from_ref(&class.declaration),
                    &mut declarations,
                );
            }
        }
        if let Some(root) = &document_style.root {
            count_unresolved_declarations(&root.style, &mut declarations);
        }
        if let Some(body) = &document_style.body {
            count_unresolved_declarations(&body.style, &mut declarations);
        }
    }
    (declarations, unmapped)
}
