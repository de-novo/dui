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
/// More rows than any page shows. A larger number is a mistake in its source.
const MOST_ROWS: f64 = 65_536.;
/// Add the rows of a page that have no data. The answer is the new length.
fn fill(content: Js, count: Js, template: Js) -> Outcome {
    let count = as_number(count);
    if count > MOST_ROWS {
        let message = format!("{count} empty rows are too many");
        return Err(builtins::failure("RangeError", &message));
    }
    // A negative number and one that is none count as zero.
    for _ in 0..count as u32 {
        let row = object([
            ("control", copy(template.field("control"))),
            ("content", array()),
            ("platform", template.field("platform")),
        ]);
        append(content, row)
    }
    Ok(numeric(f64::from(length(content))))
}
pub(super) fn apply(op: &str, [a, b, c, _, _]: [Js; 5]) -> Outcome {
    match op {
        "parts" => parts(a),
        "fill" => fill(a, b, c),
        _ => act(op, a, b, c),
    }
}
