//! The `list-item` counter value of every list item (CSS Lists 3 §4.4).

use super::counter_property::counter_property;
use super::snapshot::{DisplayState, IndexedSnapshots, ancestor_display_states, display_states};
use crate::cascade::element_tree::{ElementRecord, ElementTree};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
struct Counter {
    origin: usize,
    reversed: bool,
    value: i64,
}

fn previous_sibling(tree: &ElementTree, index: usize) -> Option<usize> {
    let parent = tree.element(index).parent?;
    let siblings = &tree.element(parent).children;
    let position = siblings.iter().position(|sibling| *sibling == index)?;
    position.checked_sub(1).map(|previous| siblings[previous])
}

fn is_previous_sibling(tree: &ElementTree, index: usize, candidate: usize) -> bool {
    if candidate == index || tree.element(index).parent != tree.element(candidate).parent {
        return false;
    }
    let Some(parent) = tree.element(index).parent else {
        return false;
    };
    let siblings = &tree.element(parent).children;
    let Some(position) = siblings.iter().position(|sibling| *sibling == index) else {
        return false;
    };
    siblings
        .iter()
        .position(|sibling| *sibling == candidate)
        .is_some_and(|candidate_position| candidate_position < position)
}

/// CSS Lists 3 §4.4.2. Every counter represented here is the one `list-item`
/// counter name, so the innermost counter is simply the last stack entry.
fn instantiate_counter(
    tree: &ElementTree,
    counters: &mut Vec<Counter>,
    element: usize,
    reversed: bool,
    value: i64,
) {
    if let Some(position) = counters.iter().rposition(|counter| {
        counter.origin == element || is_previous_sibling(tree, element, counter.origin)
    }) {
        counters.remove(position);
    }
    counters.push(Counter {
        origin: element,
        reversed,
        value,
    });
}

fn counter_index_or_insert(
    tree: &ElementTree,
    counters: &mut Vec<Counter>,
    element: usize,
) -> usize {
    if let Some(index) = counters.len().checked_sub(1) {
        return index;
    }
    instantiate_counter(tree, counters, element, false, 0);
    counters.len() - 1
}

/// CSS Lists 3 §4.4.1. Copy the parent's counters, add the preceding sibling's
/// counter only when the parent copy has no counter of the same name, then take
/// values from the immediately preceding element in tree order. This module
/// tracks only `list-item`, so a non-empty stack is already a same-name hit.
fn inherit_counters(
    tree: &ElementTree,
    after: &[Option<Vec<Counter>>],
    index: usize,
) -> Vec<Counter> {
    let Some(parent) = tree.element(index).parent else {
        return Vec::new();
    };
    let mut counters = after[parent].clone().unwrap_or_default();
    if let Some(sibling) = previous_sibling(tree, index)
        && let Some(sibling_counters) = after[sibling].as_ref()
    {
        for counter in sibling_counters {
            if counters.is_empty() {
                counters.push(counter.clone());
            }
        }
    }
    if let Some(source_index) = index.checked_sub(1)
        && let Some(value_source) = after[source_index].as_ref()
    {
        for source in value_source {
            if let Some(counter) = counters
                .iter_mut()
                .find(|counter| counter.origin == source.origin)
            {
                counter.value = source.value;
            }
        }
    }
    counters
}

fn attr_integer(record: &ElementRecord, name: &str) -> Result<Option<i64>, String> {
    if record.attrs_open || record.unknown_attrs.contains(name) {
        return Err(format!("HTML {name} attribute evidence is unproven"));
    }
    let Some(raw) = record.attrs.get(name) else {
        return Ok(None);
    };
    raw.trim()
        .parse::<i64>()
        .map(Some)
        .map_err(|_| format!("HTML {name} attribute is not a proven integer"))
}

fn reversed_present(record: &ElementRecord) -> Result<bool, String> {
    if record.attrs_open || record.unknown_attrs.contains("reversed") {
        return Err("HTML reversed attribute evidence is unproven".to_owned());
    }
    Ok(record.attrs.contains_key("reversed"))
}

fn nested_list_or_count_items(
    tree: &ElementTree,
    states: &[DisplayState],
    index: usize,
    root: usize,
    inside_display_none: bool,
    count: &mut i64,
    nested: &mut bool,
) -> Result<(), String> {
    for child in &tree.element(index).children {
        let record = tree.element(*child);
        let child_inside_display_none =
            inside_display_none || states[*child] == DisplayState::DisplayNone;
        if *child != root && matches!(record.tag.as_str(), "ol" | "ul") {
            if !child_inside_display_none {
                *nested = true;
            }
            continue;
        }
        if !child_inside_display_none && states[*child] == DisplayState::ListItem {
            *count += 1;
        }
        nested_list_or_count_items(
            tree,
            states,
            *child,
            root,
            child_inside_display_none,
            count,
            nested,
        )?;
    }
    Ok(())
}

fn reversed_dynamic_initial(
    tree: &ElementTree,
    states: &[DisplayState],
    index: usize,
) -> Result<i64, String> {
    let mut count = 0i64;
    let mut nested = false;
    nested_list_or_count_items(tree, states, index, index, false, &mut count, &mut nested)?;
    if nested {
        return Err("reversed list counters inside nested list scopes are not proven".to_owned());
    }
    // CSS Lists 3 §4.4.2: each automatic +1 increment contributes its negation
    // to the dynamic initial value, followed by one last nonzero increment.
    Ok(count + 1)
}

pub(super) fn counter_values(
    tree: &ElementTree,
    snapshots: &IndexedSnapshots<'_>,
) -> BTreeMap<usize, Result<i64, String>> {
    let mut out = BTreeMap::new();
    let mut after: Vec<Option<Vec<Counter>>> = vec![None; tree.elements.len()];
    let states = display_states(tree, snapshots);
    let (inside_display_none, inside_unknown_display) = ancestor_display_states(tree, &states);
    let mut inherited_unknown: Option<String> = None;
    for index in 0..tree.elements.len() {
        let mut counters = inherit_counters(tree, &after, index);

        let record = tree.element(index);
        let snapshot = snapshots[index];
        let display = states[index];
        let mut unknown = inherited_unknown.clone();
        if (display == DisplayState::Unknown || inside_unknown_display[index]) && unknown.is_none()
        {
            unknown = Some("display evidence for counter processing is unproven".to_owned());
        }
        let counter_effects_suppressed = inside_display_none[index]
            || matches!(display, DisplayState::DisplayNone | DisplayState::Contents);
        if !counter_effects_suppressed {
            let reset = counter_property(snapshot, "counter-reset", true, 0);
            let increment = counter_property(snapshot, "counter-increment", false, 1);
            let set = counter_property(snapshot, "counter-set", false, 0);
            for property in [&reset, &increment, &set] {
                if unknown.is_none()
                    && let Some(reason) = &property.unknown
                {
                    unknown = Some(reason.clone());
                }
            }

            // HTML's list semantics act as the user-agent counter rules shown in
            // CSS Lists 3 Appendix A. Any author counter-reset winner replaces the
            // whole UA reset declaration for that element, even when it names only
            // another counter.
            if !reset.present && matches!(record.tag.as_str(), "ol" | "ul") {
                let reversed = match reversed_present(record) {
                    Ok(value) => value,
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                        false
                    }
                };
                let start = match attr_integer(record, "start") {
                    Ok(value) => value,
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                        None
                    }
                };
                let initial = if record.tag == "ol" && reversed {
                    if let Some(start) = start {
                        Some(start + 1)
                    } else if unknown.is_none() {
                        match reversed_dynamic_initial(tree, &states, index) {
                            Ok(value) => Some(value),
                            Err(reason) => {
                                unknown = Some(reason);
                                None
                            }
                        }
                    } else {
                        None
                    }
                } else if record.tag == "ol" {
                    Some(start.unwrap_or(1) - 1)
                } else {
                    Some(0)
                };
                if let Some(initial) = initial {
                    instantiate_counter(
                        tree,
                        &mut counters,
                        index,
                        record.tag == "ol" && reversed,
                        initial,
                    );
                }
            } else if let Some(atom) = reset.atom {
                if atom.reversed && !atom.explicit_value {
                    if unknown.is_none() {
                        unknown = Some(
                            "a reversed list-item counter without an explicit initial value is not proven"
                                .to_owned(),
                        );
                    }
                } else {
                    instantiate_counter(tree, &mut counters, index, atom.reversed, atom.value);
                }
            }

            if display == DisplayState::ListItem {
                if let Some(atom) = increment.atom {
                    let at = counter_index_or_insert(tree, &mut counters, index);
                    counters[at].value = counters[at].value.saturating_add(atom.value);
                } else {
                    let at = counter_index_or_insert(tree, &mut counters, index);
                    let step = if counters[at].reversed { -1 } else { 1 };
                    counters[at].value = counters[at].value.saturating_add(step);
                }
            } else if let Some(atom) = increment.atom {
                let at = counter_index_or_insert(tree, &mut counters, index);
                counters[at].value = counters[at].value.saturating_add(atom.value);
            }

            if !set.present && record.tag == "li" {
                match attr_integer(record, "value") {
                    Ok(Some(value)) => {
                        let at = counter_index_or_insert(tree, &mut counters, index);
                        counters[at].value = value;
                    }
                    Ok(None) => {}
                    Err(reason) => {
                        if unknown.is_none() {
                            unknown = Some(reason);
                        }
                    }
                }
            } else if let Some(atom) = set.atom {
                let at = counter_index_or_insert(tree, &mut counters, index);
                counters[at].value = atom.value;
            }
        }
        if display == DisplayState::ListItem {
            out.insert(
                index,
                if let Some(reason) = &unknown {
                    Err(reason.clone())
                } else if let Some(counter) = counters.last() {
                    Ok(counter.value)
                } else {
                    Err("the list-item counter is not instantiated".to_owned())
                },
            );
        }
        inherited_unknown = unknown;
        after[index] = Some(counters);
    }
    out
}
