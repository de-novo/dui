//! Combines separately expanded components into one model.

use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn unique_id(base: &str, used: &BTreeSet<String>) -> String {
    if !used.contains(base) {
        return base.to_owned();
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{base}#{index}");
        if !used.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

pub(super) fn merge_style_evidence(
    target: &mut Vec<sm::ScreenStyleEvidence>,
    incoming: Vec<sm::ScreenStyleEvidence>,
    valid_screens: &BTreeSet<String>,
) {
    let mut by_screen: BTreeMap<String, sm::ScreenStyleEvidence> = BTreeMap::new();
    for entry in target.drain(..) {
        if valid_screens.contains(&entry.screen) {
            by_screen.insert(entry.screen.clone(), entry);
        }
    }
    for entry in incoming {
        if !valid_screens.contains(&entry.screen) {
            continue;
        }
        let slot =
            by_screen
                .entry(entry.screen.clone())
                .or_insert_with(|| sm::ScreenStyleEvidence {
                    screen: entry.screen.clone(),
                    observed: Vec::new(),
                    readable_stylesheets: Vec::new(),
                    unreadable_stylesheets: Vec::new(),
                });
        for kind in entry.observed {
            if !slot.observed.contains(&kind) {
                slot.observed.push(kind);
            }
        }
        for sheet in entry.readable_stylesheets {
            if !slot.readable_stylesheets.contains(&sheet) {
                slot.readable_stylesheets.push(sheet);
            }
        }
        for sheet in entry.unreadable_stylesheets {
            if !slot.unreadable_stylesheets.contains(&sheet) {
                slot.unreadable_stylesheets.push(sheet);
            }
        }
    }
    *target = by_screen.into_values().collect();
}
