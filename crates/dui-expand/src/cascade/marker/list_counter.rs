//! The `list-item` counter value of every list item (CSS Lists 3 §4.4).

use super::counter_property::{CounterProperty, counter_property};
use super::snapshot::{
    DisplayState, ElementSnapshot, IndexedSnapshots, ancestor_display_states, display_states,
};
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

/// The counters of one element while its counter properties apply, with the first reason
/// that leaves their values unproven.
struct CounterScope<'a> {
    tree: &'a ElementTree,
    element: usize,
    display: DisplayState,
    counters: Vec<Counter>,
    unknown: Option<String>,
}

impl CounterScope<'_> {
    fn proven<T>(&mut self, result: Result<T, String>) -> Option<T> {
        result
            .map_err(|reason| {
                self.unknown.get_or_insert(reason);
            })
            .ok()
    }

    /// CSS Lists 3 §4.4.2. Every counter represented here is the one `list-item`
    /// counter name, so the innermost counter is simply the last stack entry.
    fn instantiate(&mut self, reversed: bool, value: i64) {
        if let Some(position) = self.counters.iter().rposition(|counter| {
            counter.origin == self.element
                || is_previous_sibling(self.tree, self.element, counter.origin)
        }) {
            self.counters.remove(position);
        }
        self.counters.push(Counter {
            origin: self.element,
            reversed,
            value,
        });
    }

    /// Changes the innermost counter, a new one when the element has none.
    fn update(&mut self, change: impl FnOnce(&Counter) -> i64) {
        if self.counters.is_empty() {
            self.instantiate(false, 0);
        }
        if let Some(counter) = self.counters.last_mut() {
            counter.value = change(counter);
        }
    }

    fn apply(&mut self, snapshot: Option<&ElementSnapshot>, states: &[DisplayState]) {
        let reset = counter_property(snapshot, "counter-reset", true, 0);
        let increment = counter_property(snapshot, "counter-increment", false, 1);
        let set = counter_property(snapshot, "counter-set", false, 0);
        for property in [&reset, &increment, &set] {
            if let Some(reason) = &property.unknown {
                self.unknown.get_or_insert_with(|| reason.clone());
            }
        }
        self.reset(&reset, states);
        self.increment(&increment);
        self.set(&set);
    }

    /// HTML's list semantics act as the user-agent counter rules shown in CSS Lists 3
    /// Appendix A. Any author counter-reset winner replaces the whole UA reset declaration
    /// for that element, even when it names only another counter.
    fn reset(&mut self, reset: &CounterProperty, states: &[DisplayState]) {
        let tag = self.tree.element(self.element).tag.as_str();
        if !reset.present && matches!(tag, "ol" | "ul") {
            self.reset_list(tag == "ol", states);
        } else if let Some(atom) = &reset.atom {
            if atom.reversed && !atom.explicit_value {
                self.unknown.get_or_insert_with(|| {
                    "a reversed list-item counter without an explicit initial value is not proven"
                        .to_owned()
                });
            } else {
                self.instantiate(atom.reversed, atom.value);
            }
        }
    }

    fn reset_list(&mut self, ordered: bool, states: &[DisplayState]) {
        let record = self.tree.element(self.element);
        let reversed = self.proven(reversed_present(record)).unwrap_or(false) && ordered;
        let start = self.proven(attr_integer(record, "start")).flatten();
        let initial = match (ordered, reversed, start) {
            (false, _, _) => Some(0),
            (true, false, start) => Some(start.unwrap_or(1) - 1),
            (true, true, Some(start)) => Some(start + 1),
            (true, true, None) if self.unknown.is_some() => None,
            (true, true, None) => {
                self.proven(reversed_dynamic_initial(self.tree, states, self.element))
            }
        };
        if let Some(initial) = initial {
            self.instantiate(reversed, initial);
        }
    }

    fn increment(&mut self, increment: &CounterProperty) {
        if let Some(atom) = &increment.atom {
            self.update(|counter| counter.value.saturating_add(atom.value));
        } else if self.display == DisplayState::ListItem {
            self.update(|counter| {
                let step = if counter.reversed { -1 } else { 1 };
                counter.value.saturating_add(step)
            });
        }
    }

    fn set(&mut self, set: &CounterProperty) {
        let record = self.tree.element(self.element);
        let value = if !set.present && record.tag == "li" {
            self.proven(attr_integer(record, "value")).flatten()
        } else {
            set.atom.as_ref().map(|atom| atom.value)
        };
        if let Some(value) = value {
            self.update(|_| value);
        }
    }

    fn list_item_value(&self) -> Result<i64, String> {
        if let Some(reason) = &self.unknown {
            return Err(reason.clone());
        }
        self.counters
            .last()
            .map(|counter| counter.value)
            .ok_or_else(|| "the list-item counter is not instantiated".to_owned())
    }
}

pub(super) fn counter_values(
    tree: &ElementTree,
    snapshots: &IndexedSnapshots<'_>,
) -> BTreeMap<usize, Result<i64, String>> {
    let mut out = BTreeMap::new();
    let mut after: Vec<Option<Vec<Counter>>> = vec![None; tree.elements.len()];
    let states = display_states(tree, snapshots);
    let (inside_display_none, inside_unknown_display) = ancestor_display_states(tree, &states);
    let mut unknown: Option<String> = None;
    for index in 0..tree.elements.len() {
        let display = states[index];
        if unknown.is_none() && (display == DisplayState::Unknown || inside_unknown_display[index])
        {
            unknown = Some("display evidence for counter processing is unproven".to_owned());
        }
        let mut scope = CounterScope {
            tree,
            element: index,
            display,
            counters: inherit_counters(tree, &after, index),
            unknown,
        };
        let without_counters = inside_display_none[index]
            || matches!(display, DisplayState::DisplayNone | DisplayState::Contents);
        if !without_counters {
            scope.apply(snapshots[index], &states);
        }
        if display == DisplayState::ListItem {
            out.insert(index, scope.list_item_value());
        }
        unknown = scope.unknown;
        after[index] = Some(scope.counters);
    }
    out
}
