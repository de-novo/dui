//! Live content actions. The arguments, the caller's ports and every written
//! record stay in the handle table of one invocation. Only reduced requests
//! cross the serializing reader, because opaque SDK objects travel by identity.
use super::*;
use crate::views::live::collection::extend;
mod catalog;
mod collections;
mod flutter;
mod guarded;
mod programs;
#[cfg(test)]
mod proofs;
mod registry;
mod tables;
mod themes;
mod values;
mod widgets;

fn no() -> Js {
    boolean(false)
}
fn member(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
/// The named fields of a record, in this order. An absent one is `undefined`.
fn pick<const N: usize>(v: Js, names: [&str; N]) -> Js {
    object(names.map(|name| (name, v.field(name))))
}
/// `Object.values`.
fn members(v: Js) -> Js {
    let out = array();
    for key in v.fields() {
        append(out, get(v, key))
    }
    out
}
fn failed(error: Js) -> Js {
    object([("failed", boolean(true)), ("error", error)])
}
/// The host makes the exception, so that its class stays the caller's own.
fn raised(port_name: &str, message: Js) -> Js {
    match single(port(port_name), message) {
        Ok(error) => failed(error),
        Err(error) => error,
    }
}
fn unreadable(message: &str) -> Js {
    raised("typeError", text(message))
}
/// Read a member of a required record. A host exception must not cross the
/// Rust frames, because each one that does leaks a part of the Wasm stack.
fn required(v: Js, key: Js) -> Outcome {
    if !absent(v) {
        return Ok(get(v, key));
    }
    Err(unreadable(&format!(
        "Cannot read properties of {} (reading '{}')",
        string_value(js_string(v)),
        string_value(js_string(key)),
    )))
}
fn missing(message: Js) -> Js {
    raised("missing", message)
}
/// Send a request without opaque objects to the serializing reader.
fn wire(request: Js) -> Outcome {
    single(port("call"), request)
}
fn resolved(action: Js, value: Js) -> Outcome {
    let request = object([("resolution", action), ("value", value)]);
    Ok(fallback(wire(request)?, || NONE))
}
fn transfer(action: Js, value: Js) -> Outcome {
    let reader = object([("op", text("widget")), ("action", action)]);
    pair(port("transfer"), reader, value)
}
/// Run another projection, which reads its own handle table.
fn projected(name: &str, args: &[Js]) -> Outcome {
    let mut all = vec![text(name)];
    all.extend(args);
    callback(port("project"), &all)
}
fn push_slots(found: Js, slots: Js) {
    for key in slots.fields() {
        extend(slot(found, key), get(slots, key))
    }
}
fn run() -> Outcome {
    let args: [Js; 5] = std::array::from_fn(|i| at(Js(2), i as u32));
    let name = string_value(Js(1));
    let (area, op) = name.split_once('.').unwrap_or((&name, ""));
    match area {
        "catalog" => catalog::apply(op, args),
        "values" => values::apply(args),
        "collections" => collections::apply(op, args),
        "tables" => tables::apply(op, args),
        "widgets" => widgets::apply(op, args),
        "flutter" => flutter::apply(op, args),
        "themes" => themes::apply(op, args),
        "programs" => programs::apply(op, args),
        "registry" => registry::apply(op, args),
        _ => Ok(NONE),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn live_actions() -> u32 {
    reply(run())
}
