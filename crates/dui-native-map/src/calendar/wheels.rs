//! Select wheel rows and contiguous runs that cannot be chosen. The host
//! provides UTC month and year boundaries and writes each selected label.
use super::*;

const HOUR: f64 = 3_600_000.;
const MINUTE: f64 = 60_000.;

// A full turn backward must land on positive zero. A signed zero
// reaches the host unchanged and Intl would write a minus sign.
fn wrap(value: f64, size: f64) -> f64 {
    (value % size + size) % size
}

struct Row {
    value: f64,
    from: f64,
    to: f64,
    missing: bool,
}

impl Row {
    fn span(value: f64, from: f64, length: f64) -> Self {
        Self {
            value,
            from,
            to: from + length,
            missing: false,
        }
    }
    fn open(&self, v: &F) -> bool {
        !self.missing
            && n(v, "first").is_none_or(|t| t < self.to)
            && n(v, "last").is_none_or(|t| t >= self.from)
    }
}

// Months and days optionally stop at a selected limit. Other wheels
// still show unavailable rows, except the continuous date column.
fn calendar_row(v: &F, c: &F, kind: &str, step: i32) -> Option<Row> {
    let same = |key| {
        n(v, key)
            .zip(n(v, "selected"))
            .is_some_and(|(t, selected)| (t / DAY).floor() == (selected / DAY).floor())
    };
    if yes(c, "stops")
        && matches!(kind, "month" | "day")
        && ((step < 0 && same("first")) || (step > 0 && same("last")))
    {
        return None;
    }
    let offset = f64::from(step);
    match kind {
        "month" => {
            let at = wrap(n(v, "month")? + offset, 12.) as usize;
            let months = v.at("months").items();
            let from = months.get(at)?.number()?;
            Some(Row {
                value: from,
                from,
                to: months.get(at + 1)?.number()?,
                missing: false,
            })
        }
        "day" => {
            let days = n(v, "days")?;
            let length = if c.string("length") == Some("month") {
                days
            } else {
                31.
            };
            let day = wrap(n(v, "day")? - 1. + offset, length) + 1.;
            let mut row = Row::span(day, n(v, "start")? + (day - 1.) * DAY, DAY);
            row.missing = day > days;
            Some(row)
        }
        "date" => {
            let from = n(v, "midnight")? + offset * DAY;
            let row = Row::span(from, from, DAY);
            row.open(v).then_some(row)
        }
        "year" => {
            let year = n(v, "year")? + offset;
            let limits = c.at("years").items();
            let limit = |key, at: usize| {
                if let Some(value) = v.field(key) {
                    return value.number().or_else(|| (*value == F::Null).then_some(0.));
                }
                if limits.is_empty() {
                    return None;
                }
                n(v, if at == 0 { "fromYear" } else { "toYear" })
                    .or_else(|| limits.get(at)?.number())
            };
            if year < limit("firstYear", 0).unwrap_or(1.)
                || limit("lastYear", 1).is_some_and(|last| year > last)
            {
                return None;
            }
            let bounds = v.at("years");
            Some(Row {
                value: year,
                from: n(bounds, &js_text(year))?,
                to: n(bounds, &js_text(year + 1.))?,
                missing: false,
            })
        }
        _ => None,
    }
}

fn row_at(v: &F, c: &F, kind: &str, step: i32) -> Option<Row> {
    let hour = n(v, "hour")?;
    let midnight = n(v, "midnight")?;
    let long = yes(v, "is24Hour");
    let offset = f64::from(step);
    match kind {
        "hour" => {
            let h = hour + offset;
            if yes(c, "ends") && !(0. ..=23.).contains(&h) {
                return None;
            }
            let h = wrap(h, 24.);
            let shown = if long {
                h
            } else if h % 12. == 0. {
                12.
            } else {
                h % 12.
            };
            Some(Row::span(shown, midnight + h * HOUR, HOUR))
        }
        "minute" | "second" => {
            let seconds = kind == "second";
            let stride = n(v, if seconds { "secondStep" } else { "minuteStep" }).unwrap_or(1.);
            let value = wrap(n(v, kind)? + offset * stride, 60.);
            let base = midnight
                + hour * HOUR
                + if seconds {
                    n(v, "minute")? * MINUTE
                } else {
                    0.
                };
            let length = if seconds { 1000. } else { MINUTE };
            Some(Row::span(value, base + value * length, length))
        }
        "period" => {
            let half = (hour / 12.).floor() + offset;
            if long || !(0. ..=1.).contains(&half) {
                return None;
            }
            let from = midnight + (hour % 12. + half * 12.) * HOUR;
            Some(Row::span(half, from, HOUR))
        }
        _ => calendar_row(v, c, kind, step),
    }
}

// Row counts and padding widths are small non-negative integers in the
// platform rules, independent of the application's date or duration.
fn size(v: &F, key: &str) -> Option<u8> {
    let x = n(v, key)?;
    (x.fract() == 0. && (0. ..=255.).contains(&x)).then_some(x as u8)
}

fn column(v: &F, name: &str, c: &F, numbers: &mut F) -> Option<F> {
    let kind = c.string("of").unwrap_or(name);
    let reach = i32::from(size(c, "rows")?);
    let mut rows = Vec::new();
    let mut selected = num(-1.);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for step in -reach..=reach {
        let Some(row) = row_at(v, c, kind, step) else {
            continue;
        };
        if kind == "period"
            && v.has("periods")
            && v.at("periods")
                .items()
                .get(row.value as usize)
                .is_none_or(|p| *p == F::Null)
        {
            continue;
        }
        let at = rows.len();
        if step == 0 {
            selected = index(at)?;
        }
        if !row.open(v) {
            if let Some((_, last)) = runs.last_mut()
                && *last + 1 == at
            {
                *last = at;
            } else {
                runs.push((at, at));
            }
        }
        let today =
            kind == "date" && n(v, "today").is_some_and(|t| (row.from..row.to).contains(&t));
        rows.push(if today { text("today") } else { num(row.value) });
    }
    if rows.is_empty() {
        return None;
    }
    numbers.put(&format!("{name}-row"), selected);
    for (at, (first, last)) in runs.into_iter().enumerate() {
        let key = numbered(&format!("{name}-closed"), at);
        numbers.put(&key, index(first)?);
        numbers.put(&format!("{key}-end"), index(last)?);
    }
    Some(F::List(rows))
}

pub(super) fn columns(v: &F) -> Option<F> {
    let mut slots = F::object([]);
    let mut numbers = F::object([]);
    for (name, c) in v.field("columns")?.pairs() {
        if let Some(rows) = column(v, name, c, &mut numbers) {
            slots.put(name, rows);
        }
    }
    Some(F::object([("slots", slots), ("numbers", numbers)]))
}

pub(super) fn numbers(v: &F) -> Option<F> {
    let count = n(v, "count")?;
    let chosen = n(v, "chosen").unwrap_or(0.);
    if !(0. ..count).contains(&chosen) {
        return None;
    }
    let side = i32::from(size(v, "side")?);
    let digits = usize::from(size(v, "digits").unwrap_or(0));
    let rows = (-side..=side)
        .map(|step| padded(wrap(chosen + f64::from(step), count), digits))
        .collect();
    Some(F::object([
        ("slots", F::object([("content", F::List(rows))])),
        ("numbers", F::object([("index", num(f64::from(side)))])),
    ]))
}

// A duration uses the same wheel rows with singular or plural labels.
// A half-day column has its own two entries and no neighbors.
pub(super) fn named(v: &F) -> Option<F> {
    let mut slots = F::object([]);
    let mut numbers = F::object([]);
    for (key, column) in v.field("columns")?.pairs() {
        let name = column.text()?;
        let rows = if name == "period" {
            if yes(v, "is24Hour") {
                continue;
            }
            numbers.put("period", num(if n(v, "hour")? < 12. { 0. } else { 1. }));
            F::List(vec![text("AM"), text("PM")])
        } else {
            v.at("slots").field(name)?.clone()
        };
        slots.put(&format!("{key}-wheel"), rows);
    }
    for (key, words) in v.at("units").pairs() {
        let chosen = slots
            .at(&format!("{key}-wheel"))
            .items()
            .get(usize::from(size(v, "side")?))?
            .text()?;
        let unit = if chosen.parse::<f64>() == Ok(1.) {
            "one"
        } else {
            "other"
        };
        slots.put(&format!("{key}-unit"), slot(words.at(unit).clone()));
    }
    Some(F::object([("slots", slots), ("numbers", numbers)]))
}

// A time interval uses plural column names and starts at the epoch.
pub(super) fn rules(v: &F) -> Option<F> {
    let mut out = F::object([]);
    for (_, value) in v.field("columns")?.pairs() {
        let name = value.text()?;
        if name == "period" {
            continue;
        }
        let source = match name {
            "weekday" => "date",
            "hours" => "hour",
            "minutes" => "minute",
            other => other,
        };
        let mut column = F::object([]);
        if matches!(
            name,
            "month" | "day" | "year" | "weekday" | "date" | "hour" | "minute" | "hours" | "minutes"
        ) {
            column.put("of", text(source));
        }
        match name {
            "month" => column.put("format", F::object([("month", text("long"))])),
            "weekday" => column.put("format", F::object([("weekday", text("short"))])),
            "date" => column.put(
                "format",
                F::object([("month", text("short")), ("day", text("numeric"))]),
            ),
            "hour" | "minute" => column.put("digits", num(2.)),
            _ => {}
        }
        if let Some(side) = v.field("side") {
            column.put("rows", side.clone());
        }
        out.put(name, column);
    }
    Some(out)
}
