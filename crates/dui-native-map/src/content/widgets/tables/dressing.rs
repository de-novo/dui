//! Move only recognized row decorations to slots and numbers. The content
//! reader must still report an unknown background, line or tint by name.
use super::{
    F, appearance, field, list, mark, merge, numbers, one, pair, present, pushed, text, word,
};

pub(super) const KEYS: [&str; 7] = [
    "listRowBackground",
    "listRowSeparator",
    "listRowSeparatorEdges",
    "listRowSeparatorTint",
    "listRowSeparatorTintEdges",
    "separatorStart",
    "separatorEnd",
];

pub(super) fn inherited(outer: &F, given: &F) -> F {
    let mut result = merge(outer, &F::Null);
    for key in ["listRowSeparator", "listRowSeparatorTint"] {
        if field(given, key).is_some() {
            result.assign(&format!("{key}Edges"), None)
        }
    }
    for k in KEYS {
        if let Some(v) = field(given, k) {
            result.put(k, v.clone())
        }
    }
    result
}

fn sides(value: Option<&F>) -> Option<Vec<&'static str>> {
    let all = text("all");
    let mut out = vec![];
    for edge in list(value.unwrap_or(&all)) {
        let names: &[&str] = match word(edge) {
            "all" | "vertical" => &["above", "below"],
            "top" => &["above"],
            "bottom" => &["below"],
            _ => return None,
        };
        for &name in names {
            if !out.contains(&name) {
                out.push(name)
            }
        }
    }
    Some(out)
}

pub(super) fn apply(row: &mut F, said: &F) {
    if !row.has("control") || said.pairs().is_empty() {
        return;
    }
    let mut slots = merge(row.at("slots"), &F::Null);
    let mut facts = F::object([]);
    let mut unread = vec![];
    let behind = said.at("listRowBackground");
    if present(behind) {
        if let Some(view) = appearance::ground(behind, &F::Null) {
            slots.put("background", one(view))
        } else {
            unread.push(text("listRowBackground"))
        }
    }
    if let Some(line) = field(said, "listRowSeparator") {
        if word(line) == "hidden"
            && let Some(edges) = sides(field(said, "listRowSeparatorEdges"))
        {
            for edge in edges {
                mark(&mut facts, &format!("no-line-{edge}"))
            }
        } else if !matches!(word(line), "automatic" | "visible") {
            unread.push(text("listRowSeparator"))
        }
    }
    for (key, name) in [
        ("separatorStart", "line-start"),
        ("separatorEnd", "line-end"),
    ] {
        if let Some(v) = said.field(key).filter(|v| v.number().is_some()) {
            facts.put(name, v.clone())
        }
    }
    let mut control = row.at("control").clone();
    numbers(&mut control, &facts);
    row.put("control", control);
    row.put("slots", slots);
    let tint = said.at("listRowSeparatorTint");
    if present(tint) {
        if let (Some(color), Some(edges)) = (
            appearance::tint(tint),
            sides(field(said, "listRowSeparatorTintEdges")),
        ) {
            let mut tints = F::object([]);
            for edge in edges {
                tints.put(edge, color.clone())
            }
            if !tints.pairs().is_empty() {
                row.put("tints", tints)
            }
        } else {
            unread.push(text("listRowSeparatorTint"))
        }
    }
    for name in unread {
        pushed(row, "unread", name)
    }
}

pub(super) fn lines(rows: &mut [F]) {
    for i in 0..rows.len() {
        let color = rows[i]
            .at("tints")
            .field("below")
            .or_else(|| rows.get(i + 1)?.at("tints").field("above"))
            .cloned();
        rows[i].assign("tints", None);
        if let Some(color) = color {
            pushed(&mut rows[i], "declares", pair("rowDividerColor", color))
        }
    }
}
