//! Month positions count UTC days. A calendar with adjacent days painted in
//! the same grid clips a range to this month instead of extending it.
use super::*;

pub(super) fn days(v: &F) -> Option<F> {
    let start = n(v, "start")?;
    let next = n(v, "next")?;
    let days = (next - start) / DAY;
    let weekday = (n(v, "weekday")? - n(v, "weekStart")? + 7.) % 7.;
    let place = |date: f64| {
        (start..next)
            .contains(&date)
            .then(|| ((date - start) / DAY).floor())
    };
    let mut out = F::object([("days", num(days)), ("firstWeekday", num(weekday))]);
    if yes(v, "hasRows") {
        out.put("rows", num(((weekday + days) / 7.).ceil()));
    }
    let selected = n(v, "selected");
    let others = v.at("others").items().iter().filter_map(F::number);
    for (at, day) in selected
        .into_iter()
        .chain(others)
        .filter_map(place)
        .enumerate()
    {
        out.put(&numbered("index", at), num(day));
    }
    let end = n(v, "end");
    // Preserve field order even when the last day is a clipped range end.
    out.put("range-end", end.and_then(place).map_or(F::Null, num));
    put(&mut out, "today", n(v, "today").and_then(place));
    put(
        &mut out,
        "first-enabled",
        n(v, "first").and_then(place).filter(|p| *p != 0.),
    );
    put(
        &mut out,
        "last-enabled",
        n(v, "last").filter(|t| *t < next - DAY).and_then(place),
    );
    if let (Some(a), Some(b)) = (selected, end)
        && b >= start
        && a < next
    {
        if yes(v, "isFilled") {
            if a >= start && b >= next {
                out.put("range-end", num(days - 1.));
            }
        } else {
            if a < start {
                out.put("index", num(-1.));
            }
            if b >= next {
                out.put("range-end", num(days));
            }
        }
    }
    if out.at("range-end") == &F::Null {
        out.assign("range-end", None);
    }
    Some(out)
}

pub(super) fn around(v: &F) -> Option<F> {
    let first = n(v, "firstWeekday")?;
    let lead = if yes(v, "leads") && first == 0. {
        7.
    } else {
        first
    };
    let after = n(v, "weeks")? * 7. - lead - n(v, "days")?;
    // The rows surrounding a month cannot include more than a full
    // adjacent month. Reject malformed sizes before allocating rows.
    if !(0. ..=7.).contains(&lead) || after > 31. {
        return None;
    }
    let mut out = F::object([]);
    for (key, count, last) in [("before", lead, n(v, "previous")?), ("after", after, after)] {
        if count > 0. {
            let rows = (0..count as u32)
                .map(|i| F::Text(js_text(last - count + 1. + f64::from(i))))
                .collect();
            out.put(key, F::List(rows));
        }
    }
    Some(out)
}

pub(super) fn week(v: &F) -> Option<F> {
    let before = (n(v, "weekday")? - n(v, "weekStart")? + 7.) % 7.;
    let offset =
        if 7. - before < n(v, "minimalDays").or_else(|| v.string("region").map(locale::minimum))? {
            7.
        } else {
            0.
        };
    let first = n(v, "newYear")? - before * DAY + offset * DAY;
    let selected = first + (n(v, "weekOfYear")? - 1.) * 7. * DAY;
    Some(F::object([
        ("selected", num(selected)),
        ("end", num(selected + 6. * DAY)),
    ]))
}

// Only indices cross back to the host. Decorations can retain opaque SDK objects.
pub(super) fn decorations(v: &F) -> Option<F> {
    let start = n(v, "start")?;
    let next = n(v, "next")?;
    let mut out = F::object([]);
    for (at, date) in v.at("dates").items().iter().enumerate() {
        if let Some(t) = date.number().filter(|t| (start..next).contains(t)) {
            out.put(
                &format!("decoration-{}", js_text(((t - start) / DAY).floor() + 1.)),
                index(at)?,
            );
        }
    }
    Some(out)
}

pub(super) fn closed(v: &F) -> Option<F> {
    let open = if v.has("years") {
        v.at("years").field(v.string("year")?)? == &F::Bool(true)
    } else {
        true
    };
    let mut out = F::object([]);
    for (at, key) in v.at("keys").items().iter().enumerate() {
        if !open || (v.has("days") && v.at("days").field(key.text()?)? == &F::Bool(false)) {
            out.put(&numbered("closed", out.pairs().len()), index(at)?);
        }
    }
    Some(out)
}

pub(super) fn years(v: &F) -> Option<F> {
    if n(v, "last")? < n(v, "first")? {
        return None;
    }
    let (from, to) = (n(v, "from")?, n(v, "to")?);
    let (columns, least, above) = (n(v, "columns")?, n(v, "least")?, n(v, "above")?);
    let count = to - from + 1.;
    let before = ((least - count) / 2.).floor().max(0.);
    let chosen = n(v, "selected").or_else(|| n(v, "today")).unwrap_or(from);
    let row = if count < least {
        0.
    } else {
        (((chosen - from) / columns).floor() - above).max(0.)
    };
    let start = from - before + row * columns;
    let length = least.max(count) - row * columns;
    let place = |year| {
        (start..start + length)
            .contains(&year)
            .then_some(year - start)
    };
    let mut numbers = F::object([]);
    put(&mut numbers, "index", n(v, "selected").and_then(place));
    put(&mut numbers, "today", n(v, "today").and_then(place));
    put(
        &mut numbers,
        "first-enabled",
        place(from).filter(|i| *i != 0.),
    );
    if to < start + length - 1. {
        put(&mut numbers, "last-enabled", place(to));
    }
    Some(F::object([
        ("start", num(start)),
        ("length", num(length)),
        ("numbers", numbers),
    ]))
}

pub(super) fn following(v: &F) -> Option<F> {
    let mut out = F::object([]);
    for (key, entry) in days(v)?.pairs() {
        out.put(&format!("next-{key}"), entry.clone());
    }
    Some(out)
}
