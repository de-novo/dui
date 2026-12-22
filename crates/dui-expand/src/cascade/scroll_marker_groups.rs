//! Finds the scroll marker groups of a tree.
//!
//! Whether an element is a group comes from the rules that declare `scroll-target-group`
//! and from its inline style. It is known only when every declaration that may apply agrees
//! and each one surely applies; otherwise the match stays unknown.

use super::element_ctx::ElementCascadeCtx;
use super::element_tree::{ElementTree, ScrollMarkerFacts};
use super::evidence::Tri;
use super::rule_state::rule_state;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

const PROPERTY: &str = "scroll-target-group";

fn from_bool(value: bool) -> Tri {
    if value { Tri::Yes } else { Tri::No }
}

/// Whether a `scroll-target-group` value makes a group; a value that is not a keyword stays
/// unknown.
fn makes_group(value: &sm::StyleValue) -> Tri {
    match value {
        sm::StyleValue::Keyword { value } => from_bool(!value.eq_ignore_ascii_case("none")),
        _ => Tri::Maybe,
    }
}

/// The value one declaration gives.
fn declared(declaration: &sm::BuiltCssDeclaration) -> Option<Tri> {
    declaration
        .longhands
        .iter()
        .find(|longhand| longhand.css_property == PROPERTY)
        .map(|longhand| makes_group(&longhand.value))
}

/// The scroll marker facts of the tree.
pub(super) fn facts(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> ScrollMarkerFacts {
    let groups = groups(root, table, tree, viewport, color_scheme);
    if groups.is_empty() {
        return ScrollMarkerFacts::default();
    }
    ScrollMarkerFacts {
        groups,
        ids: tree
            .elements
            .iter()
            .filter_map(|element| element.attrs.get("id").cloned())
            .collect(),
        ids_open: tree
            .elements
            .iter()
            .any(|element| element.attrs_open || element.unknown_attrs.contains("id")),
    }
}

/// Whether each element of the tree is a scroll marker group.
fn groups(
    root: &sm::Node,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Vec<Tri> {
    let declaring: Vec<(usize, &sm::BuiltCssRule, Tri, bool)> = table
        .rules
        .iter()
        .enumerate()
        .flat_map(|(index, rule)| {
            rule.declarations.iter().filter_map(move |declaration| {
                Some((index, rule, declared(declaration)?, declaration.important))
            })
        })
        .collect();
    let mut inline = BTreeMap::new();
    collect_inline(root, tree, &mut inline);
    if declaring.is_empty() && inline.is_empty() {
        return Vec::new();
    }
    (0..tree.elements.len())
        .map(|element| {
            let mut values = Vec::new();
            let mut important = false;
            for &(index, rule, value, is_important) in &declaring {
                let (state, _) = rule_state(
                    rule,
                    index,
                    ElementCascadeCtx {
                        table,
                        tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                );
                match state {
                    Tri::No => continue,
                    Tri::Maybe => values.push(Tri::Maybe),
                    Tri::Yes => values.push(value),
                }
                important |= is_important;
            }
            match inline.get(&element) {
                Some(&value) if !important => return value,
                Some(&value) => values.push(value),
                None if tree.element(element).inline_possible.style => values.push(Tri::Maybe),
                None => {}
            }
            // Agreement of every declaration that may apply decides without ordering them.
            match values.split_first() {
                None => Tri::No,
                Some((&first, rest)) if first != Tri::Maybe && rest.iter().all(|v| *v == first) => {
                    first
                }
                Some(_) => Tri::Maybe,
            }
        })
        .collect()
}

fn collect_inline(node: &sm::Node, tree: &ElementTree, out: &mut BTreeMap<usize, Tri>) {
    let sm::Node::Element(element) = node else {
        return;
    };
    let value = element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == sm::StyleProperty::ScrollMarkers)
        .map(|declaration| makes_group(&declaration.value));
    if let (Some(value), Some(&index)) = (value, tree.by_id.get(&element.id)) {
        out.insert(index, value);
    }
    for child in &element.children {
        collect_inline(child, tree, out);
    }
}
