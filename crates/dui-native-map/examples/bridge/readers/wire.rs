//! Requests that carry live SDK values. The host codec replaces a function
//! or tagged object with its position and restores the same object after it.
use super::*;
pub(in super::super) use measures::{accept, place};
pub(in super::super::super) fn typed(kind: Js, value: Js, unit: Js) -> Outcome {
    if is_object(value) {
        pair(builtins::host("tag"), value, kind)?;
    }
    Ok(if unit == NONE {
        wrap(value)
    } else {
        object([("value", value), ("unit", unit)])
    })
}
pub(in super::super::super) fn problem(reason: Js) -> Outcome {
    let value = single(builtins::global("Object").field("freeze"), fresh())?;
    pair(builtins::host("explain"), value, reason)?;
    Ok(wrap(value))
}
fn batch(reader: Js, rows: Js) -> Outcome {
    let requests = mapped(rows, |_, row| {
        Ok(object([("reader", reader), ("value", row)]))
    })?;
    pair(builtins::host("exchange"), requests, boolean(false))
}
/// SDK constructors run between the two passes. A batch keeps each element
/// separate, including its source order and typed objects.
pub(in super::super) fn elements(elements: Js, theme: Js, construct: Js) -> Outcome {
    let theme = if theme == NONE { fresh() } else { theme };
    let reader = object([("op", text("resolve")), ("theme", theme)]);
    let resolved = batch(reader, elements)?;
    names::remember(elements)?;
    let built = mapped(resolved, |i, row| {
        triple(construct, row, numeric(f64::from(i)), resolved)
    })?;
    batch(object([("op", text("expand"))]), built)
}
