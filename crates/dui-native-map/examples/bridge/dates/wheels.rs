//! Rows of scrolling date and time columns. The shipped crate selects the
//! rows and their style. Intl writes the words and digits of the locale.
use super::*;
use std::cell::Cell;

/// Writes the numbers of one column. Its formatter is made for the first
/// number that needs one.
pub(super) struct Digits {
    form: Js,
    locale: Js,
    writer: Cell<Js>,
}
impl Digits {
    fn new(form: Js, locale: Js) -> Self {
        Self {
            form,
            locale,
            writer: Cell::new(NONE),
        }
    }
    pub(super) fn write(&self, value: Js) -> Outcome {
        let literal = self.form.field("literal");
        if literal != NONE {
            return Ok(literal);
        }
        if self.writer.get() == NONE {
            let options = object([
                ("minimumIntegerDigits", self.form.field("digits")),
                ("useGrouping", boolean(false)),
            ]);
            self.writer
                .set(intl("NumberFormat", &[self.locale, options])?)
        }
        let part = |key| fallback(self.form.field(key), || text(""));
        let number = method(self.writer.get(), "format", &[value])?;
        Ok(add(add(part("prefix"), number), part("suffix")))
    }
}
/// How the installed words write a year. Without any it has plain digits.
pub(super) fn year_digits(forms: Js, locale: Js) -> Result<Option<Digits>, Js> {
    if !truth(forms) {
        return Ok(None);
    }
    let form = plan(Calendar::YearText, object([("year", forms.field("year"))]))?;
    Ok(Some(Digits::new(form, locale)))
}

pub(super) fn numbers(rule: Js, values: Js) -> Outcome {
    let chosen = values.field("chosen");
    let found = plan(
        Calendar::Numbers,
        object([
            ("side", rule.field("side")),
            ("digits", rule.field("digits")),
            ("count", values.field("count")),
            ("chosen", if chosen == NONE { numeric(0.) } else { chosen }),
        ]),
    )?;
    Ok(fallback(found, blank))
}

pub(super) fn places(format: Js, locale: Js) -> Outcome {
    let writer = writers::zoned(locale, format)?;
    let parts = method(writer, "formatToParts", &[numeric(0.)])?;
    let types = mapped(parts, |_, part| Ok(part.field("type")))?;
    plan(
        Calendar::Places,
        object([("format", format), ("types", types)]),
    )
}

// Date.UTC treats the years 0 to 99 in a special way. Take the boundaries
// from it before the visible rows and closed runs are selected.
fn boundaries(columns: Js, selected: Js) -> Outcome {
    let year = part_number(selected, "FullYear")?;
    let month = part_number(selected, "Month")?;
    let day = part_number(selected, "Date")?;
    let years = fresh();
    let mut months = NONE;
    for name in columns.fields() {
        let column = get(columns, name);
        let of = column.field("of");
        let of = if of == NONE { name } else { of };
        if equal(of, text("month")) {
            months = array();
            for index in 0..13 {
                append(months, utc(&[year, f64::from(index)])?)
            }
        }
        if equal(of, text("year")) {
            let rows = as_number(column.field("rows"));
            let mut offset = -rows;
            while offset <= rows + 1. {
                set(years, numeric(year + offset), utc(&[year + offset, 0.])?);
                offset += 1.
            }
        }
    }
    let last = date_at(utc(&[year, month + 1., 0.])?)?;
    Ok(object([
        ("year", numeric(year)),
        ("month", numeric(month)),
        ("day", numeric(day)),
        ("years", years),
        ("months", months),
        ("selected", instant(selected)?),
        ("start", utc(&[year, month])?),
        ("days", utc_part(last, "Date")?),
        ("midnight", utc(&[year, month, day])?),
        ("hour", utc_part(selected, "Hours")?),
        ("minute", utc_part(selected, "Minutes")?),
        ("second", utc_part(selected, "Seconds")?),
    ]))
}

/// A date of a column in the installed words, or through Intl.
fn date_text(style: Js, writer: Js, locale: Js, time: Js) -> Outcome {
    let months = style.field("months");
    if truth(months) {
        let word = get(months, utc_part(date_at(time)?, "Month")?);
        return if style.yes("capital") {
            writers::capital(word, locale)
        } else {
            Ok(word)
        };
    }
    let join = style.field("join");
    if join == NONE {
        return method(writer, "format", &[time]);
    }
    let words = array();
    for part in entries(method(writer, "formatToParts", &[time])?) {
        if !part.is("type", "literal") {
            append(words, part.field("value"))
        }
    }
    joined(words, join)
}

fn dated_rows(slots: Js, name: Js, rows: Js, style: Js, today: Js, locale: Js) -> Outcome {
    let writer = if style.yes("months") {
        NONE
    } else {
        writers::utc_writer(locale, style.field("format"))?
    };
    let write = |time| date_text(style, writer, locale, time);
    let shown = mapped(rows, |_, value| {
        if equal(value, text("today")) {
            Ok(today)
        } else {
            write(value)
        }
    })?;
    set(slots, name, shown);
    let widest = style.field("widest");
    if truth(widest) {
        // Measure all distinct names in the reference year of the converter.
        let samples = array();
        for month in 0..12 {
            let word = write(utc(&[2018., f64::from(month), 25.])?)?;
            if !includes(samples, word) {
                append(samples, word)
            }
        }
        set(slots, widest, list(&[joined(samples, text("\n"))?]))
    }
    Ok(NONE)
}

pub(super) fn wheels(columns: Js, values: Js, locale: Js) -> Outcome {
    let selected = values.field("selected");
    if !truth(selected) {
        return Ok(blank());
    }
    let words = values.field("words");
    let (first, last) = (values.field("first"), values.field("last"));
    let input = spread(
        boundaries(columns, selected)?,
        object([
            ("columns", columns),
            ("minuteStep", values.field("minuteStep")),
            ("secondStep", values.field("secondStep")),
            ("is24Hour", values.field("is24Hour")),
            ("first", instant(first)?),
            ("last", instant(last)?),
            ("fromYear", year_of(first)?),
            ("toYear", year_of(last)?),
            ("firstYear", values.field("firstYear")),
            ("lastYear", values.field("lastYear")),
            (
                "today",
                if words.yes("today") {
                    instant(values.field("today"))?
                } else {
                    NONE
                },
            ),
            ("periods", words.field("periods")),
            ("forms", words.field("wheels")),
        ]),
    );
    let found = whole(plan(Calendar::WheelText, input)?, "slots", "prepare(...)")?;
    let rows = found.field("slots");
    let slots = fresh();
    for name in rows.fields() {
        let style = get(found.field("styles"), name);
        let column = get(rows, name);
        let pad = style.field("pad");
        if style.yes("number") {
            let digits = Digits::new(style.field("number"), locale);
            set(slots, name, mapped(column, |_, n| digits.write(n))?)
        } else if truth(pad) {
            // The host enforces its own limit on the length of a string.
            let shown = mapped(column, |_, n| {
                method(js_string(n), "padStart", &[pad, text("0")])
            })?;
            set(slots, name, shown)
        } else if style.yes("format") || style.yes("months") {
            dated_rows(slots, name, column, style, words.field("today"), locale)?;
        } else {
            set(slots, name, column)
        }
    }
    Ok(object([
        ("slots", slots),
        ("numbers", found.field("numbers")),
    ]))
}

fn is_day_long(locale: Js) -> Result<bool, Js> {
    let writer = writers::zoned(locale, object([("hour", text("numeric"))]))?;
    let options = method(writer, "resolvedOptions", &[])?;
    Ok(options.is("hourCycle", "h23") || options.is("hourCycle", "h24"))
}

/// The wheels whose columns the rule names. With `units` they count a
/// duration, and else they show the chosen date.
pub(super) fn dated(rule: Js, values: Js, locale: Js) -> Outcome {
    let units = rule.field("units");
    let date = if truth(units) {
        let seconds = values.field("seconds");
        if seconds == NONE {
            NONE
        } else {
            date_at(numeric(as_number(seconds) * 1000.))?
        }
    } else {
        values.field("selected")
    };
    if !truth(date) {
        return Ok(blank());
    }
    let mut is_long = boolean(true);
    if !truth(units) {
        is_long = values.field("is24Hour");
        if absent(is_long) {
            is_long = boolean(is_day_long(locale)?)
        }
    }
    let (columns, side) = (rule.field("columns"), rule.field("side"));
    let rules = plan(
        Calendar::WheelRules,
        object([("columns", columns), ("side", side)]),
    )?;
    let shown = object([("selected", date), ("is24Hour", is_long)]);
    let slots = wheels(rules, shown, locale)?.field("slots");
    plan(
        Calendar::Named,
        object([
            ("columns", columns),
            ("side", side),
            ("units", units),
            ("slots", slots),
            ("hour", utc_part(date, "Hours")?),
            ("is24Hour", is_long),
        ]),
    )
}

/// The wheels of a timer, whose columns start at nothing, and the name beside
/// each.
pub(super) fn timer(rule: Js, values: Js, columns: Js, locale: Js) -> Outcome {
    let usual = rule.field("timer");
    let seconds = values.field("seconds");
    let requests = plan(
        Calendar::TimerRequests,
        object([
            ("columns", columns),
            ("seconds", seconds),
            ("wheels", rule.field("wheels")),
            ("usual", usual),
        ]),
    )?;
    let requests = whole(requests, "columns", "prepare(...)")?;
    let time = date_at(numeric(as_number(seconds) * 1000.))?;
    let shown = object([("selected", time), ("is24Hour", boolean(true))]);
    let found = wheels(requests.field("columns"), spread(values, shown), locale)?;
    let slots = found.field("slots");
    let names = values.field("words").field("timer");
    let widest = fallback(names.field("widest"), || usual);
    let labels = requests.field("labels");
    for column in labels.fields() {
        let request = get(labels, column);
        let name = if truth(names) {
            method(names, &string_value(column), &[request.field("value")])?
        } else {
            request.field("usual")
        };
        set(slots, request.field("label"), list(&[name]));
        let room = fallback(get(widest, request.field("plural")), || get(widest, column));
        set(slots, request.field("widest"), list(&[room]))
    }
    Ok(found)
}
