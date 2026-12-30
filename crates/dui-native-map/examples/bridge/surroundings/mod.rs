//! Registry lookup, live SDK input selection and replacement order.
use super::*;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn add(a: Js, b: Js) -> Js;
    pub(super) safe fn includes(a: Js, b: Js) -> bool;
    safe fn flat_one(a: Js) -> Js;
    safe fn is_number(a: Js) -> bool;
    safe fn apply_pair(f: Js, a: Js, b: Js) -> Js;
    safe fn invoke(f: Js, params: Js) -> Js;
    safe fn define(a: Js, key: Js, value: Js);
    safe fn resize(a: Js, n: u32);
}
fn entries(v: Js) -> impl DoubleEndedIterator<Item = Js> {
    (0..length(v)).map(move |i| at(v, i))
}
fn field_name(a: Js, sep: &str, b: Js) -> Js {
    add(add(js_string(a), text(sep)), js_string(b))
}
fn extend_array(out: Js, values: Js) {
    if is_array(values) {
        for v in entries(values) {
            append(out, v)
        }
    }
}
mod gtk;
mod visual;

// A thrown host exception bypasses Wasm stack cleanup. Return the original
// exception handle to the outermost JS caller after all Rust frames unwind.
pub(super) type Outcome = Result<Js, Js>;
pub(super) fn callback(f: Js, args: &[Js]) -> Outcome {
    let reply = invoke(f, list(args));
    if reply.yes("failed") {
        Err(reply)
    } else {
        Ok(reply.field("value"))
    }
}
fn single(f: Js, a: Js) -> Outcome {
    callback(f, &[a])
}
fn pair(f: Js, a: Js, b: Js) -> Outcome {
    callback(f, &[a, b])
}
fn triple(f: Js, a: Js, b: Js, c: Js) -> Outcome {
    callback(f, &[a, b, c])
}
fn reply(result: Outcome) -> u32 {
    match result {
        Ok(v) => wrap(v),
        Err(error) => error,
    }
    .0
}
#[path = "../around/mod.rs"]
mod around;
pub(super) mod builtins;
use crate::views::live::collection::deep_equal;
use content::actions::call as operation;
pub(super) use content::{actions::said, readers::callbacks::returned};
mod constructors;
mod content;
mod dialogs;
mod motion;
mod navigation;
mod shortcuts;
mod windows;
