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
fn run() -> Outcome {
    let args = Js(2);
    let arg = |i| at(args, i);
    let op = string_value(Js(1));
    let (a, b, c) = (arg(0), arg(1), arg(2));
    match op.as_str() {
        "inner" | "outer" => parts::composed(&op, a, b, c),
        "split" => parts::split(a, b),
        "control" => parts::control(a, b, c),
        "shown" => parts::shown(a, b, c),
        "children" => parts::children(a, b),
        _ => widgets::apply(&op, a, b, c),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tree_inputs() -> u32 {
    reply(run())
}
