//! Element states that pseudo-classes ask for: attributes, position among siblings, disabled and
//! focus.

use crate::cascade::element_tree::{
    AutofocusEvidence, ElementRecord, ElementTree, MAX_SELECTOR_DEPTH,
};
use crate::cascade::evidence::Tri;
use dui_core::source_model as sm;

pub(in crate::cascade) fn attr_state(
    element: &ElementRecord,
    selector: &sm::CssAttributeSelector,
) -> Tri {
    let name = selector.name.to_ascii_lowercase();
    if element.unknown_attrs.contains(&name) {
        return Tri::Maybe;
    }
    let Some(actual) = element.attrs.get(&name) else {
        return if element.attrs_open {
            Tri::Maybe
        } else {
            Tri::No
        };
    };
    let Some(operator) = selector.operator else {
        return Tri::Yes;
    };
    let expected = selector.value.as_deref().unwrap_or("");
    let (actual_text, expected_text) = if selector.case_insensitive {
        (actual.to_ascii_lowercase(), expected.to_ascii_lowercase())
    } else {
        (actual.clone(), expected.to_owned())
    };
    let matched = match operator {
        sm::CssAttributeOperator::Equals => actual_text == expected_text,
        sm::CssAttributeOperator::Includes => {
            !expected_text.is_empty()
                && actual_text
                    .split_ascii_whitespace()
                    .any(|part| part == expected_text)
        }
        sm::CssAttributeOperator::DashMatch => {
            actual_text == expected_text
                || actual_text
                    .strip_prefix(&expected_text)
                    .is_some_and(|rest| rest.starts_with('-'))
        }
        sm::CssAttributeOperator::Prefix => {
            !expected_text.is_empty() && actual_text.starts_with(&expected_text)
        }
        sm::CssAttributeOperator::Suffix => {
            !expected_text.is_empty() && actual_text.ends_with(&expected_text)
        }
        sm::CssAttributeOperator::Substring => {
            !expected_text.is_empty() && actual_text.contains(&expected_text)
        }
    };
    if matched { Tri::Yes } else { Tri::No }
}

pub(super) fn sibling_position(
    tree: &ElementTree,
    index: usize,
    of_type: bool,
) -> Option<(usize, usize)> {
    let element = tree.element(index);
    let parent = element.parent?;
    let siblings = &tree.element(parent).children;
    let tag = &element.tag;
    let filtered: Vec<usize> = siblings
        .iter()
        .copied()
        .filter(|sibling| !of_type || &tree.element(*sibling).tag == tag)
        .collect();
    let position = filtered.iter().position(|sibling| *sibling == index)? + 1;
    Some((position, filtered.len()))
}

pub(super) fn nth_matches(
    position: usize,
    count: usize,
    argument: &str,
    last: bool,
) -> Option<bool> {
    let position = if last {
        count.checked_add(1)?.checked_sub(position)?
    } else {
        position
    };
    let compact = argument
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact == "odd" {
        return Some(position % 2 == 1);
    }
    if compact == "even" {
        return Some(position % 2 == 0);
    }
    if let Ok(exact) = compact.parse::<isize>() {
        return Some(exact > 0 && position as isize == exact);
    }
    let (a_part, b_part) = compact.split_once('n')?;
    let a = match a_part {
        "" | "+" => 1isize,
        "-" => -1isize,
        value => value.parse().ok()?,
    };
    let b = if b_part.is_empty() {
        0isize
    } else {
        b_part.parse().ok()?
    };
    if a == 0 {
        return Some(b > 0 && position as isize == b);
    }
    let delta = position as isize - b;
    Some(delta % a == 0 && delta / a >= 0)
}

pub(in crate::cascade) fn attr_presence_state(element: &ElementRecord, name: &str) -> Tri {
    if element.attrs.contains_key(name) {
        Tri::Yes
    } else if element.unknown_attrs.contains(name) || element.attrs_open {
        Tri::Maybe
    } else {
        Tri::No
    }
}

fn disabled_state(element: &ElementRecord) -> Tri {
    attr_presence_state(element, "disabled")
}

/// Whether an element around a control disables it: a fieldset, except for what is in its
/// first legend (HTML §4.10.19.5), or the option group of an option (§4.10.10).
pub(super) fn disabled_by_ancestor(tree: &ElementTree, index: usize) -> Tri {
    let element = tree.element(index);
    if element.tag == "option" {
        return element
            .parent
            .map(|parent| tree.element(parent))
            .filter(|parent| parent.tag == "optgroup")
            .map_or(Tri::No, |parent| attr_presence_state(parent, "disabled"));
    }
    if !matches!(
        element.tag.as_str(),
        "button" | "input" | "select" | "textarea" | "fieldset"
    ) {
        return Tri::No;
    }
    let mut state = Tri::No;
    let mut inside = index;
    while let Some(ancestor) = tree.element(inside).parent {
        let record = tree.element(ancestor);
        if record.tag == "fieldset" {
            let first_legend = record
                .children
                .iter()
                .find(|child| tree.element(**child).tag == "legend");
            if first_legend != Some(&inside) {
                state = state.or(attr_presence_state(record, "disabled"));
            }
        }
        inside = ancestor;
    }
    state
}

pub(in crate::cascade) fn focusable_state(tree: &ElementTree, index: usize) -> Tri {
    let element = tree.element(index);
    let hidden_input = element.tag == "input"
        && element
            .attrs
            .get("type")
            .is_some_and(|value| value.eq_ignore_ascii_case("hidden"));
    if hidden_input {
        return Tri::No;
    }
    if element.unknown_attrs.contains("type") {
        return Tri::Maybe;
    }
    let contenteditable = if let Some(value) = element.attrs.get("contenteditable") {
        if value.eq_ignore_ascii_case("false") {
            Tri::No
        } else {
            Tri::Yes
        }
    } else {
        attr_presence_state(element, "contenteditable")
    };
    let interactive = match element.tag.as_str() {
        "input" | "select" | "textarea" | "button" => Tri::Yes,
        "a" | "area" => attr_presence_state(element, "href"),
        "audio" | "video" => attr_presence_state(element, "controls"),
        "iframe" => Tri::Yes,
        "summary" => Tri::Maybe,
        _ => attr_presence_state(element, "tabindex").or(contenteditable),
    };
    let mut blocked = disabled_by_ancestor(tree, index);
    let mut current = Some(index);
    while let Some(ancestor) = current {
        let record = tree.element(ancestor);
        match attr_presence_state(record, "inert") {
            Tri::Yes => return Tri::No,
            Tri::Maybe => blocked = blocked.or(Tri::Maybe),
            Tri::No => {}
        }
        current = record.parent;
    }
    interactive
        .and(disabled_state(element).not())
        .and(element.rendered)
        .and(blocked.not())
}

pub(in crate::cascade) fn autofocus_presence(element: &ElementRecord) -> Tri {
    attr_presence_state(element, "autofocus")
}

fn autofocus_evidence(tree: &ElementTree, index: usize) -> &AutofocusEvidence {
    &tree.autofocus.get_or_init(|| {
        // Candidates are in document order. An earlier possible target
        // makes a later definite candidate uncertain, not definitely absent.
        let mut earlier = Tri::No;
        tree.elements
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let present = autofocus_presence(record);
                let candidate = if earlier == Tri::Yes || present == Tri::No {
                    Tri::No
                } else {
                    present.and(focusable_state(tree, i))
                };
                let target = candidate.and(earlier.not());
                earlier = earlier.or(candidate);
                AutofocusEvidence {
                    target,
                    subtree: Default::default(),
                }
            })
            .collect()
    })[index]
}

fn autofocus_target_state(tree: &ElementTree, index: usize) -> Tri {
    autofocus_evidence(tree, index).target
}

pub(in crate::cascade) fn subtree_autofocus_state(
    tree: &ElementTree,
    index: usize,
    depth: usize,
) -> Tri {
    if depth > MAX_SELECTOR_DEPTH {
        return Tri::Maybe;
    }
    // A selector entered near the recursion limit must not borrow a
    // shallower lookup's answer about descendants it cannot inspect.
    let evidence = autofocus_evidence(tree, index);
    *evidence.subtree[depth].get_or_init(|| {
        let element = tree.element(index);
        let mut state = evidence.target;
        for child in &element.children {
            if state == Tri::Yes {
                break;
            }
            state = state.or(subtree_autofocus_state(tree, *child, depth + 1));
        }
        if state != Tri::Yes && element.children_unknown {
            Tri::Maybe
        } else {
            state
        }
    })
}

fn descendants(tree: &ElementTree, index: usize, out: &mut Vec<usize>, depth: usize) {
    if depth > 64 {
        return;
    }
    for child in &tree.element(index).children {
        out.push(*child);
        descendants(tree, *child, out, depth + 1);
    }
}

fn next_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let parent = tree.element(index).parent?;
    let siblings = &tree.element(parent).children;
    let position = siblings.iter().position(|sibling| *sibling == index)?;
    siblings.get(position + 1).copied()
}

fn following_siblings(tree: &ElementTree, index: usize) -> Vec<usize> {
    let Some(parent) = tree.element(index).parent else {
        return Vec::new();
    };
    let siblings = &tree.element(parent).children;
    siblings
        .iter()
        .position(|sibling| *sibling == index)
        .map(|position| siblings[position + 1..].to_vec())
        .unwrap_or_default()
}

pub(super) fn relative_positions(
    tree: &ElementTree,
    index: usize,
    combinator: sm::CssCombinator,
) -> Vec<usize> {
    match combinator {
        sm::CssCombinator::Child => tree.element(index).children.clone(),
        sm::CssCombinator::Descendant => {
            let mut positions = Vec::new();
            descendants(tree, index, &mut positions, 0);
            positions
        }
        sm::CssCombinator::AdjacentSibling => next_sibling(tree, index).into_iter().collect(),
        sm::CssCombinator::GeneralSibling => following_siblings(tree, index),
    }
}

pub(in crate::cascade) fn focus_state(tree: &ElementTree, index: usize) -> Tri {
    autofocus_target_state(tree, index)
}
