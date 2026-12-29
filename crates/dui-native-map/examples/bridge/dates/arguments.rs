//! Read the date arguments of a control before it chooses what to show. Dates
//! and callbacks of the application stay live.
use super::*;
thread_local! {
    static READERS: Option<F> = Calendar::Readers.read(&F::Null);
}
fn reader(name: Js) -> Option<String> {
    let name = string_value(js_string(name));
    READERS.with(|table| Some(table.as_ref()?.string(&name)?.to_owned()))
}
fn scalar(kind: &str, given: Js) -> Outcome {
    plan(
        Calendar::Scalar,
        object([("kind", text(kind)), ("given", given)]),
    )
}

fn dates(values: Js, zone: Js) -> Outcome {
    need(values, "map")?;
    if !is_array(values) {
        return Err(failure("TypeError", "list.map is not a function"));
    }
    let dates = mapped(values, |_, value| instants::date_of(value, zone))?;
    Ok(if includes(dates, NONE) { NONE } else { dates })
}

/// Only an observed result says which days are allowed. A string describes
/// source that did not run.
fn returned(value: Js) -> Js {
    if is_object(value) && own(value, text("result")) {
        value.field("result")
    } else if is_string(value) {
        NONE
    } else {
        value
    }
}
fn allowed(value: Js) -> Outcome {
    let given = value.field("arguments");
    let days = given.field("isSelectableDate");
    let years = given.field("isSelectableYear");
    let answers = object([("days", returned(days)), ("years", returned(years))]);
    let name = if is_string(value) { value } else { NONE };
    let found = prepared(
        Text::Allowed,
        object([
            ("all", boolean(null(value))),
            ("name", name),
            ("days", boolean(days != NONE)),
            ("years", boolean(years != NONE)),
            ("answers", answers),
        ]),
    )?;
    Ok(if !truth(found) {
        NONE
    } else if length(keys(found)) > 0 {
        answers
    } else {
        fresh()
    })
}

fn week(value: Js) -> Outcome {
    let source = fallback(value.field("arguments"), || value);
    let week = object(["weekOfYear", "yearForWeekOfYear"].map(|key| (key, source.field(key))));
    scalar("week", week)
}
fn decorations(values: Js, zone: Js) -> Outcome {
    if !is_array(values) {
        return Ok(NONE);
    }
    let mut is_known = true;
    let entries = mapped(values, |_, entry| {
        let source = if null(entry) {
            "object null"
        } else {
            "undefined"
        };
        whole(entry, "date", source)?;
        let decoration = entry.field("decoration");
        let date = instants::date_of(entry.field("date"), zone)?;
        is_known &= truth(date) && truth(decoration);
        Ok(object([("date", date), ("decoration", decoration)]))
    })?;
    Ok(if is_known { entries } else { NONE })
}
// The caller distinguishes an absent skeleton from a present field with no
// width, for which Intl uses its default.
fn skeleton(value: Js) -> Outcome {
    if !is_string(value) {
        return Ok(NONE);
    }
    let fields = plan(Calendar::Skeleton, value)?;
    if truth(fields) {
        for key in fields.fields() {
            if null(get(fields, key)) {
                set(fields, key, NONE)
            }
        }
    }
    Ok(fields)
}

fn read(kind: &str, value: Js, zone: Js) -> Outcome {
    let when = |known: bool| if known { value } else { NONE };
    match kind {
        "date" | "optionalWhole" | "week" if null(value) => Ok(value),
        "date" => instants::date_of(value, zone),
        "dates" => dates(value, zone),
        "allowed" => allowed(value),
        "optionalWhole" => scalar("whole", value),
        "whole" | "step" | "weekStart" | "mode" | "last" | "locale" => scalar(kind, value),
        "boolean" => Ok(when(is_boolean(value))),
        "seconds" => instants::seconds_of(value),
        "week" => week(value),
        "decorations" => decorations(value, zone),
        "format" => skeleton(value),
        "entered" => plan(Calendar::EnteredTexts, value),
        "optionalText" => Ok(when(null(value) || is_string(value))),
        "identity" => Ok(value),
        "text" => Ok(when(is_string(value))),
        _ => Ok(NONE),
    }
}

/// The parts of an argument that holds several: a range of dates or a time of
/// the day.
pub(super) fn parts(name: Js, value: Js) -> Outcome {
    let given = value.field("arguments");
    let plan = resolved(
        "calendarParts",
        object([
            ("name", name),
            ("array", boolean(is_array(value))),
            ("null", boolean(null(value))),
            ("args", boolean(equal(name, text("limits")) && truth(given))),
        ]),
    )?;
    let out = fresh();
    for part in plan.fields() {
        let key = get(plan, part);
        let name = if is_string(key) {
            string_value(key)
        } else {
            String::new()
        };
        let found = match name.as_str() {
            "" if null(key) => key,
            "" => NONE,
            "self" => value,
            "head" => {
                let first = at(value, 0);
                if absent(first) { nothing()? } else { first }
            }
            "tail" => slice(value, 1., f64::INFINITY),
            "0" | "1" => get(value, key),
            "minute" => fallback(given.field("minute"), || numeric(0.)),
            _ => get(given, key),
        };
        define(out, part, found)
    }
    Ok(out)
}

/// Whether a date control can read this value of an argument.
pub(super) fn readable(name: Js, value: Js) -> Outcome {
    let parts = parts(name, value)?;
    for part in parts.fields() {
        let Some(kind) = reader(part) else {
            return Ok(boolean(false));
        };
        if read(&kind, get(parts, part), NONE)? == NONE {
            return Ok(boolean(false));
        }
    }
    Ok(boolean(true))
}

/// What a control shows for the date arguments an application gives it.
pub(super) fn calendar(control: Js, given: Js) -> Outcome {
    let values = fresh();
    for name in given.fields() {
        let kind =
            reader(name).ok_or_else(|| failure("TypeError", "READ[name] is not a function"))?;
        let value = read(&kind, get(given, name), given.field("zone"))?;
        set(values, name, fallback(value, || NONE))
    }
    // A calendar that counts its months from zero gives the chosen day in
    // three numbers.
    if values.field("year") != NONE {
        let day = object(["year", "month", "day"].map(|key| (key, values.field(key))));
        let date = instants::date_of(resolved("calendarDate", day)?, NONE)?;
        set(values, text("selected"), date)
    }
    let control = write(control, "locale", values.field("locale"));
    facts::calendar(control, values)
}
