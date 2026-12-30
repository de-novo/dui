//! Requests about places, dimensions and Android values, and the facts that the answers become.
use super::*;
pub(in super::super) fn accept(result: Js) -> Outcome {
    if result.yes("error") {
        Err(builtins::missing(result.field("error")))
    } else {
        Ok(result)
    }
}
pub(in super::super) fn place(placement: Js, value: Js) -> Outcome {
    builtins::wire(object([("placement", placement), ("value", value)]))
}
/// A dimension that JSON cannot spell arrives as tagged text.
fn restore(value: Js) -> Js {
    if !is_object(value) {
        return value;
    }
    for key in value.fields() {
        let item = get(value, key);
        if is_object(item) {
            set(value, key, restore(item))
        }
    }
    let dimension = value.field("$dimension");
    if is_string(dimension) {
        numeric(as_number(dimension))
    } else {
        value
    }
}
pub(in super::super) fn display(operation: Js, value: Js) -> Outcome {
    let action = object([("display", operation)]);
    accept(restore(place(action, value)?))
}
/// A dimension that JSON cannot spell travels as a text.
pub(in super::super) fn measurement(value: Js) -> Js {
    let x = as_number(value);
    if !crate::observations::exceptional_dimension(x) {
        numeric(x)
    } else if x == 0. {
        text("-0")
    } else {
        js_string(numeric(x))
    }
}
/// Each row becomes a fact of the element. A row can keep the source value.
pub(in super::super) fn placed(rows: Js, like: Js, original: Js) -> Outcome {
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
/// What an action of the Android converter answers.
pub(in super::super) fn android(action: Js, value: Js) -> Outcome {
    let reply = builtins::wire(object([("android", action), ("value", value)]))?;
    Ok(if reply.is("tag", "skip") {
        builtins::nothing()
    } else {
        reply.field("output")
    })
}
/// The same for a choice, which can lack something.
pub(in super::super) fn selection(select: Js, value: Js) -> Outcome {
    accept(android(object([("select", select)]), value)?)
}
