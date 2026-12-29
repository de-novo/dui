//! A single reader handles the whole table, including hidden columns and
//! descendants. Only framing and scrolling have separate preparation steps.
use super::*;

fn read(action: &str, value: Js) -> Outcome {
    transfer(object([("tables", text(action))]), value)
}
fn parts(widget: Js) -> Outcome {
    let class = fallback(widget.field("type"), || text(""));
    let (rule, _) = catalog::rules(widget.field("platform"), class, text(""))?;
    if !truth(rule) {
        return Ok(widget);
    }
    if rule.yes("$frame") {
        return call("windows.framed", &[widget, rule.field("$frame")]);
    }
    let placed = if rule.yes("$scroll") {
        call("windows.scrolled", &[widget, rule.field("$scroll")])?
    } else {
        widget
    };
    let read_by = [
        "$passes",
        "$gathers",
        "$rows",
        "$list",
        "$titles",
        "$sections",
    ];
    if read_by.iter().any(|name| rule.yes(name)) {
        read("parts", placed)
    } else {
        Ok(placed)
    }
}
fn act(op: &str, found: Js, value: Js, context: Js) -> Outcome {
    let name = context.field("name");
    let given = context.field("given");
    // Direct arguments already travel in the ordered record. A page of
    // computed rows, on the other hand, is supplied by the caller.
    let source = if name != NONE && equal(required(given, name)?, value) {
        object([("name", name)])
    } else {
        object([("value", value)])
    };
    let request = object([
        ("platform", context.field("platform")),
        ("rule", context.field("rule")),
        ("arguments", given),
    ]);
    let result = read(op, spread(request, source))?;
    if result.yes("missing") {
        return Err(missing(result.field("missing")));
    }
    push_slots(found, result.field("slots"));
    assign(found.field("numbers"), result.field("numbers"));
    let states = result.field("states");
    if length(states) > 0 {
        if absent(found.field("states")) {
            set(found, text("states"), array())
        }
        extend(found.field("states"), states)
    }
    let variant = result.field("variant");
    if variant != NONE {
        set(found, text("variant"), variant)
    }
    Ok(if result.yes("ok") { NONE } else { no() })
}
/// The rows of a page that have no data. The host enforces its own limits on
/// the length of an array and on the number of arguments of a call.
fn fill(content: Js, count: Js, template: Js) -> Outcome {
    let sizes = object([("length", count)]);
    let rows = builtins::method(builtins::global("Array"), "from", &[sizes])?;
    for i in 0..length(rows) {
        let row = object([
            ("control", copy(template.field("control"))),
            ("content", array()),
            ("platform", template.field("platform")),
        ]);
        set(rows, numeric(f64::from(i)), row)
    }
    builtins::apply(content.field("push"), content, rows)
}
pub(super) fn apply(op: &str, [a, b, c, _, _]: [Js; 5]) -> Outcome {
    match op {
        "parts" => parts(a),
        "fill" => fill(a, b, c),
        _ => act(op, a, b, c),
    }
}
