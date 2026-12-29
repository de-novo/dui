//! Dates, clocks and wheels of live controls. The host only builds and reads
//! `Date` and `Intl` objects. Rust chooses their inputs, order and errors.
use super::*;
use dui_native_map::{FactValue as F, calendar::Action as Calendar, preparation::Action as Text};
use std::{cell::RefCell, collections::HashMap};

mod arguments;
mod entries;
mod facts;
mod grids;
mod instants;
mod texts;
mod wheels;
mod writers;

const DAY: f64 = 86_400_000.;
const LOCALE: &str = "en-US";

/// Call a member of a live host object with the object as its receiver.
pub(super) fn method(target: Js, name: &str, args: &[Js]) -> Outcome {
    need(target, name)?;
    triple(port("method"), target, text(name), list(args))
}
/// The same call where the application can give any value as the target.
fn checked_method(target: Js, name: &str, args: &[Js], source: &str) -> Outcome {
    if absent(target.field(name)) {
        let message = format!("{source}.{name} is not a function");
        return Err(failure("TypeError", &message));
    }
    method(target, name, args)
}
pub(super) fn construct(class: Js, args: &[Js]) -> Outcome {
    pair(port("construct"), class, list(args))
}
pub(super) fn intl(class: &str, args: &[Js]) -> Outcome {
    construct(port("Intl").field(class), args)
}
/// A host exception that Rust chose. It is thrown after all frames unwind.
pub(super) fn failure(class: &str, message: &str) -> Js {
    match construct(port(class), &[text(message)]) {
        Ok(error) => object([("failed", boolean(true)), ("error", error)]),
        Err(reply) => reply,
    }
}
/// A member of a value that must be there, as a plain JS property read.
fn need(v: Js, key: &str) -> Outcome {
    if absent(v) {
        let what = if v == NONE { "undefined" } else { "null" };
        let message = format!("Cannot read properties of {what} (reading '{key}')");
        return Err(failure("TypeError", &message));
    }
    Ok(v.field(key))
}
/// A plan whose fields are taken apart must exist.
fn whole(v: Js, field: &str, source: &str) -> Outcome {
    if absent(v) {
        let what = if v == NONE { "undefined" } else { "null" };
        let message =
            format!("Cannot destructure property '{field}' of '{source}' as it is {what}.");
        return Err(failure("TypeError", &message));
    }
    Ok(v)
}

// The same wire form as a request from the host: `undefined` is absent, a
// Date is its ISO text and a number that is not finite is null.
fn wire(value: Js) -> Outcome {
    single(port("stringify"), value)
}
fn planned(json: &str, read: impl FnOnce(&F) -> Option<F>) -> Result<Option<F>, Js> {
    let fact: F = serde_json::from_str(json)
        .map_err(|_| failure("Error", "Invalid native-map tool request"))?;
    Ok(read(&fact).filter(|answer| *answer != F::Null))
}
fn answer(value: &F) -> Result<String, Js> {
    serde_json::to_string(value).map_err(|_| failure("Error", "Invalid native-map tool request"))
}
fn parsed(json: &str) -> Outcome {
    single(port("parse"), text(json))
}
/// Read observed host values with a function of the shipped crate.
pub(super) fn read(value: Js, read: impl FnOnce(&F) -> Option<F>) -> Result<Option<F>, Js> {
    let json = wire(value)?;
    if json == NONE {
        return Ok(read(&F::Null).filter(|answer| *answer != F::Null));
    }
    planned(&string_value(json), read)
}
fn answered(value: Option<F>) -> Outcome {
    match value {
        Some(value) => parsed(&answer(&value)?),
        None => Ok(NONE),
    }
}
fn plan(action: Calendar, value: Js) -> Outcome {
    answered(read(value, |fact| action.read(fact))?)
}
pub(super) fn prepared(action: Text, value: Js) -> Outcome {
    answered(read(value, |fact| action.read(fact))?)
}
fn resolved(control: &str, value: Js) -> Outcome {
    use dui_native_map::resolution::Action;
    let action: Action = serde_json::from_value(serde_json::json!({ "control": control }))
        .map_err(|_| failure("Error", "Invalid native-map tool request"))?;
    answered(read(value, |fact| action.read(fact))?)
}

fn nothing() -> Outcome {
    parsed("null")
}
fn own_field(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
fn without(v: Js, names: &[&str]) -> Js {
    let out = fresh();
    for key in v.fields() {
        if !names.iter().any(|name| equal(key, text(name))) {
            define(out, key, get(v, key))
        }
    }
    out
}
fn is_boolean(v: Js) -> bool {
    equal(v, boolean(true)) || equal(v, boolean(false))
}
fn is_record(v: Js) -> bool {
    is_object(v) && !is_array(v)
}
fn joined(items: Js, separator: Js) -> Outcome {
    method(items, "join", &[separator])
}

/// The time of a date, and nothing for a date that is not there.
fn instant(date: Js) -> Outcome {
    if absent(date) {
        return Ok(NONE);
    }
    method(date, "getTime", &[])
}
fn year_of(date: Js) -> Outcome {
    if absent(date) {
        return Ok(NONE);
    }
    utc_part(date, "FullYear")
}
fn utc_part(date: Js, name: &str) -> Outcome {
    method(date, &format!("getUTC{name}"), &[])
}
fn part_number(date: Js, name: &str) -> Result<f64, Js> {
    Ok(as_number(utc_part(date, name)?))
}
fn date_at(time: Js) -> Outcome {
    construct(port("Date"), &[time])
}
// Date.UTC reads the years 0 to 99 as those of the last century.
fn utc(parts: &[f64]) -> Outcome {
    let parts: Vec<_> = parts.iter().map(|&n| numeric(n)).collect();
    method(port("Date"), "UTC", &parts)
}
fn blank() -> Js {
    object([("slots", fresh()), ("numbers", fresh())])
}

fn run(op: &str, args: Js) -> Outcome {
    let (a, b, c) = (at(args, 0), at(args, 1), at(args, 2));
    match op {
        "calendarFacts" => facts::calendar(a, b),
        "calendarOf" => arguments::calendar(a, b),
        "calendarParts" => arguments::parts(a, b),
        "isCalendarValue" => arguments::readable(a, b),
        "dateOf" => instants::date_of(a, b),
        "secondsOf" => instants::seconds_of(a),
        "formatted" => instants::formatted(a, b, c),
        "withClockText" => instants::with_clock_text(a, b, c),
        "closedDays" => grids::closed(a.field("allowed"), a.field("shown")),
        "yearsOf" => grids::years(a, b, &|year| {
            if c == NONE {
                Ok(js_string(year))
            } else {
                single(c, year)
            }
        }),
        "dateIn" => entries::date_in(a, b),
        "daysOf" => grids::days(a),
        "following" => grids::following(a),
        "weekdayNames" => grids::weekday_names(a, b, c),
        "weekStartOf" => grids::week_start(a),
        "weekOf" => grids::week(a, b, c),
        "daysAround" => grids::around(a, b, c),
        "decorationsOf" => grids::decorations(a, b),
        "numbersAround" => wheels::numbers(a, b),
        "wheelsOf" => wheels::wheels(a, b, c),
        _ => super::words::run(op, args),
    }
}
pub(super) use grids::week_start;

#[unsafe(no_mangle)]
pub extern "C" fn live_dates() -> u32 {
    reply(run(&string_value(Js(1)), Js(2)))
}
