//! Read the dates, times and clock texts an application gives.
use super::*;

pub(super) fn of_fields(value: Js) -> Outcome {
    let source = fallback(value.field("arguments"), || value);
    let fields = object(
        ["year", "month", "day", "hour", "minute", "second"].map(|key| (key, source.field(key))),
    );
    let input = plan(Calendar::DateInput, fields)?;
    if truth(input) {
        utc_date(input.field("utc"))
    } else {
        Ok(input)
    }
}
fn utc_date(parts: Js) -> Outcome {
    let parts: Vec<_> = entries(parts).map(as_number).collect();
    date_at(utc(&parts)?)
}

/// The instant a value names. A value without a zone counts in UTC, and an
/// instant shows the wall time of `zone`.
pub(super) fn date_of(value: Js, zone: Js) -> Outcome {
    let zone = if zone == NONE { text("UTC") } else { zone };
    if is_record(value) {
        return of_fields(value);
    }
    if !is_string(value) && !finite(value) {
        return Ok(NONE);
    }
    let input = plan(Calendar::DateInput, value)?;
    if input.yes("utc") {
        return utc_date(input.field("utc"));
    }
    let date = date_at(input.field("input"))?;
    if !finite(instant(date)?) {
        return Ok(NONE);
    }
    if !input.yes("instant") || equal(zone, text("UTC")) {
        return Ok(date);
    }
    let options = object([("timeZone", zone), ("hourCycle", text("h23"))]);
    for key in ["year", "month", "day", "hour", "minute", "second"] {
        set(options, text(key), text("numeric"))
    }
    let writer = zoned(text(LOCALE), options)?;
    let fields = fresh();
    for part in entries(written_parts(writer, date)?) {
        let number = numeric(as_number(part.field("value")));
        define(fields, part.field("type"), number)
    }
    of_fields(fields)
}

pub(super) fn seconds_of(value: Js) -> Outcome {
    if finite(value) {
        return Ok(value);
    }
    if !is_record(value) {
        return Ok(NONE);
    }
    let source = fallback(value.field("arguments"), || value);
    let part = |key| {
        let part = source.field(key);
        if part == NONE { numeric(0.) } else { part }
    };
    let (hours, minutes, seconds) = (part("hours"), part("minutes"), part("seconds"));
    // JS addition concatenates strings, unlike the multiplications before it.
    if is_string(seconds) || is_object(seconds) {
        return Ok(NONE);
    }
    let number = |part| numeric(as_number(part));
    plan(
        Calendar::Duration,
        object([
            ("hours", number(hours)),
            ("minutes", number(minutes)),
            ("seconds", number(seconds)),
        ]),
    )
}

pub(super) fn formatted(format: Js, date: Js, locale: Js) -> Outcome {
    let locale = if locale == NONE { text(LOCALE) } else { locale };
    let request = object([
        ("format", format),
        ("year", part_of(date, Part::Year)?),
        ("month", numeric(part_number(date, Part::Month)? + 1.)),
        ("day", part_of(date, Part::Day)?),
        ("hour", part_of(date, Part::Hour)?),
        ("minute", part_of(date, Part::Minute)?),
        ("second", part_of(date, Part::Second)?),
    ]);
    let parts = prepared(Text::Pattern, request)?;
    if absent(parts) {
        return Ok(NONE);
    }
    let words = mapped(parts, |_, part| {
        if is_string(part) {
            return Ok(part);
        }
        let options = spread(object([("timeZone", text("UTC"))]), part.field("options"));
        let shown = written_parts(zoned(locale, options)?, date)?;
        let found = entries(shown).find(|one| equal(one.field("type"), part.field("type")));
        Ok(fallback(found.unwrap_or(NONE).field("value"), || text("")))
    })?;
    joined(words, text(""))
}

/// Replace the arguments of a clock with the text it shows.
pub(super) fn with_clock_text(rules: Js, node: Js, locale: Js) -> Outcome {
    let kind = node.field("type");
    let name = if absent(kind) {
        NONE
    } else {
        if !is_string(kind) {
            return Err(failure("TypeError", "node.type?.split is not a function"));
        }
        let path = string_value(kind);
        text(path.rsplit('.').next().unwrap_or(&path))
    };
    let rule = own_field(rules, name);
    if !truth(rule) {
        return Ok(node);
    }
    let names = without(rule, &["writes"]);
    let given = node.field("arguments");
    let args = fresh();
    for role in names.fields() {
        let key = get(names, role);
        define(args, key, own_field(given, key))
    }
    let named = |role| get(args, names.field(role));
    let time = named("time");
    let request = plan(
        Calendar::ClockRequest,
        object([
            ("rule", rule),
            ("args", args),
            ("numeric", boolean(is_number(time))),
        ]),
    )?;
    let date = if request.yes("parse") {
        date_of(time, fallback(named("zone"), || NONE))?
    } else {
        NONE
    };
    let shown = if request.yes("elapsed") {
        let seconds = seconds_of(fallback(named("elapsed"), || numeric(0.)))?;
        prepared(
            Text::Elapsed,
            object([("seconds", seconds), ("format", named("format"))]),
        )?
    } else {
        prepared(
            Text::Clock,
            object([
                ("rule", names),
                ("args", args),
                ("instant", request.field("instant")),
                ("valid", boolean(truth(date))),
            ]),
        )?
    };
    let language = if absent(locale) {
        text(LOCALE)
    } else {
        if !is_string(locale) {
            return Err(failure("TypeError", "locale?.replaceAll is not a function"));
        }
        text(&string_value(locale).replace('_', "-"))
    };
    let format = shown.field("format");
    let pattern = !absent(format);
    let words = if !truth(date) || shown.yes("reason") {
        shown.field("text")
    } else if pattern {
        formatted(format, date, language)?
    } else {
        let cycle = if shown.yes("long") { "h23" } else { "h12" };
        let options = object([
            ("timeZone", text("UTC")),
            ("hour", text("numeric")),
            ("minute", text("2-digit")),
            ("hourCycle", text(cycle)),
        ]);
        written_date(zoned(language, options)?, date)?
    };
    let result = plan(
        Calendar::ClockText,
        object([
            ("name", kind),
            ("text", words),
            ("reason", shown.field("reason")),
            ("pattern", boolean(pattern)),
            ("plain", boolean(!request.yes("elapsed") && !pattern)),
        ]),
    )?;
    let rest = fresh();
    for key in fallback(given, fresh).fields() {
        if !includes(request.field("remove"), key) {
            define(rest, key, get(given, key))
        }
    }
    if result.yes("unknown") {
        let unknown = result.field("unknown");
        return Ok(spread(
            node,
            object([("arguments", rest), ("unknown", unknown)]),
        ));
    }
    let rest = write(rest, "text", result.field("text"));
    Ok(write(node, "arguments", rest))
}
