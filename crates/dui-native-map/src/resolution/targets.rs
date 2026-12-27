//! Plan a root and its part/state declaration lists from source positions.
//! Opaque SDK values, callbacks and model objects stay with their owner.
use super::{F, flag, pos, text};
use crate::inputs::declarations::defining_rule;
use dui_core::source_model::{Highlight, StyleProperty};
use serde::{Deserialize, de::value::StrDeserializer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Default, Eq, Ord, PartialEq, PartialOrd)]
struct Target<'a> {
    on: Option<&'a str>,
    state: Option<&'a str>,
}

impl<'a> Target<'a> {
    fn of(row: &'a F) -> Self {
        Self {
            on: row.string("on"),
            state: row.string("state"),
        }
    }

    fn encloses(self, other: Self) -> bool {
        self != other
            && self.state.is_none_or(|state| other.state == Some(state))
            && self.on.is_none_or(|parent| {
                other.on.is_some_and(|on| {
                    on == parent
                        || on
                            .strip_prefix(parent)
                            .is_some_and(|suffix| suffix.starts_with('/'))
                })
            })
    }
}

#[derive(Default)]
struct Group {
    ready: Vec<F>,
    direct: Vec<F>,
    derived: Vec<F>,
}

pub(super) fn targets(v: &F) -> Option<F> {
    let root = Target::default();
    let mut groups = vec![(root, Group::default())];
    let mut slots = BTreeMap::from([(root, 0)]);
    fn key(row: &F) -> (Option<&str>, Target<'_>) {
        (row.string("input"), Target::of(row))
    }
    // An explicitly set input replaces the corresponding style resource
    // only on this target. Keep the source order of enclosing facts.
    let direct = v
        .items()
        .iter()
        .filter(|r| !flag(r, "styled"))
        .map(key)
        .collect::<BTreeSet<_>>();
    let mut retained = Vec::new();
    for (index, row) in v.items().iter().enumerate() {
        if flag(row, "styled") && direct.contains(&key(row)) {
            continue;
        }
        let target = Target::of(row);
        let slot = slots.entry(target).or_insert_with(|| {
            groups.push((target, Group::default()));
            groups.len() - 1
        });
        let at = pos(index)?;
        retained.push((target, at.clone()));
        let group = &mut groups[*slot].1;
        if flag(row, "model") {
            group.ready.push(at);
        } else if super::declared(row, "derived") == Some(&F::Bool(true)) {
            group.derived.push(at);
        } else {
            group.direct.push(at);
        }
    }
    Some(F::List(
        groups
            .into_iter()
            .map(|(target, mut group)| {
                let outer = retained
                    .iter()
                    .filter(|(other, _)| other.encloses(target))
                    .map(|(_, at)| at.clone())
                    .collect();
                group.direct.append(&mut group.derived);
                let mut item = F::object([
                    ("ready", F::List(group.ready)),
                    ("facts", F::List(group.direct)),
                    ("outer", F::List(outer)),
                ]);
                if let Some(on) = target.on {
                    item.put("on", text(on));
                }
                if let Some(state) = target.state {
                    item.put("state", text(state));
                }
                item
            })
            .collect(),
    ))
}

/// Compose modifiers run outside in, and SwiftUI modifiers run inside out.
/// A single box fits the chain only if the size and padding groups are disjoint.
pub(super) fn box_sizing(v: &F) -> Option<F> {
    let mut chain: Vec<_> = v
        .items()
        .iter()
        .enumerate()
        .filter_map(|(i, input)| {
            let rule = defining_rule(input.text()?)?;
            Some((
                i,
                rule.rest.get("box")?.text()?,
                rule.rest.get("modifier")?.text()?,
            ))
        })
        .collect();
    if chain.first()?.2 == "inner-first" {
        chain.reverse();
    }
    let first = |kind: &str| chain.iter().position(|entry| entry.1 == kind);
    let last = |kind: &str| chain.iter().rposition(|entry| entry.1 == kind);
    let size = first("size")?;
    let mut output = F::object([("index", pos(chain[size].0)?)]);
    let value = if last("size")? < first("padding")? {
        "border-box"
    } else if last("padding")? < size {
        "content-box"
    } else {
        output.put(
            "reason",
            text("Size and padding modifiers interleave, so neither box holds the size"),
        );
        return Some(output);
    };
    output.put(
        "value",
        F::object([("kind", text("keyword")), ("value", text(value))]),
    );
    Some(output)
}

/// Use the same list of applicable properties as the versioned model.
/// A declined property keeps the originating declaration's diagnostic.
pub(super) fn highlights(v: &F) -> Option<F> {
    let mut out = Vec::new();
    for part in v.items() {
        if part.string("on") != Some("selectedText") {
            out.push(F::Null);
            continue;
        }
        let mut reasons = Vec::new();
        for item in part.at("properties").items() {
            let name = item.text()?;
            let property =
                StyleProperty::deserialize(StrDeserializer::<serde::de::value::Error>::new(name));
            reasons.push(if property.is_ok_and(Highlight::styles) {
                F::Null
            } else {
                text(&format!(
                    "{name} does not apply to the highlight of selected text"
                ))
            });
        }
        out.push(F::object([
            ("when", F::object([("highlight", text("selection"))])),
            ("reasons", F::List(reasons)),
        ]));
    }
    Some(F::List(out))
}

#[cfg(test)]
mod tests;
