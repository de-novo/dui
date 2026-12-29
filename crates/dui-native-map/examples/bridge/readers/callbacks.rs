//! Results of the app's own callbacks. Only an observed result unwraps. A
//! string describes source that did not run, so it holds no value.
use super::*;
use crate::observations::Observation;
use serde_json::Value as V;
pub(in super::super::super::super) fn returned(value: Js) -> Js {
    if is_object(value) && own(value, text("result")) {
        value.field("result")
    } else if is_string(value) {
        NONE
    } else {
        value
    }
}
fn message(plan: &V, key: &str) -> Js {
    text(plan[key].as_str().unwrap_or_default())
}
fn unknown(path: Js, plan: &V) -> Outcome {
    missing(add(path, message(plan, "error")))
}
fn last(context: Js) -> Js {
    let read = context.field("read");
    match length(read) {
        0 => NONE,
        n => at(read, n - 1),
    }
}
pub(super) fn callback_result(context: Js) -> Outcome {
    let (rule, like) = (context.field("rule"), context.field("like"));
    let fact = last(context);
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
            keyed(rule.field("as"), result)
        } else {
            result
        };
        return Ok(object([("gives", list(&[pair(like, gives, result)?]))]));
    }
    let axis = fallback(
        single(context.field("near"), message(&plan, "near"))?,
        || rule.field("axis"),
    );
    if !truth(axis) {
        return missing(message(&plan, "missing"));
    }
    let name = add(builtins::written(rule.field("each"))?, text("-"));
    let gives = mapped(result, |i, item| {
        let place = object([
            ("on", add(name, text(&(i + 1).to_string()))),
            ("unit", text("dp")),
        ]);
        triple(like, get(gives, axis), item, place)
    })?;
    Ok(object([("gives", gives)]))
}
pub(super) fn point(context: Js) -> Outcome {
    let fact = last(context);
    let value = fact.field("value");
    if null(value) {
        return Ok(fresh());
    }
    let result = value.field("result");
    let gives = builtins::written(context.field("rule").field("gives"))?;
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
            triple(context.field("like"), message(row, "path"), value, unit)?,
        )
    }
    Ok(object([("gives", out)]))
}
/// Each row becomes a fact of the element. A row can keep the source value.
pub(super) fn placed(rows: Js, like: Js, original: Js) -> Outcome {
    if null(rows) {
        return Ok(fresh());
    }
    let gives = mapped(rows, |_, row| {
        let more = fresh();
        for key in row.fields() {
            if !["path", "value", "original"]
                .iter()
                .any(|name| equal(key, text(name)))
            {
                define(more, key, get(row, key))
            }
        }
        let value = if row.yes("original") {
            original
        } else {
            row.field("value")
        };
        triple(like, row.field("path"), value, more)
    })?;
    Ok(object([("gives", gives)]))
}
pub(super) fn replaced(rows: Js) -> Outcome {
    let map = builtins::construct(builtins::global("Map"), &[wire::accept(rows)?])?;
    Ok(object([("instead", map)]))
}
/// `refuse` throws the caller's own class of missing fact, when it has one.
pub(super) fn notch(context: Js, refuse: Js) -> Outcome {
    let (rule, around) = (context.field("rule"), context.field("around"));
    let shape = ask(object([
        ("kind", text("$fields")),
        ("value", last(context).field("value")),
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
    let near = single(context.field("near"), margin)?;
    let path = drawing::operation("notchedBar", &[shape, size, area, near])?;
    if is_string(path) {
        return if refuse == NONE {
            missing(path)
        } else {
            single(refuse, path)
        };
    }
    single(context.field("take"), margin)?;
    let bar = pair(context.field("like"), rule.field("gives"), path)?;
    Ok(object([("gives", list(&[bar]))]))
}
