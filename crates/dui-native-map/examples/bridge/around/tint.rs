//! Tint a widget from its declared inputs. Never read the value of a fact
//! that the rules did not select. A widget can include a cyclic tree.
use super::*;
pub(super) fn at_widget(platform: Js, widget: Js, around: Js) -> Outcome {
    let platforms = builtins::data("rules/input/app-tint.v1.json")?.field("platforms");
    let input = enter("tint_observations", &[platforms, platform, widget])?;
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
    enter("tint_result", &[change, around])
}
