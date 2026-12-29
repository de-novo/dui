//! The days, weeks and years around the date on show. The host turns fields
//! into instants. Everything counts in UTC.
use super::*;

/// The first day of a month, `offset` months after the one of `date`.
fn month_start(date: Js, offset: f64) -> Outcome {
    let year = part_number(date, "FullYear")?;
    let month = part_number(date, "Month")?;
    date_at(utc(&[year, month + offset, 1.])?)
}

/// The numbers of the grid of days. A day outside the month on show has none.
/// `hasRows` counts the weeks of the month, and `isFilled` is a month with the
/// days around it.
fn grid(action: Calendar, shown: Js, values: Js) -> Outcome {
    let start = month_start(shown, 0.)?;
    let others = values.field("others");
    let others = if others == NONE { array() } else { others };
    let week_start = values.field("weekStart");
    let input = object([
        ("start", instant(start)?),
        ("next", instant(month_start(shown, 1.)?)?),
        ("weekday", utc_part(start, "Day")?),
        ("selected", instant(values.field("selected"))?),
        ("others", mapped(others, |_, date| instant(date))?),
        ("end", instant(values.field("end"))?),
        ("today", instant(values.field("today"))?),
        ("first", instant(values.field("first"))?),
        ("last", instant(values.field("last"))?),
        (
            "weekStart",
            if week_start == NONE {
                numeric(0.)
            } else {
                week_start
            },
        ),
        ("hasRows", boolean(values.yes("hasRows"))),
        ("isFilled", boolean(values.yes("isFilled"))),
    ]);
    plan(action, input)
}
pub(super) fn days(values: Js) -> Outcome {
    grid(Calendar::Days, values.field("shown"), values)
}
/// The first day of the month after the one on show, and the numbers of its
/// grid under names of their own.
pub(super) fn following(values: Js) -> Outcome {
    let next = month_start(values.field("shown"), 1.)?;
    let numbers = grid(Calendar::Following, next, values)?;
    Ok(object([("shown", next), ("numbers", numbers)]))
}

pub(super) fn weekday_names(start: Js, locale: Js, style: Js) -> Outcome {
    let language = writers::language_of(locale)?;
    let week = plan(
        Calendar::Weekdays,
        object([
            ("start", start),
            ("language", language),
            ("letters", style.field("letters")),
            ("weekday", style.field("weekday")),
        ]),
    )?;
    let format = object([("weekday", need(week, "weekday")?)]);
    let writer = writers::utc_writer(locale, format)?;
    let count = week.field("count");
    let count = if count == NONE {
        f64::INFINITY
    } else {
        as_number(count)
    };
    mapped(week.field("dates"), |_, time| {
        let word = slice(method(writer, "format", &[time])?, 0., count);
        if style.yes("upper") {
            method(word, "toLocaleUpperCase", &[locale])
        } else {
            Ok(word)
        }
    })
}

pub(in super::super) fn week_start(locale: Js) -> Outcome {
    let region = intl("Locale", &[locale])?;
    let mut info = NONE;
    if !absent(region.field("getWeekInfo")) {
        info = method(region, "getWeekInfo", &[])?
    }
    let info = fallback(info, || region.field("weekInfo"));
    plan(Calendar::WeekStart, info.field("firstDay"))
}

pub(super) fn week(week: Js, locale: Js, start: Js) -> Outcome {
    let start = if start == NONE {
        week_start(locale)?
    } else {
        start
    };
    let region = method(intl("Locale", &[locale])?, "maximize", &[])?.field("region");
    let year = as_number(week.field("yearForWeekOfYear"));
    let new_year = utc(&[year, 0., 1.])?;
    let range = plan(
        Calendar::Week,
        object([
            ("newYear", new_year),
            ("weekday", utc_part(date_at(new_year)?, "Day")?),
            ("weekStart", start),
            ("region", region),
            ("weekOfYear", week.field("weekOfYear")),
        ]),
    )?;
    Ok(object([
        ("selected", date_at(range.field("selected"))?),
        ("end", date_at(range.field("end"))?),
    ]))
}

/// The days of the month before and of the month after that fill `weeks` rows.
/// With `leads` a month that begins on the first day of a week still comes
/// after a week of the month before.
pub(super) fn around(shown: Js, month: Js, rows: Js) -> Outcome {
    let start = as_number(instant(month_start(shown, 0.)?)?);
    let before = date_at(numeric(start - DAY))?;
    plan(
        Calendar::Around,
        object([
            ("days", month.field("days")),
            ("firstWeekday", month.field("firstWeekday")),
            ("weeks", rows.field("weeks")),
            ("leads", boolean(rows.yes("leads"))),
            ("previous", utc_part(before, "Date")?),
        ]),
    )
}

/// The slot of each day of the month on show that the application decorates.
pub(super) fn decorations(shown: Js, decorations: Js) -> Outcome {
    let positions = plan(
        Calendar::Decorations,
        object([
            ("start", instant(month_start(shown, 0.)?)?),
            ("next", instant(month_start(shown, 1.)?)?),
            (
                "dates",
                mapped(decorations, |_, entry| instant(entry.field("date")))?,
            ),
        ]),
    )?;
    let out = fresh();
    for slot in positions.fields() {
        let entry = get(decorations, get(positions, slot));
        define(out, slot, list(&[entry.field("decoration")]))
    }
    Ok(out)
}

/// The numbers of the days of one month that the application does not allow.
pub(super) fn closed(allowed: Js, shown: Js) -> Outcome {
    let year = part_number(shown, "FullYear")?;
    let month = part_number(shown, "Month")?;
    let start = as_number(utc(&[year, month, 1.])?);
    let next = as_number(utc(&[year, month + 1., 1.])?);
    let keys = array();
    let mut time = start;
    while time < next {
        let day = method(date_at(numeric(time))?, "toISOString", &[])?;
        append(keys, slice(day, 0., 10.));
        time += DAY
    }
    plan(
        Calendar::Closed,
        object([
            ("year", js_string(numeric(year))),
            ("keys", keys),
            ("days", allowed.field("days")),
            ("years", allowed.field("years")),
        ]),
    )
}

pub(super) fn years(rule: Js, values: Js, written: &dyn Fn(Js) -> Outcome) -> Outcome {
    let [first, last, selected, today] =
        ["first", "last", "selected", "today"].map(|key| values.field(key));
    let window = plan(
        Calendar::Years,
        object([
            ("columns", rule.field("columns")),
            ("least", rule.field("least")),
            ("above", rule.field("above")),
            ("first", instant(first)?),
            ("last", instant(last)?),
            ("from", year_of(first)?),
            ("to", year_of(last)?),
            ("selected", year_of(selected)?),
            ("today", year_of(today)?),
        ]),
    )?;
    if !truth(window) {
        return Ok(NONE);
    }
    let start = as_number(window.field("start"));
    let years = array();
    for index in 0..as_number(window.field("length")) as u32 {
        append(years, written(numeric(start + f64::from(index)))?)
    }
    Ok(object([
        ("slots", object([("years", years)])),
        ("numbers", window.field("numbers")),
    ]))
}
