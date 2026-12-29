//! The dates, formatters and callbacks of the JavaScript host, as the date rules ask for them.
//! bridge/plain/date_host.rs answers the same questions on plain values.
pub(super) use super::actions::unknown;
pub(super) use super::builtins::failure;
use super::builtins::{self, construct, global, parse, serialize};
use super::*;
use dui_native_map::FactValue as F;
const MOST: usize = 256;

/// A field of a date in UTC.
#[derive(Clone, Copy)]
pub(super) enum Part {
    Year,
    Month,
    Day,
    Weekday,
    Hour,
    Minute,
    Second,
}

/// Call a member of a live host object with the object as its receiver.
pub(super) fn method(target: Js, name: &str, args: &[Js]) -> Outcome {
    builtins::required(target, name)?;
    builtins::method(target, name, args)
}
pub(super) fn intl(class: &str, args: &[Js]) -> Outcome {
    construct(global("Intl").field(class), args)
}

/// The value as the shipped crate reads it. Without a value that is null, a date is its ISO text
/// and a number that is not finite is null.
pub(super) fn fact(value: Js) -> Result<F, Js> {
    let json = serialize(value)?;
    if json == NONE {
        return Ok(F::Null);
    }
    serde_json::from_str(&string_value(json))
        .map_err(|_| failure("Error", "Invalid native-map tool request"))
}
pub(super) fn live(fact: &F) -> Outcome {
    let json = serde_json::to_string(fact)
        .map_err(|_| failure("Error", "Invalid native-map tool request"))?;
    parse(text(&json))
}
pub(super) fn nothing() -> Js {
    builtins::nil()
}

/// The date at a time in milliseconds, or at the time that a text names.
pub(super) fn date_at(time: Js) -> Outcome {
    construct(global("Date"), &[time])
}
pub(super) fn time_of(date: Js) -> Outcome {
    method(date, "getTime", &[])
}
/// The time of a year, a month from 0, and a day, 1 when it is left out. The years 0 to 99 are
/// those of the last century, and a part past its end counts on.
pub(super) fn utc(parts: &[f64]) -> Outcome {
    let parts: Vec<_> = parts.iter().map(|&n| numeric(n)).collect();
    method(global("Date"), "UTC", &parts)
}
/// The date of a day, also in the years below 100.
pub(super) fn day_of(year: Js, month: Js, day: Js) -> Outcome {
    let date = date_at(numeric(0.))?;
    method(date, "setUTCFullYear", &[year, month, day])?;
    Ok(date)
}
pub(super) fn part_of(date: Js, part: Part) -> Outcome {
    let name = match part {
        Part::Year => "getUTCFullYear",
        Part::Month => "getUTCMonth",
        Part::Day => "getUTCDate",
        Part::Weekday => "getUTCDay",
        Part::Hour => "getUTCHours",
        Part::Minute => "getUTCMinutes",
        Part::Second => "getUTCSeconds",
    };
    method(date, name, &[])
}
pub(super) fn iso(date: Js) -> Outcome {
    method(date, "toISOString", &[])
}

/// A formatter with an explicit zone is shared across calls. The local zone
/// and lists of locales are left to Intl, as are options that are not plain
/// data: those could lose their value when they are serialized.
pub(super) fn zoned(locale: Js, options: Js) -> Outcome {
    let build = || intl("DateTimeFormat", &[locale, options]);
    let plain = |key| {
        let value = get(options, key);
        value == NONE
            || is_string(value)
            || equal(value, boolean(true))
            || equal(value, boolean(false))
    };
    if !is_string(locale) || !is_string(options.field("timeZone")) || !options.fields().all(plain) {
        return build();
    }
    let key = serialize(list(&[locale, options]))?;
    let mut writers = builtins::lasting("writers", || Ok(fresh()))?;
    if own(writers, key) {
        return Ok(get(writers, key));
    }
    let writer = build()?;
    if length(keys(writers)) as usize >= MOST {
        writers = fresh();
        builtins::replace("writers", writers)
    }
    define(writers, key, writer);
    Ok(writer)
}
pub(super) fn written_date(writer: Js, time: Js) -> Outcome {
    method(writer, "format", &[time])
}
/// The parts of a written date, each with its `type` and `value`.
pub(super) fn written_parts(writer: Js, time: Js) -> Outcome {
    method(writer, "formatToParts", &[time])
}
pub(super) fn written_range(writer: Js, from: Js, to: Js) -> Outcome {
    method(writer, "formatRangeToParts", &[from, to])
}
/// The types of the parts, which no date changes.
pub(super) fn part_types(writer: Js) -> Outcome {
    let parts = written_parts(writer, numeric(0.))?;
    mapped(parts, |_, part| Ok(part.field("type")))
}
/// Whether the hours count to 12 only.
pub(super) fn is_half_day(writer: Js) -> Result<bool, Js> {
    Ok(method(writer, "resolvedOptions", &[])?.yes("hour12"))
}
/// Whether the hours of the language count to 24.
pub(super) fn is_day_long(locale: Js) -> Result<bool, Js> {
    let writer = zoned(locale, object([("hour", text("numeric"))]))?;
    let options = method(writer, "resolvedOptions", &[])?;
    Ok(options.is("hourCycle", "h23") || options.is("hourCycle", "h24"))
}

pub(super) fn language_of(locale: Js) -> Outcome {
    Ok(intl("Locale", &[locale])?.field("language"))
}
/// The region of a locale, or the usual one of its language.
pub(super) fn region_of(locale: Js) -> Outcome {
    Ok(method(intl("Locale", &[locale])?, "maximize", &[])?.field("region"))
}
/// The first day of the week, from 1 for Monday.
pub(super) fn first_day(locale: Js) -> Outcome {
    let region = intl("Locale", &[locale])?;
    let mut info = NONE;
    if !absent(region.field("getWeekInfo")) {
        info = method(region, "getWeekInfo", &[])?
    }
    let info = fallback(info, || region.field("weekInfo"));
    Ok(info.field("firstDay"))
}
pub(super) fn upper(word: Js, locale: Js) -> Outcome {
    method(word, "toLocaleUpperCase", &[locale])
}

/// A writer of whole numbers with at least so many digits.
pub(super) fn counter(locale: Js, digits: Js) -> Outcome {
    let options = object([
        ("minimumIntegerDigits", digits),
        ("useGrouping", boolean(false)),
    ]);
    intl("NumberFormat", &[locale, options])
}
pub(super) fn counted(counter: Js, number: Js) -> Outcome {
    method(counter, "format", &[number])
}
