//! `:target-current` (CSS Overflow 5): the scroll marker of a scroll marker group whose
//! target is the current one.
//!
//! A scroll marker here is an `a` element whose `href` is a fragment, inside an element whose
//! `scroll-target-group` is not `none`; it belongs to its nearest such group. Measured in
//! Chrome 161 with nothing scrolled:
//! - a link outside any group, a link that is not rendered and a link whose fragment names no
//!   element never match;
//! - a rendered link that is the only rendered marker of its group with a target matches, even
//!   when the target is not rendered or not in view;
//! - among several such markers the choice follows the targets' positions and the scroll
//!   range (when nothing can scroll, the last marker wins, also for targets at one position),
//!   which only layout knows, so the match stays unknown.
//!
//! Whether an element is a group comes from the rules that declare `scroll-target-group`
//! and from its inline style. It is known only when every declaration that may apply agrees
//! and each one surely applies; otherwise the match stays unknown.

use std::collections::{BTreeMap, BTreeSet};

use dui_core::source_model as sm;

use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Tri;
use super::rule_state::rule_state;
use crate::options::Viewport;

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

/// What the tree proves about scroll marker groups and fragment targets.
#[derive(Clone, Debug, Default)]
pub(super) struct ScrollMarkerFacts {
    /// Whether each element is a group; empty when no rule or inline style can make one.
    groups: Vec<Tri>,
    /// The `id` values present in the tree.
    ids: BTreeSet<String>,
    /// Whether an element may carry an `id` that is not known.
    ids_open: bool,
}

impl ScrollMarkerFacts {
    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    fn group(&self, index: usize) -> Tri {
        self.groups.get(index).copied().unwrap_or(Tri::No)
    }

    /// Whether an element with this `id` exists.
    fn target_exists(&self, name: &str) -> Tri {
        if self.ids.contains(name) {
            Tri::Yes
        } else if self.ids_open {
            Tri::Maybe
        } else {
            Tri::No
        }
    }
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
                None if tree.element(element).inline_style_possible => values.push(Tri::Maybe),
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

/// The fragment a link points at, when it is a scroll marker candidate.
fn fragment(tree: &ElementTree, index: usize) -> Option<Result<&str, ()>> {
    let element = tree.element(index);
    if element.tag != "a" {
        return None;
    }
    if element.unknown_attrs.contains("href") {
        return Some(Err(()));
    }
    match element.attrs.get("href") {
        Some(href) => href.strip_prefix('#').map(Ok),
        None if element.attrs_open => Some(Err(())),
        None => None,
    }
}

/// The nearest group around `index`, `Err` when an unknown one may be nearer.
fn group_of(tree: &ElementTree, index: usize) -> Result<Option<usize>, ()> {
    let mut at = tree.element(index).parent;
    while let Some(parent) = at {
        match tree.scroll_markers.group(parent) {
            Tri::Yes => return Ok(Some(parent)),
            Tri::Maybe => return Err(()),
            Tri::No => {}
        }
        at = tree.element(parent).parent;
    }
    Ok(None)
}

/// Whether the element at `index` is a rendered marker of its group with a target.
fn candidate(tree: &ElementTree, index: usize) -> Tri {
    let target = match fragment(tree, index) {
        None => return Tri::No,
        Some(Err(())) => Tri::Maybe,
        Some(Ok(name)) => tree.scroll_markers.target_exists(name),
    };
    target.and(tree.element(index).rendered)
}

/// The other markers of `group` that may compete with `own`; nested groups keep theirs.
fn rivals(tree: &ElementTree, group: usize, own: usize) -> Tri {
    let mut state = Tri::No;
    for &child in &tree.element(group).children {
        match tree.scroll_markers.group(child) {
            Tri::Yes => continue,
            Tri::Maybe => state = state.or(Tri::Maybe),
            Tri::No => {}
        }
        if child != own {
            state = state.or(candidate(tree, child));
        }
        if tree.element(child).children_unknown {
            state = state.or(Tri::Maybe);
        }
        state = state.or(rivals(tree, child, own));
        if state == Tri::Yes {
            break;
        }
    }
    state
}

/// Whether the element at `index` matches `:target-current`.
pub(super) fn state(tree: &ElementTree, index: usize) -> Tri {
    if fragment(tree, index).is_none() {
        return Tri::No;
    }
    let group = match group_of(tree, index) {
        Ok(None) => return Tri::No,
        Ok(Some(group)) => group,
        Err(()) => return Tri::Maybe,
    };
    match candidate(tree, index) {
        Tri::No => return Tri::No,
        Tri::Maybe => return Tri::Maybe,
        Tri::Yes => {}
    }
    if tree.element(group).children_unknown {
        return Tri::Maybe;
    }
    match rivals(tree, group, index) {
        Tri::No => Tri::Yes,
        Tri::Maybe | Tri::Yes => Tri::Maybe,
    }
}
