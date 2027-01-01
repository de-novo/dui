//! Tint a widget from its declared inputs. Never read the value of a fact
//! that the rules did not select. A widget can include a cyclic tree.
use super::*;
pub(super) fn at_widget(platform: Js, widget: Js, around: Js) -> Outcome {
    let platforms = builtins::data("rules/input/app-tint.v1.json")?.field("platforms");
    let input = observations(platforms, platform, widget)?;
    if !truth(input) {
        return Ok(around);
    }
    let paths = input.field("paths");
    let given = or(member(widget, "facts")?, array());
    let mut selected = Vec::new();
    mapped(given, "(widget.facts ?? [])", "filter", |_, fact| {
        if includes(paths, destructured(fact, "path")?) {
            selected.push(fact)
        }
        Ok(NONE)
    })?;
    let facts = array();
    for fact in selected {
        let path = fact.field("path");
        append(
            facts,
            object([("path", path), ("value", fact.field("value"))]),
        )
    }
    let request = object([
        ("platform", platform),
        ("args", input.field("args")),
        ("facts", facts),
        ("said", around.field("said")),
    ]);
    let change = appearance(text("tint"), request)?;
    Ok(tinted(change, around))
}
/// The declared inputs of a tint, and nothing for a platform without them.
fn observations(rules: Js, platform: Js, widget: Js) -> Outcome {
    if !own(rules, platform) {
        return Ok(NONE);
    }
    let says = get(rules, platform).field("says");
    let args = fresh();
    for by in entries(says) {
        for name in entries(by.field("arguments")) {
            let source = member(widget, "arguments")?;
            if truth(source) && own(source, name) {
                set(args, name, get(source, name))
            }
        }
    }
    let paths = array();
    for by in entries(says) {
        for key in entries(by.field("facts")) {
            append(paths, key)
        }
    }
    Ok(object([("args", args), ("paths", paths)]))
}

/// What is around the widget after its own tint. Without one it stays the same record.
fn tinted(change: Js, around: Js) -> Js {
    if !truth(change) {
        return around;
    }
    if change.yes("reset") {
        return NONE;
    }
    let colors = change.field("colors");
    let ambient = around.field("colors");
    if change.yes("yields") {
        let result = copy(around);
        set(result, text("colors"), spread(colors, ambient));
        result
    } else {
        object([
            ("said", change.field("said")),
            ("colors", spread(ambient, colors)),
        ])
    }
}
