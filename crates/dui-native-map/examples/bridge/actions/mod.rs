//! Live content actions. The arguments, the caller's ports and every written
//! record stay in the handle table of one invocation. Only reduced requests
//! cross the serializing reader, because opaque SDK objects travel by identity.
use super::super::{constructors, motion};
use super::builtins::missing;
use super::*;
use crate::views::live::{collection::extend, content_items::device};
mod catalog;
mod collections;
mod flutter;
mod guarded;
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
fn unreadable(message: &str) -> Js {
    builtins::failure("TypeError", message)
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
/// A name that no caller may use. It must not pass as an empty answer.
pub(in super::super) fn unknown(op: &str) -> Js {
    unreadable(&format!("{op} is not an operation"))
}
pub(super) use super::builtins::wire;
pub(super) fn resolved(action: Js, value: Js) -> Outcome {
    let request = object([("resolution", action), ("value", value)]);
    builtins::answer(request)
}
/// Read a drawing with the converter of its name.
pub(super) fn drawing(name: Js, value: Js) -> Outcome {
    let request = object([("drawing", name), ("value", value)]);
    builtins::answer(request)
}
/// Plan what a control shows from observed values.
pub(in super::super) fn prepared_value(name: Js, value: Js) -> Outcome {
    let request = object([("preparation", name), ("value", value)]);
    builtins::answer(request)
}
fn transfer(action: Js, value: Js) -> Outcome {
    let reader = object([("op", text("widget")), ("action", action)]);
    transferred(reader, value)
}
/// Send a request that holds live objects. They come back as the same ones.
pub(super) fn transferred(reader: Js, value: Js) -> Outcome {
    let request = object([("reader", reader), ("value", value)]);
    let widget = boolean(reader.is("op", "widget"));
    pair(builtins::host("exchange"), request, widget)
}
/// Run another projection, which reads its own handle table.
fn projected(name: &str, args: &[Js]) -> Outcome {
    builtins::enter(name, args)
}
/// The words of the application for a label, which can be a rule of its own.
pub(in super::super::super) fn said(speaker: Js, label: Js) -> Outcome {
    builtins::checked_method(speaker, "say", &[label], "speaker")
}
fn push_slots(found: Js, slots: Js) {
    for key in slots.fields() {
        extend(slot(found, key), get(slots, key))
    }
}
/// The same, for the readers that answer with `{value}` or `{failed, error}`.
fn replied(name: &str, args: &[Js]) -> Outcome {
    let reply = projected(name, args)?;
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
}
fn run(name: &str, args: [Js; 5]) -> Outcome {
    let (area, op) = name.split_once('.').unwrap_or((name, ""));
    let [a, b, c, ..] = args;
    match area {
        "catalog" => catalog::apply(op, args),
        "collections" => collections::apply(op, args),
        "content" => written(op, a, b, c),
        "around" => {
            let more = list(&args[1..]);
            around::run(op, a, more)
        }
        "dates" => live_dates::run(op, arguments(args)),
        "drawings" => drawing(text(op), arguments(args)),
        "device" => on_device(op, a, b, c),
        "flutter" => flutter::apply(op, args),
        "icons" | "texts" => rich::apply(op, a, b, c),
        "looks" => palette::run(text(op), a, b, c),
        "moments" => around::moment(op, a, b, c),
        "plans" => planned(op, a, b),
        "convert" => convert::apply(op, a),
        "geometry" => geometry::apply(op, a, b, c),
        "motion" => motion::apply(op, args),
        "readers" => readers::run(op, args),
        "sdk" => constructors::apply(op, a, b),
        "styles" => styles::apply(op, a, b, c),
        "parts" | "tree" => live_tree::apply(op, a, b, c),
        "registry" => registry::apply(op, args),
        "screen" => screens::apply(op, a, b),
        "shortcuts" => shortcut(op, a, b),
        "tables" => tables::apply(op, args),
        "themes" => themes::apply(op, args),
        "values" => values::apply(args),
        "widgets" => widgets::apply(op, args),
        "words" => words::run(op, arguments(args)),
        "windows" => replied("window_action", &[text(op), fresh(), a, b]),
        _ => Err(unknown(name)),
    }
}
/// The given arguments. A callee can see how many there are.
fn arguments(args: [Js; 5]) -> Js {
    let given = args
        .iter()
        .rposition(|&v| v != NONE)
        .map_or(0, |last| last + 1);
    list(&args[..given])
}
/// The tables of the input reader: its names and its conversions.
pub(super) fn tables() -> Outcome {
    builtins::lasting("input tables", || {
        let reader = object([("op", text("tables"))]);
        wire(object([("reader", reader)]))
    })
}
/// The names that the converter gives inputs, and the inputs that it splits.
pub(super) fn names() -> Outcome {
    Ok(at(tables()?, 0))
}
fn planned(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "control" => plan(a, b),
        "resolve" => resolved(a, b),
        "bundle" => Ok(member(names()?.field("bundles"), a)),
        "expandBundles" => transferred(object([("op", text("expand"))]), a),
        _ => Err(unknown(op)),
    }
}
fn on_device(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    Ok(match op {
        "parts" => {
            let locale = b.field("environment").field("locale");
            let timed = call("dates.withClockText", &[a.field("clocks"), b, locale])?;
            device::parts(a, timed)
        }
        "route" => device::route(a, b, c),
        "bar" => return device::bar(a, b, c),
        "composed" => {
            let rule = call("catalog.composed", &[a.field("platform"), a.field("type")])?;
            device::composed(a, fallback(b, array), rule)
        }
        _ => return Err(unknown(op)),
    })
}
fn shortcut(op: &str, value: Js, options: Js) -> Outcome {
    let options = match op {
        "acceleratorOf" if options == NONE => array(),
        "keySigns" if options == NONE => list(&[text("command")]),
        _ => options,
    };
    shortcuts::label(op, value, options)
}
/// Call an operation of another area in this handle table.
pub(in super::super) fn call(name: &str, args: &[Js]) -> Outcome {
    run(
        name,
        std::array::from_fn(|i| args.get(i).copied().unwrap_or(NONE)),
    )
}
/// A plan of the converter, by its name.
pub(super) fn plan(name: Js, value: Js) -> Outcome {
    resolved(object([("control", name)]), value)
}
pub(super) use registry::{act, action_of};

#[unsafe(no_mangle)]
pub extern "C" fn live_actions() -> u32 {
    let args = std::array::from_fn(|i| at(Js(2), i as u32));
    reply(catalog::ready().and_then(|()| run(&string_value(Js(1)), args)))
}
