//! Dates, formatters and callbacks as plain values, for the date rules.
//! bridge/surroundings/content/date_host.rs answers the same questions with those of Node.
//!
//! A date is [`Value::Instant`]. A formatter is the record of its language and options, and
//! writes only what [`super::language`] has recorded.
use super::language::{self, Fields, Language, Writer, fields, midnight};
use super::*;
use dui_native_map::{FactValue as F, foundation::fact::Number};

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

pub(super) fn failure(kind: &str, message: &str) -> Js {
    super::failure(kind, text(message))
}
/// What a text of the language reader says is the whole failure.
fn told<T>(answer: Result<T, String>) -> Result<T, Js> {
    answer.map_err(|message| text(&message))
}
pub(super) fn unknown(op: &str) -> Js {
    failure("Error", &format!("{op} is no operation of the converters"))
}

/// The value as the shipped crate reads it. Without a value that is null, a date is its ISO text
/// and a number that is not finite is null.
pub(super) fn fact(v: Js) -> Result<F, Js> {
    Ok(fact_of(&value(v)))
}
pub(super) fn fact_of(value: &Value) -> F {
    match value {
        Value::Missing | Value::Null | Value::Operation(_) => F::Null,
        Value::Bool(value) => F::Bool(*value),
        Value::Number(value) if value.is_finite() => F::Number(Number {
            // A fact has no -0, and a whole number is written without a fraction.
            value: value + 0.,
            whole: value.fract() == 0. && value.abs() < 1e21,
        }),
        Value::Number(_) => F::Null,
        Value::Text(text) => F::Text(text.to_string()),
        Value::Instant(time) => iso_text(*time).map_or(F::Null, F::Text),
        Value::List(_) => F::List(value.items().iter().map(fact_of).collect()),
        Value::Record(_) => F::Record(
            value
                .fields()
                .into_iter()
                .filter(|(_, value)| !matches!(value, Value::Missing | Value::Operation(_)))
                .map(|(name, value)| (name.to_string(), fact_of(&value)))
                .collect(),
        ),
    }
}
pub(super) fn live(fact: &F) -> Outcome {
    Ok(match fact {
        F::Null => nothing(),
        F::Bool(value) => boolean(*value),
        F::Number(number) => numeric(number.value),
        F::Text(value) => text(value),
        F::List(items) => {
            let out = array();
            for item in items {
                append(out, live(item)?)
            }
            out
        }
        F::Record(entries) => {
            let out = fresh();
            for (name, item) in entries {
                set(out, text(name), live(item)?)
            }
            out
        }
    })
}
pub(super) fn nothing() -> Js {
    hold(Value::Null)
}

/// The time that a value stands for where the host takes a date or a number.
fn moment(v: Js) -> Result<f64, Js> {
    match value(v) {
        Value::Instant(time) | Value::Number(time) => Ok(time),
        Value::Missing
        | Value::Null
        | Value::Bool(_)
        | Value::Text(_)
        | Value::List(_)
        | Value::Record(_)
        | Value::Operation(_) => Err(type_error(&format!("{} is not a date", string_value(v)))),
    }
}
fn date(v: Js) -> Result<f64, Js> {
    if let Value::Instant(time) = value(v) {
        return Ok(time);
    }
    Err(type_error(&format!("{} is not a date", string_value(v))))
}
fn clipped(time: f64) -> f64 {
    if fields(time).is_some() {
        time.trunc() + 0.
    } else {
        f64::NAN
    }
}
/// The date at a time in milliseconds, or at the time that a text names.
pub(super) fn date_at(time: Js) -> Outcome {
    let time = match value(time) {
        Value::Text(text) => told(time_in(&text))?,
        Value::Missing => f64::NAN,
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::Instant(_)
        | Value::List(_)
        | Value::Record(_)
        | Value::Operation(_) => as_number(time),
    };
    Ok(hold(Value::Instant(clipped(time))))
}
pub(super) fn time_of(v: Js) -> Outcome {
    Ok(numeric(date(v)?))
}
/// The time of a year, a month from 0, and a day, 1 when it is left out, an hour, a minute and
/// a second. The years 0 to 99 are those of the last century, and a part past its end counts on.
pub(super) fn utc(parts: &[f64]) -> Outcome {
    let part = |place: usize, usual: f64| parts.get(place).copied().unwrap_or(usual).trunc();
    let year = part(0, f64::NAN);
    let year = if (0. ..=99.).contains(&year) {
        1900. + year
    } else {
        year
    };
    let inside = part(3, 0.) * 3_600_000. + part(4, 0.) * 60_000. + part(5, 0.) * 1000.;
    let time = midnight(year, part(1, 0.), part(2, 1.)) + inside;
    Ok(numeric(clipped(time)))
}
/// The date of a day, also in the years below 100.
pub(super) fn day_of(year: Js, month: Js, day: Js) -> Outcome {
    let [year, month, day] = [year, month, day].map(as_number);
    Ok(hold(Value::Instant(midnight(year, month, day))))
}
/// A part of a date, and NaN for one without a time.
pub(super) fn part_of(v: Js, part: Part) -> Outcome {
    let read = |at: Fields| match part {
        Part::Year => at.year,
        Part::Month => at.month,
        Part::Day => at.day,
        Part::Weekday => at.weekday,
        Part::Hour => at.hour,
        Part::Minute => at.minute,
        Part::Second => at.second,
    };
    let at = fields(date(v)?);
    Ok(numeric(at.map_or(f64::NAN, |at| read(at) as f64)))
}
pub(super) fn iso(v: Js) -> Outcome {
    let shown = iso_text(date(v)?);
    let shown = shown.ok_or_else(|| failure("RangeError", "Invalid time value"))?;
    Ok(text(&shown))
}

/// The time that an ISO text names. A date alone counts in UTC, and so does a time with its
/// zone. A text without any digit names none. What another text names is up to the host.
fn time_in(text: &str) -> Result<f64, String> {
    if !text.contains(|c: char| c.is_ascii_digit()) {
        return Ok(f64::NAN);
    }
    let unread = || format!("the date text {text} is not in the ISO form");
    let (day, clock) = text
        .split_once('T')
        .map_or((text, None), |(day, clock)| (day, Some(clock)));
    let sign = if day.starts_with('-') { -1. } else { 1. };
    let (long, day) = day
        .strip_prefix(['+', '-'])
        .map_or((4, day), |rest| (6, rest));
    let mut parts = day.split('-');
    let year = sign * digits(parts.next(), long).ok_or_else(unread)?;
    let mut part = || match parts.next() {
        None => Ok(1.),
        given => digits(given, 2).ok_or_else(unread),
    };
    let (month, day) = (part()?, part()?);
    if parts.next().is_some() {
        return Err(unread());
    }
    let inside = clock.map_or(Some(Some(0.)), time_inside);
    let inside = inside.ok_or_else(unread)?;
    let is_day = (1. ..=12.).contains(&month) && (1. ..=31.).contains(&day);
    Ok(match inside {
        Some(inside) if is_day => midnight(year, month - 1., day) + inside,
        _ => f64::NAN,
    })
}
/// A number of exactly so many digits.
fn digits(text: Option<&str>, count: usize) -> Option<f64> {
    let text = text.filter(|text| text.len() == count)?;
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().ok())?
}
/// The milliseconds of a clock with its zone. A clock that no day has gives none inside.
fn time_inside(clock: &str) -> Option<Option<f64>> {
    let (clock, east) = if let Some(clock) = clock.strip_suffix('Z') {
        (clock, 0.)
    } else {
        let place = clock.find(['+', '-'])?;
        let (clock, zone) = clock.split_at(place);
        let (sign, zone) = zone.split_at(1);
        let hours = digits(zone.get(..2), 2)?;
        let rest = zone.get(2..)?;
        let minutes = digits(Some(rest.strip_prefix(':').unwrap_or(rest)), 2)?;
        if hours > 23. || minutes > 59. {
            return Some(None);
        }
        let zone = hours * 60. + minutes;
        (clock, if sign == "-" { -zone } else { zone })
    };
    let mut parts = clock.split(':');
    let hour = digits(parts.next(), 2)?;
    let minute = digits(parts.next(), 2)?;
    let (second, rest) = match parts.next() {
        None => (0., 0.),
        Some(second) => {
            let (whole, fraction) = second
                .split_once('.')
                .map_or((second, None), |(whole, rest)| (whole, Some(rest)));
            let rest = match fraction {
                None => 0.,
                Some(rest) => {
                    // Only whole milliseconds count.
                    let shown: String = rest.chars().chain("00".chars()).take(3).collect();
                    let known = digits(Some(rest), rest.len()).filter(|_| !rest.is_empty());
                    known.and(digits(Some(&shown), 3))?
                }
            };
            (digits(Some(whole), 2)?, rest)
        }
    };
    if parts.next().is_some() {
        return None;
    }
    let is_end = hour == 24. && minute == 0. && second == 0. && rest == 0.;
    let is_clock = (hour < 24. || is_end) && minute < 60. && second < 60.;
    Some(is_clock.then_some(((hour * 60. + minute - east) * 60. + second) * 1000. + rest))
}

/// A formatter of dates.
pub(super) fn zoned(locale: Js, options: Js) -> Outcome {
    let writer = object([("locale", locale), ("options", options)]);
    made(writer)?;
    Ok(writer)
}
fn made(writer: Js) -> Result<Writer, Js> {
    let (locale, options) = (writer.field("locale"), writer.field("options"));
    let known = options.fields().filter_map(|name| {
        let value = get(options, name);
        (value != NONE).then(|| (string_value(name), string_value(value)))
    });
    told(Writer::new(&tag(locale)?, &known.collect::<Vec<_>>()))
}
fn tag(locale: Js) -> Result<String, Js> {
    if is_string(locale) {
        return Ok(string_value(locale));
    }
    let given = string_value(locale);
    Err(type_error(&format!("{given} is not the tag of a language")))
}
pub(super) fn written_date(writer: Js, time: Js) -> Outcome {
    Ok(text(&told(made(writer)?.text(moment(time)?))?))
}
/// The parts of a written date, each with its `type` and `value`.
pub(super) fn written_parts(writer: Js, time: Js) -> Outcome {
    Ok(listed(told(made(writer)?.parts(moment(time)?))?))
}
pub(super) fn written_range(writer: Js, from: Js, to: Js) -> Outcome {
    let (from, to) = (moment(from)?, moment(to)?);
    Ok(listed(told(made(writer)?.range(from, to))?))
}
fn listed(parts: Vec<(&str, String)>) -> Js {
    let out = array();
    for (kind, part) in parts {
        let part = object([("type", text(kind)), ("value", text(&part))]);
        append(out, part)
    }
    out
}
/// The types of the parts, which no date changes.
pub(super) fn part_types(writer: Js) -> Outcome {
    let out = array();
    for kind in made(writer)?.kinds() {
        append(out, text(kind))
    }
    Ok(out)
}
/// Whether the hours count to 12 only.
pub(super) fn is_half_day(writer: Js) -> Result<bool, Js> {
    Ok(made(writer)?.is_half_day())
}
fn known(locale: Js) -> Result<&'static Language, Js> {
    told(language::language(&tag(locale)?))
}
/// Whether the hours of the language count to 24.
pub(super) fn is_day_long(locale: Js) -> Result<bool, Js> {
    Ok(known(locale)?.has_long_day())
}
pub(super) fn language_of(locale: Js) -> Outcome {
    Ok(text(&known(locale)?.language))
}
/// The region of a locale, or the usual one of its language.
pub(super) fn region_of(locale: Js) -> Outcome {
    Ok(text(&told(language::region(&tag(locale)?))?))
}
/// The first day of the week, from 1 for Monday.
pub(super) fn first_day(locale: Js) -> Outcome {
    Ok(numeric(told(language::first_day(&tag(locale)?))?))
}
/// None of the recorded languages has capitals of its own.
pub(super) fn upper(word: Js, locale: Js) -> Outcome {
    known(locale)?;
    Ok(text(&string_value(word).to_uppercase()))
}

/// A writer of whole numbers with at least so many digits.
pub(super) fn counter(locale: Js, digits: Js) -> Outcome {
    known(locale)?;
    let least = if digits == NONE {
        1.
    } else {
        as_number(digits).floor()
    };
    if !(1. ..=21.).contains(&least) {
        let message = "minimumIntegerDigits value is out of range.";
        return Err(failure("RangeError", message));
    }
    Ok(object([("locale", locale), ("digits", numeric(least))]))
}
pub(super) fn counted(counter: Js, number: Js) -> Outcome {
    let number = as_number(number);
    if !(0. ..1e15).contains(&number) || number.fract() != 0. {
        let message = format!("how a language writes the number {number} is not recorded");
        return Err(text(&message));
    }
    let width = as_number(counter.field("digits")) as usize;
    let digits = format!("{number:0>width$}");
    Ok(text(&known(counter.field("locale"))?.digits(&digits)))
}

#[cfg(test)]
#[path = "date_host_tests.rs"]
mod tests;
