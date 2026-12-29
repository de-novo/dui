//! Keep indices and callback responses in the same invocation. Only the
//! reduced input crosses the serializing SDK reader boundary.
use super::*;
mod parts;
mod widgets;
fn pick<const N: usize>(value: Js, fields: [&str; N]) -> Js {
    let result = fresh();
    for key in fields {
        define(result, text(key), value.field(key))
    }
    result
}
fn extend(target: Js, items: Js) {
    if !absent(items) {
        for item in entries(items) {
            append(target, item)
        }
    }
}
fn by_index(source: Js, indices: Js) -> Outcome {
    mapped(indices, |_, key| Ok(get(source, key)))
}
fn transfer(reader: Js, value: Js) -> Outcome {
    pair(port("transfer"), reader, value)
}
pub(super) fn apply(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "inner" | "outer" => parts::composed(op, a, b, c),
        "split" => parts::split(a, b),
        "control" => parts::control(a, b, c),
        "shown" => parts::shown(a, b, c),
        "children" => parts::children(a, b),
        _ => widgets::apply(op, a, b, c),
    }
}
