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

use super::element_tree::ElementTree;
use super::evidence::Tri;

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
