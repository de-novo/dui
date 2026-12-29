//! Check the texts that a hand entered in a dialog. Each error word can be an
//! application callback, so it is asked for only when it shows.
use super::*;

/// The date a text names in the order of the locale's own short date.
pub(super) fn date_in(text: Js, writer: Js) -> Outcome {
    let sample = method(writer, "formatToParts", &[date_at(numeric(0.))?])?;
    let fields = plan(
        Calendar::EnteredDate,
        object([("text", text), ("parts", sample)]),
    )?;
    if !truth(fields) {
        return Ok(NONE);
    }
    // Date.UTC would move a year below 100 into the last century.
    let date = date_at(numeric(0.))?;
    let month = numeric(as_number(fields.field("month")) - 1.);
    let parts = [fields.field("year"), month, fields.field("day")];
    method(date, "setUTCFullYear", &parts)?;
    Ok(date)
}

fn say(values: Js, name: &str) -> Outcome {
    let own = values.field(&format!("{name}Error"));
    if !absent(own) {
        return Ok(own);
    }
    let errors = values.field("words").field("errors");
    if absent(errors.field(name)) {
        return Ok(NONE);
    }
    method(errors, name, &[])
}

/// What a dialog with these entries shows. `values` keeps the original dates
/// for the headline. Nothing when all entries pass.
pub(super) fn facts(sort: Js, values: Js, writer: Js) -> Outcome {
    let entered = values.field("entered");
    let request = plan(
        Calendar::EntryRequest,
        object([
            ("sort", sort),
            ("length", entered.field("length")),
            ("entered", entered),
            ("is24Hour", values.field("is24Hour")),
        ]),
    )?;
    if !truth(request) {
        return Ok(NONE);
    }
    if request.yes("time") {
        let messages = object([("time", say(values, "time")?)]);
        let writes = prepared(
            Text::Messages,
            object([
                ("time", request.field("time")),
                ("entered", entered),
                ("messages", messages),
            ]),
        )?;
        return Ok(write(writes, "values", fresh()));
    }
    let read = mapped(entered, |_, text| date_in(text, writer))?;
    let dates = mapped(read, |_, date| instant(date))?;
    let checked = plan(
        Calendar::Entry,
        object([
            ("dates", dates),
            ("first", instant(values.field("first"))?),
            ("last", instant(values.field("last"))?),
        ]),
    )?;
    let messages = fresh();
    let mut is_silent = true;
    for (index, key) in entries(checked.field("messages")).enumerate() {
        let message = if truth(key) {
            say(values, &string_value(key))?
        } else {
            NONE
        };
        is_silent &= message == NONE;
        define(messages, numeric(index as f64), message)
    }
    let order = checked.yes("reversed") && is_silent;
    if order {
        set(messages, numeric(0.), say(values, "order")?)
    }
    let writes = prepared(
        Text::Messages,
        object([
            ("dates", dates),
            ("entered", entered),
            ("messages", messages),
            ("order", boolean(order)),
        ]),
    )?;
    if !truth(writes) {
        return Ok(NONE);
    }
    let kept = if length(read) > 1 {
        object([("selected", at(read, 0)), ("end", at(read, 1))])
    } else {
        fresh()
    };
    Ok(write(writes, "values", kept))
}
