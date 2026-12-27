//! A view orders its own assignments. No order is known between distinct
//! views. The host retains opaque arguments and the identity of each fact.
use super::{F, obj, text};
use std::collections::{BTreeMap, btree_map::Entry};

fn member(path: &str) -> Option<&'static str> {
    let ("UIKit" | "AppKit", name) = path.split_once(".NSLayoutConstraint.")? else {
        return None;
    };
    match name {
        "constant" => Some("c"),
        "priority" => Some("priority"),
        "isActive" => Some("isActive"),
        _ => None,
    }
}

struct Write<'a> {
    source: &'a F,
    argument: &'a F,
}

/// Each group contains the setters of one view in source order. Target
/// handles compare by identity, even if two names stringify identically.
pub(in crate::placement) fn settings(views: &F) -> F {
    let mut order = Vec::new();
    let mut selected: BTreeMap<_, Option<Write>> = BTreeMap::new();
    let mut accepted = Vec::new();
    for view in views.items() {
        let mut local = BTreeMap::new();
        for setter in view.items() {
            let Some(name) = setter.string("path").and_then(member) else {
                continue;
            };
            let Some(key) = setter.string("target") else {
                continue;
            };
            let source = setter.at("source");
            let argument = setter.at("argument");
            accepted.push(source.clone());
            let entry = (key, name);
            if !selected.contains_key(&entry) && !local.contains_key(&entry) {
                order.push(entry);
            }
            local.insert(entry, Write { source, argument });
        }
        for (key, write) in local {
            match selected.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert(Some(write));
                }
                Entry::Occupied(mut slot) => {
                    // A third, matching setter cannot resolve a previous conflict.
                    let same = slot
                        .get()
                        .as_ref()
                        .is_some_and(|old| old.argument == write.argument);
                    slot.insert(same.then_some(write));
                }
            }
        }
    }

    let mut targets = BTreeMap::new();
    for (key, name) in order {
        let row = targets.entry(key).or_insert_with(|| obj([]));
        if let Some(write) = &selected[&(key, name)] {
            let action = obj([
                ("source", write.source.clone()),
                ("inheritUnit", F::Bool(!write.argument.has("unit"))),
            ]);
            row.put(name, action);
        } else {
            row.put("problem", text("Several views set the same member of this constraint, in an order that is not known"));
        }
    }
    obj([
        ("accepted", F::List(accepted)),
        (
            "targets",
            F::Record(
                targets
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v))
                    .collect(),
            ),
        ),
    ])
}

fn end_of_name(c: char) -> bool {
    // ECMAScript WhiteSpace + LineTerminator, as used by the source host.
    matches!(c, ',' | '.' | ')' | '\u{feff}') || (c.is_whitespace() && c != '\u{85}')
}

fn replace_names(mut rule: &str, ids: &BTreeMap<&str, &str>) -> F {
    let mut out = String::with_capacity(rule.len());
    let mut missing = Vec::new();
    while let Some((before, rest)) = rule.split_once('#') {
        out.push_str(before);
        out.push('#');
        let (name, tail) = rest.split_at(rest.find(end_of_name).unwrap_or(rest.len()));
        if !name.is_empty() {
            if let Some(id) = ids.get(name) {
                out.push_str(id);
            } else {
                missing.push(name);
            }
        }
        rule = tail;
    }
    if missing.is_empty() {
        out.push_str(rule);
        text(out)
    } else {
        obj([(
            "reason",
            text(format!(
                "A constraint names {}, which is no view beside this one",
                missing.join(" and ")
            )),
        )])
    }
}

pub(in crate::placement) fn model_names(v: &F) -> F {
    let ids = v
        .at("ids")
        .items()
        .iter()
        .filter_map(|pair| {
            let [source, dest] = pair.items() else {
                return None;
            };
            Some((source.text()?, dest.text()?))
        })
        .collect();
    F::List(
        v.at("rules")
            .items()
            .iter()
            .map(|rule| rule.text().map_or(F::Null, |s| replace_names(s, &ids)))
            .collect(),
    )
}
