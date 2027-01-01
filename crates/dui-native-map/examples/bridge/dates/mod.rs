//! Dates, clocks and wheels of live controls. `date_host` builds and reads the dates and their
//! formatters: those of Node behind the Wasm bridge, and plain values in Rust. The rules choose
//! their inputs, order and errors.
use super::date_host::{failure, *};
use super::*;
use dui_native_map::{FactValue as F, calendar::Action as Calendar, preparation::Action as Text};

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

/// Read observed host values with a function of the shipped crate.
pub(super) fn read(value: Js, read: impl FnOnce(&F) -> Option<F>) -> Result<Option<F>, Js> {
    Ok(read(&fact(value)?).filter(|answer| *answer != F::Null))
}
fn answered(value: Option<F>) -> Outcome {
    value.map_or(Ok(NONE), |value| live(&value))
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
/// One text of all items. A missing item leaves its place empty.
pub(super) fn joined(items: Js, separator: Js) -> Outcome {
    need(items, "join")?;
    if !is_array(items) {
        return Err(failure("TypeError", "items.join is not a function"));
    }
    let words = entries(items).map(|item| {
        if absent(item) {
            String::new()
        } else {
            string_value(js_string(item))
        }
    });
    let separator = if separator == NONE {
        ",".to_owned()
    } else {
        string_value(js_string(separator))
    };
    Ok(text(&words.collect::<Vec<_>>().join(&separator)))
}

/// The time of a date, and nothing for a date that is not there.
fn instant(date: Js) -> Outcome {
    if absent(date) {
        return Ok(NONE);
    }
    time_of(date)
}
fn year_of(date: Js) -> Outcome {
    if absent(date) {
        return Ok(NONE);
    }
    part_of(date, Part::Year)
}
fn part_number(date: Js, part: Part) -> Result<f64, Js> {
    Ok(as_number(part_of(date, part)?))
}
/// The day that begins a week, from 0 for Sunday.
pub(super) fn week_start(locale: Js) -> Outcome {
    plan(Calendar::WeekStart, first_day(locale)?)
}
fn blank() -> Js {
    object([("slots", fresh()), ("numbers", fresh())])
}

pub(super) fn run(op: &str, args: Js) -> Outcome {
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
        "weekStartOf" => week_start(a),
        "weekOf" => grids::week(a, b, c),
        "daysAround" => grids::around(a, b, c),
        "decorationsOf" => grids::decorations(a, b),
        "numbersAround" => wheels::numbers(a, b),
        "wheelsOf" => wheels::wheels(a, b, c),
        _ => Err(unknown(op)),
    }
}
