//! The texts of a date control: one date, a range, or a control for each part.
use super::*;

/// Two dates as a platform joins them: the year stands with each when they
/// have different ones, and with the second unless both are in the year of
/// the date `current` names.
fn range(rule: Js, values: Js, locale: Js) -> Outcome {
    let (selected, end) = (values.field("selected"), values.field("end"));
    let join = rule.field("join");
    if !truth(selected) || !truth(end) {
        let words = values.field("words").field("unset");
        let words = get(words, rule.field("unset"));
        return if absent(words) {
            Ok(NONE)
        } else {
            joined(words, join)
        };
    }
    let current = rule.field("current");
    let is_taken = ["selected", "end", "words"].map(|key| rule.is("current", key));
    let current = if is_taken.contains(&true) {
        NONE
    } else {
        own_field(values, current)
    };
    let short = plan(
        Calendar::Range,
        object([
            ("selected", year_of(selected)?),
            ("end", year_of(end)?),
            ("current", year_of(current)?),
        ]),
    )?;
    if short == NONE {
        let message = "undefined is not iterable (cannot read property Symbol(Symbol.iterator))";
        return Err(failure("TypeError", message));
    }
    let written = |date, index| {
        let form = if truth(at(short, index)) {
            "format"
        } else {
            "dated"
        };
        let writer = writers::utc_writer(locale, rule.field(form))?;
        method(writer, "format", &[date])
    };
    joined(list(&[written(selected, 0)?, written(end, 1)?]), join)
}

/// A date as controls of the kind `fields`, one for each part of it and each
/// mark between two, for a platform that gives every part a room of its own.
pub(super) fn fields(rule: Js, values: Js, locale: Js) -> Outcome {
    let date = own_field(values, rule.field("of"));
    if !truth(date) {
        return Ok(NONE);
    }
    let format = writers::with_hour(rule.field("format"), locale)?;
    let writer = writers::utc_writer(locale, format)?;
    let is_short = method(writer, "resolvedOptions", &[])?.yes("hour12");
    plan(
        Calendar::Fields,
        object([
            ("fields", rule.field("fields")),
            ("long", boolean(!is_short)),
            ("parts", method(writer, "formatToParts", &[date])?),
            ("language", writers::language_of(locale)?),
        ]),
    )
}

pub(super) fn date(rule: Js, values: Js, locale: Js) -> Outcome {
    if rule.yes("dated") {
        return range(rule, values, locale);
    }
    let date = own_field(values, rule.field("of"));
    let format = fallback(own_field(values, rule.field("override")), || {
        rule.field("format")
    });
    if !truth(date) {
        return Ok(NONE);
    }
    let writer = writers::utc_writer(locale, writers::with_hour(format, locale)?)?;
    let join = rule.field("join");
    let end = values.field("end");
    // A range is written once, with what both ends share left out.
    let parts = if rule.yes("range") && join == NONE && truth(end) {
        method(writer, "formatRangeToParts", &[date, end])?
    } else {
        method(writer, "formatToParts", &[date])?
    };
    let spaced = plan(
        Calendar::Written,
        object([
            ("parts", parts),
            ("join", join),
            ("language", writers::language_of(locale)?),
            ("narrow", boolean(rule.yes("narrow"))),
        ]),
    )?;
    if rule.yes("capital") {
        writers::capital(spaced, locale)
    } else {
        Ok(spaced)
    }
}

pub(super) fn clock(rule: Js, time: Js) -> Outcome {
    let given = object(["hour", "minute", "is24Hour"].map(|key| (key, time.field(key))));
    plan(Calendar::Clock, spread(rule, given))
}

pub(super) fn timer(names: Js, seconds: Js, columns: Js) -> Outcome {
    let parts = plan(Calendar::Parts, seconds)?;
    prepared(
        Text::Timer,
        object([("names", names), ("columns", columns), ("parts", parts)]),
    )
}

/// The slots of the numbers that a control writes by itself, for a language
/// whose digits (`zero` is the first one) are not those of the look.
pub(super) fn own_digits(rule: Js, values: Js, found: Js) -> Outcome {
    let zero = values.field("words").field("zero");
    if !truth(zero) {
        return Ok(NONE);
    }
    let (slots, numbers) = (found.field("slots"), found.field("numbers"));
    let when = |has: bool, value| if has { value } else { NONE };
    let has_clock = rule.yes("clock");
    prepared(
        Text::Digits,
        object([
            ("zero", zero),
            ("days", when(rule.yes("grid"), numbers.field("days"))),
            ("dial", boolean(numbers.field("hour") != NONE)),
            ("long", values.field("is24Hour")),
            ("hour", when(has_clock, slots.field("hour"))),
            ("minute", when(has_clock, slots.field("minute"))),
        ]),
    )
}
