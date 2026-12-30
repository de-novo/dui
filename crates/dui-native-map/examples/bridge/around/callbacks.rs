//! Rules that read what a callback of the application returned.
use super::*;
use crate::observations::Observation;
use serde_json::Value as V;

pub(super) fn tables() -> Js {
    rules(
        "callbacks",
        NONE,
        &["callback", "callbackPlace", "notchedBar"],
    )
}
pub(super) fn apply(held: Js, context: Js) -> Outcome {
    let c = Context(context);
    match string_value(at(held, 0)).as_str() {
        "callback" => result(c),
        "callbackPlace" => point(c),
        _ => notch(c),
    }
}
fn message(plan: &V, key: &str) -> Js {
    text(plan[key].as_str().unwrap_or_default())
}
fn unknown(path: Js, plan: &V) -> Outcome {
    Err(missing(add(path, message(plan, "error"))))
}
fn result(c: Context) -> Outcome {
    let (rule, like) = (c.field("rule"), c.field("like"));
    let fact = c.last();
    let value = fact.field("value");
    if null(value) {
        return Ok(fresh());
    }
    let present = has(value, text("result"));
    let result = if present { value.field("result") } else { NONE };
    let each = rule.yes("each");
    let wraps = rule.yes("as") && !null(result);
    let plan = Observation::Callback {
        present,
        each,
        array: is_array(result),
        wrap: wraps,
    }
    .reply();
    if plan["error"].is_string() {
        return unknown(fact.field("path"), &plan);
    }
    let gives = rule.field("gives");
    if !each {
        let result = if wraps {
            let out = fresh();
            define(out, rule.field("as"), result);
            out
        } else {
            result
        };
        return Ok(object([("gives", list(&[pair(like, gives, result)?]))]));
    }
    let axis = fallback(single(c.field("near"), message(&plan, "near"))?, || {
        rule.field("axis")
    });
    if !truth(axis) {
        return Err(missing(message(&plan, "missing")));
    }
    let name = add(js_string(rule.field("each")), text("-"));
    let gives = mapped(result, "result", "map", |i, item| {
        let place = object([
            ("on", add(name, text(&(i + 1).to_string()))),
            ("unit", text("dp")),
        ]);
        triple(like, get(gives, axis), item, place)
    })?;
    Ok(object([("gives", gives)]))
}
fn point(c: Context) -> Outcome {
    let fact = c.last();
    let value = fact.field("value");
    if null(value) {
        return Ok(fresh());
    }
    let result = value.field("result");
    let gives = js_string(c.rule("gives"));
    let plan = Observation::Point {
        path: string_value(gives),
        valid: finite(result.field("dx")) && finite(result.field("dy")),
    }
    .reply();
    let Some(rows) = plan.as_array() else {
        return unknown(fact.field("path"), &plan);
    };
    let out = array();
    for row in rows {
        let value = result.field(row["field"].as_str().unwrap_or_default());
        let unit = object([("unit", message(row, "unit"))]);
        append(
            out,
            triple(c.field("like"), message(row, "path"), value, unit)?,
        )
    }
    Ok(object([("gives", out)]))
}
/// The bar of the application with the notch for its button.
fn notch(c: Context) -> Outcome {
    let (rule, around) = (c.field("rule"), c.field("around"));
    let shape = builtins::wire(object([
        ("kind", text("$fields")),
        ("value", c.last().field("value")),
    ]))?;
    if null(shape) {
        return Ok(fresh());
    }
    let size = pair(around, rule.field("bar"), text("the size of the bar"))?;
    let area = if shape.is("type", "CircularNotchedRectangle") || shape.yes("guest") {
        pair(
            around,
            rule.field("button"),
            text("the place of the floating button in the bar"),
        )?
    } else {
        builtins::nil()
    };
    let margin = text("notchMargin");
    let near = single(c.field("near"), margin)?;
    let path = builtins::answer(object([
        ("drawing", text("notchedBar")),
        ("value", list(&[shape, size, area, near])),
    ]))?;
    if is_string(path) {
        return Err(missing(path));
    }
    single(c.field("take"), margin)?;
    let bar = pair(c.field("like"), rule.field("gives"), path)?;
    Ok(object([("gives", list(&[bar]))]))
}
