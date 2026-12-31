//! A converted widget in the short form of the recorded cases.
use super::*;
pub(super) fn sans(v: Js, omit: &str) -> Js {
    let out = fresh();
    for k in entries(keys(v)) {
        if !equal(k, text(omit)) {
            define(out, k, get(v, k))
        }
    }
    out
}
pub(super) fn widget(platform: Js, input: Js) -> Outcome {
    let root = spread(object([("platform", platform)]), input);
    let location = object([
        ("file", text("app")),
        ("line", numeric(1.)),
        ("column", numeric(1.)),
    ]);
    set(root, text("location"), location);
    let result = actions::call("screen.screen", &[root, unstyled()])?;
    Ok(spread(short(result.field("node"))?, sans(result, "node")))
}
pub(super) fn short(node: Js) -> Outcome {
    if node.is("kind", "text") {
        let parts = mapped(node.field("parts"), |_, v| Ok(v.field("value")))?;
        return builtins::joined(parts);
    }
    // The children by their ids. A slot takes its own out, and the rest is the content.
    let mut left: Vec<(Js, Js)> = Vec::new();
    for child in entries(fallback(node.field("children"), array)) {
        let (id, child) = (child.field("id"), short(child)?);
        match left.iter_mut().find(|(known, _)| equal(*known, id)) {
            Some((_, known)) => *known = child,
            None => left.push((id, child)),
        }
    }
    let out = object([("tag", node.field("tag"))]);
    let control = node.field("control");
    if truth(control) {
        set(out, text("control"), sans(control, "slots"));
        let slots = control.field("slots");
        if truth(slots) {
            let mapped_slots = fresh();
            for k in entries(keys(slots)) {
                let child = |id| left.iter().find(|(known, _)| equal(*known, id));
                let shown = mapped(get(slots, k), |_, id| Ok(child(id).map_or(NONE, |v| v.1)))?;
                define(mapped_slots, k, shown)
            }
            set(out, text("slots"), mapped_slots);
            for k in entries(keys(slots)) {
                for id in entries(get(slots, k)) {
                    left.retain(|(known, _)| !equal(*known, id))
                }
            }
        }
    }
    let symbol = node.field("symbol");
    if truth(symbol) {
        let name = symbol.field("name");
        let value = if symbol.yes("glyph") {
            field_name(name, " of ", at(symbol.field("glyph").field("families"), 0))
        } else {
            name
        };
        set(out, text("symbol"), value)
    }
    let src = node.field("props").field("src");
    if truth(src) {
        set(out, text("image"), src.field("value"))
    }
    if node.yes("style") {
        let style = fresh();
        for row in entries(node.field("style")) {
            let value = row.field("value");
            define(
                style,
                row.field("property"),
                fallback(value.field("value"), || value),
            )
        }
        set(out, text("style"), style)
    }
    if !left.is_empty() {
        let content: Vec<_> = left.iter().map(|v| v.1).collect();
        set(out, text("content"), list(&content))
    }
    if node.yes("unresolvedStyle") {
        set(
            out,
            text("open"),
            mapped(node.field("unresolvedStyle"), |_, issue| {
                Ok(issue.field("reason"))
            })?,
        )
    }
    Ok(out)
}
