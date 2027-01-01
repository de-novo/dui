//! The content of live widgets.
use super::constructors;
use super::*;
#[path = "../../actions/mod.rs"]
pub(super) mod actions;
mod colors;
mod live_tree;
mod palette;
mod prepared;
mod selected;
mod stepper;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn slice(value: Js, start: f64, end: f64) -> Js;
    safe fn assign(target: Js, source: Js);
}
fn port(key: &str) -> Js {
    Js(5).field(key)
}
/// The same for the style converter, whose plain ports can fail.
fn wanted(key: &str) -> Outcome {
    Ok(port(key))
}
fn absent(v: Js) -> bool {
    v == NONE || null(v)
}
fn fallback(v: Js, default: impl FnOnce() -> Js) -> Js {
    if absent(v) { default() } else { v }
}
fn keyed(key: Js, value: Js) -> Js {
    let out = fresh();
    define(out, key, value);
    out
}
fn write(v: Js, key: &str, value: Js) -> Js {
    spread(v, object([(key, value)]))
}
fn populated(v: Js) -> impl Iterator<Item = (u32, Js)> {
    (0..length(v))
        .filter(move |&i| has(v, numeric(f64::from(i))))
        .map(move |i| (i, at(v, i)))
}
fn mapped(v: Js, mut apply: impl FnMut(u32, Js) -> Outcome) -> Outcome {
    let out = array();
    resize(out, length(v));
    for (i, item) in populated(v) {
        set(out, numeric(f64::from(i)), apply(i, item)?)
    }
    Ok(out)
}
mod convert;
mod date_host;
mod geometry;
mod groups;
#[path = "../../dates/mod.rs"]
mod live_dates;
mod program;
mod proofs;
mod read;
#[path = "../../readers/mod.rs"]
pub(super) mod readers;
mod rich;
mod screens;
mod styles;
mod themes;
mod word_host;
mod words;
use read::written;
