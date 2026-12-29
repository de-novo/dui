//! GTK 4 setter calls. Paths are the gi-docgen method identifiers from
//! https://docs.gtk.org/gtk4/index.json. A single argument is the fact value,
//! paired arguments use the parameter names from the method documentation.
//! Resolve before looking up dependent properties, enums and child targets.
use super::*;
use crate::inputs::{INPUTS, Inputs};
use std::collections::BTreeMap;

mod arguments;
mod receivers;
#[cfg(test)]
mod tests;

pub(super) fn accepts(class: &str, owner: Option<&F>) -> bool {
    receivers::matches(class, owner)
}

// Only a registered method may use this spelling correspondence. Compare
// both defining inputs, including aliases such as TextView.justification.
fn property(inputs: &Inputs, path: &str) -> Option<(String, String)> {
    let (class, name) = path.split_once(".set_")?;
    let id = format!("GTK/{path}");
    let (_, registered, defining) = inputs.lookup(&id);
    if registered != id || defining == id {
        return None;
    }
    let key = if path == "Editable.set_alignment" {
        "Editable.xalign".into()
    } else {
        format!("{class}.{}", name.replace('_', "-"))
    };
    (inputs.lookup(&format!("GTK/{key}")).2 == defining).then_some((key, defining))
}

fn changes(inputs: &Inputs, fact: &F, path: &str) -> Option<Vec<F>> {
    let (class, _) = path.split_once(".set_")?;
    let failure = |reason| vec![obj([("problem", text(format!("{path}: {reason}")))])];
    if !accepts(class, fact.field("owner")) {
        return Some(failure("unverified GTK receiver"));
    }
    if fact.has("problem") {
        return Some(vec![obj([("problem", fact.at("problem").clone())])]);
    }
    if let Some((key, defining)) = property(inputs, path) {
        return Some(match arguments::single(fact, &key, &defining) {
            Some(change) => vec![change],
            None => vec![obj([
                ("path", text(key)),
                (
                    "problem",
                    text(format!("Invalid or missing argument of {path}")),
                ),
            ])],
        });
    }
    let target = match path {
        "Entry.set_attributes"
        | "Text.set_attributes"
        | "Label.set_attributes"
        | "Inscription.set_attributes" => "attributes",
        "FontChooser.set_font" => "font",
        "FontChooser.set_font_desc" | "FontDialogButton.set_font_desc" => "font-desc",
        "Widget.set_size_request"
        | "CellRenderer.set_alignment"
        | "CellRenderer.set_padding"
        | "CellRenderer.set_fixed_size" => {
            return Some(
                arguments::pair(fact, path)
                    .unwrap_or_else(|| failure("invalid or incomplete GTK arguments")),
            );
        }
        _ => return None,
    };
    let key = format!("{class}.{target}");
    let Some(value) = fact.field("value").filter(|_| !fact.has("unit")) else {
        return Some(failure("missing or dimensioned Pango argument"));
    };
    // Only the documented nullable attribute-list arguments can clear
    // the previous list. Omission is not an empty list.
    match (target, value) {
        ("attributes", F::Null) if class != "Entry" => {
            return Some(vec![obj([("path", text(key)), ("value", F::List(vec![]))])]);
        }
        ("attributes", F::List(_)) | ("font", F::Text(_)) => {}
        ("font-desc", F::Record(fields))
            if fields.iter().all(|(_, member)| !member.is_object()) => {}
        _ => return Some(failure("invalid Pango argument")),
    }
    Some(vec![obj([("path", text(key))])])
}

// A later call can clear a previous write even if the reset has no style
// of its own. Do not collapse independent parts, states or style resources.
pub(super) fn plan(entries: &F) -> Result<F> {
    let inputs = INPUTS.as_ref().map_err(Clone::clone)?;
    let mut plans: Vec<Vec<F>> = Vec::new();
    let mut by_target = BTreeMap::<_, Vec<(usize, usize, bool)>>::new();
    for (at, fact) in entries.items().iter().enumerate() {
        let path = fact.string("path").unwrap_or_default();
        let changes = changes(inputs, fact, path).unwrap_or_else(|| vec![F::Null]);
        for (i, change) in changes.iter().enumerate() {
            if path.is_empty() || (change.has("problem") && !change.has("path")) {
                continue;
            }
            let name = match change.string("path").unwrap_or(path) {
                // Two representations of the same chooser selection.
                "FontChooser.font-desc" => "FontChooser.font",
                name => name,
            };
            let key = (
                name.to_owned(),
                fact.string("on"),
                fact.string("state"),
                yes(fact, "styled"),
            );
            by_target
                .entry(key)
                .or_default()
                .push((at, i, change.has("path")));
        }
        plans.push(changes);
    }
    for writes in by_target.values() {
        if writes.len() > 1 && writes.iter().any(|w| w.2) {
            for &(at, i, _) in &writes[..writes.len() - 1] {
                plans[at][i] = F::Bool(false);
            }
        }
    }
    Ok(F::List(
        plans
            .into_iter()
            .map(|mut plan| {
                plan.retain(|item| *item != F::Bool(false) && !yes(item, "clear"));
                F::List(plan)
            })
            .collect(),
    ))
}
