//! The looks of Android: the framework's own views, both designs of the Material library and
//! Jetpack Compose, each built from what its host measured.
use basics::*;
use dui_native_map::foundation::fact::FactValue as F;
use facts_of::{fact_of, live};
use std::cell::RefCell;
use values::*;
mod actions;
#[expect(dead_code, reason = "the converters use the other steps")]
#[path = "../../bridge/plain/basics.rs"]
mod basics;
mod bindings;
mod buttons;
mod choices;
mod compose;
#[expect(dead_code, reason = "the converters use the other steps")]
#[path = "../../bridge/plain/days.rs"]
mod days;
mod dial;
mod facts;
#[path = "../../bridge/plain/facts.rs"]
mod facts_of;
mod fields;
mod glyphs;
mod lists;
mod material;
mod material2;
mod material3;
mod panels;
mod pickers;
mod ranges;
mod registry;
mod sources;
mod surfaces;
mod table;
#[cfg(test)]
mod tests;
mod theme;
mod tokens;
#[expect(dead_code, reason = "the converters use the other values and steps")]
#[path = "../../bridge/values.rs"]
mod values;
mod views;
mod windows;
mod writing;
/// A look holds no operation.
enum Operation {}
impl Operation {
    fn run(&self, _: &[Js]) -> Result<Value, String> {
        match *self {}
    }
}
/// A copy that shares nothing with the value. A missing member stays out.
fn clone_value(v: Js) -> Js {
    live(&fact_of(&value(v)))
}
fn fail(reason: &str) -> Outcome {
    Err(failure("Error", text(reason)))
}
/// Reads a member that the measurements must have. The first one without an owner is the
/// failure of the whole table, see [`whole`].
fn strict_get(owner: Js, name: Js) -> Js {
    if let Err(failed) = member(owner, &string_value(name)) {
        note(failed)
    }
    get(owner, name)
}
thread_local! {
    static FIRST: RefCell<Option<String>> = const { RefCell::new(None) };
}
fn note(failed: Js) {
    let failed = string_value(failed);
    FIRST.with_borrow_mut(|first| _ = first.get_or_insert(failed));
}
/// Notes what is no list where the measurements must have one.
fn listed_in(v: Js) {
    if !is_array(v) {
        note(type_error("only a list has items"))
    }
}
/// The same for a record. A list has members too: its items by their places.
fn has_members(v: Js) {
    if !is_object(v) {
        note(type_error("only a record has members"))
    }
}
fn at(v: Js, place: u32) -> Js {
    listed_in(v);
    values::at(v, place)
}
fn length(v: Js) -> u32 {
    listed_in(v);
    values::length(v)
}
fn includes(v: Js, item: Js) -> bool {
    listed_in(v);
    values::includes(v, item)
}
fn keys(v: Js) -> Js {
    has_members(v);
    values::keys(v)
}
fn own(v: Js, name: Js) -> bool {
    has_members(v);
    values::own(v, name)
}
fn set(v: Js, name: Js, item: Js) {
    has_members(v);
    values::set(v, name, item)
}
/// Copies the members of a record. Nothing has none.
fn assign(target: Js, source: Js) {
    if !absent(source) {
        has_members(source)
    }
    values::assign(target, source)
}
fn spread(first: Js, second: Js) -> Js {
    let out = fresh();
    assign(out, first);
    assign(out, second);
    out
}
fn entries(v: Js) -> impl DoubleEndedIterator<Item = Js> {
    listed_in(v);
    basics::entries(v)
}
fn append(v: Js, item: Js) {
    listed_in(v);
    values::append(v, item)
}
fn slice(v: Js, start: f64, end: f64) -> Js {
    if !is_string(v) {
        note(type_error("only a text has a part"))
    }
    values::slice(v, start, end)
}
/// Builds a table, which only computes. So what follows a missing member does no harm, and the
/// first failure is the one that counts.
fn whole(build: impl FnOnce() -> Outcome) -> Outcome {
    FIRST.set(None);
    let made = build();
    FIRST.take().map_or(made, |first| Err(text(&first)))
}
/// The number that the hexadecimal digits at the start of a text say, or NaN.
fn hexadecimal(digits: &str) -> f64 {
    let end = digits.find(|sign: char| !sign.is_ascii_hexdigit());
    let digits = &digits[..end.unwrap_or(digits.len())];
    u32::from_str_radix(digits, 16).map_or(f64::NAN, f64::from)
}
fn part(root: Js, name: Js) -> Outcome {
    let mut stack = vec![root];
    while let Some(value) = stack.pop() {
        if equal(value.field("name"), name) {
            return Ok(value);
        }
        let parts = value.field("parts");
        if truth(parts) {
            stack.extend(entries(parts).rev())
        }
    }
    fail(&format!("no part {}", string_value(name)))
}
fn rule(conditions: Js, style: Js) -> Js {
    object([("if", conditions), ("style", style)])
}
fn put(v: Js, key: &str, value: Js) {
    set(v, text(key), value)
}
/// The colored box of a button stands this far inside the view. The rest is room to touch.
/// scripts/platforms/android-look/probes.mjs reads the pictures at the same place.
fn inset() -> Js {
    object([("x", numeric(4.)), ("y", numeric(6.))])
}
/// Runs a builder by its name.
fn run(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        op if op.starts_with("theme-") => theme::apply(op, a, b),
        op if op.starts_with("choice-") => choices::apply(op, a),
        op if op.starts_with("action-") => actions::apply(op, a),
        "view-colors" => tokens::colors(a),
        "button" => buttons::apply("button", a, inset()),
        "icon-button" => buttons::apply("icon-button", a, inset()),
        "toggle-button" => buttons::apply("toggle-button", a, inset()),
        op if op.starts_with("window-") => windows::apply(op, a),
        "media-panel" => panels::panel(a),
        op if op.starts_with("surface-") => surfaces::apply(op, a),
        op if op.starts_with("range-") => ranges::apply(op, a),
        op if op.starts_with("picker-") => pickers::apply(op, a),
        op if op.starts_with("list-") => lists::apply(op, a),
        op if op.starts_with("field-") => fields::apply(op, a, b),
        op if op.starts_with("material2-") => {
            material2::build(op.trim_start_matches("material2-"), a)
        }
        op if op.starts_with("material3-") => {
            material3::build(op.trim_start_matches("material3-"), a)
        }
        op => fail(&format!("no Android look step {op}")),
    }
}

/// The table of a look, from its measurements and what is recorded.
pub(crate) fn table(look: &str, measured: &F, known: &F) -> Result<F, String> {
    made(|| bindings::table(text(look), live(measured), live(known)))
}
/// The record of Material's named shapes: `parts` are the groups of `facts` that it holds.
pub(crate) fn shapes(facts: &F, source: &str, parts: &[&str]) -> Result<String, String> {
    let record = || compose::shapes_record(live(facts), text(source), parts);
    let record = made(record)?;
    Ok(record.text().unwrap_or_default().to_owned())
}
fn made(build: impl FnOnce() -> Outcome) -> Result<F, String> {
    scope(&[], |_| match whole(build) {
        Ok(made) => Ok(fact_of(&value(made))),
        Err(failed) => Err(string_value(failed)),
    })
}
