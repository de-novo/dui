//! Turn named calendar arguments into a uniform set of values. Keep
//! absent fields separate from an explicitly empty selection.
use super::{Date, F, Locale, at, date, format, int, list, merge, num, present, text, weeks, word};

fn put(out: &mut F, key: &str, value: Option<&F>) {
    out.put(
        key,
        value
            .cloned()
            .unwrap_or_else(|| F::object([("\0undefined", F::Bool(true))])),
    )
}

pub fn parts(name: &str, value: &F) -> F {
    let mut out = F::object([]);
    let args = value.at("arguments");
    let items = value.items();
    match name {
        "range" if value != &F::Null => {
            let [a, b] = if matches!(value, F::List(_)) {
                [items.first(), items.get(1)]
            } else {
                [args.field("start"), args.field("end")]
            };
            put(&mut out, "selected", a);
            put(&mut out, "end", b)
        }
        "selected" if matches!(value, F::List(_)) => {
            out.put("selected", items.first().cloned().unwrap_or(F::Null));
            out.put(
                "others",
                F::List(items.get(1..).unwrap_or_default().to_vec()),
            )
        }
        "limits" if value.has("arguments") => {
            put(&mut out, "first", args.field("start"));
            put(&mut out, "last", args.field("end"))
        }
        "limits" if matches!(value, F::List(_)) => {
            put(&mut out, "first", items.first());
            put(&mut out, "last", items.get(1))
        }
        "limits" => out.put("first", F::Null),
        "time" => {
            put(&mut out, "hour", args.field("hour"));
            out.put(
                "minute",
                args.field("minute")
                    .filter(|v| present(v))
                    .cloned()
                    .unwrap_or_else(|| num(0)),
            )
        }
        _ => put(&mut out, name, Some(value)),
    }
    out
}

fn read(key: &str, v: &F, zone: &str, locale: &Locale) -> Option<F> {
    if v.has("\0undefined") {
        return None;
    }
    if v == &F::Null
        && matches!(
            key,
            "selected"
                | "end"
                | "shown"
                | "today"
                | "first"
                | "last"
                | "lastYear"
                | "week"
                | "formatError"
                | "outsideError"
                | "orderError"
                | "timeError"
        )
    {
        return Some(F::Null);
    }
    let date = |value| date::parse(value, zone, locale).map(Date::value);
    match key {
        "selected" | "end" | "shown" | "today" | "first" | "last" => date(v),
        "others" => v
            .items()
            .iter()
            .map(date)
            .collect::<Option<Vec<F>>>()
            .map(F::List),
        "allowed" => weeks::allowed(v),
        "year" | "month" | "day" | "hour" | "minute" | "firstYear" | "lastYear" | "count"
        | "chosen" => int(v).map(num),
        "minuteStep" | "secondStep" => int(v).filter(|n| *n > 0).map(num),
        "weekStart" => int(v).filter(|n| (1..=7).contains(n)).map(|n| num(n - 1)),
        "is24Hour" | "isEmpty" => matches!(v, F::Bool(_)).then(|| v.clone()),
        "seconds" | "interval" => date::seconds(v).map(F::numeric),
        "week" => {
            let fields = v.field("arguments").unwrap_or(v);
            Some(F::object([
                ("weekOfYear", num(int(fields.at("weekOfYear"))?)),
                (
                    "yearForWeekOfYear",
                    num(int(fields.at("yearForWeekOfYear"))?),
                ),
            ]))
        }
        "decorations" => {
            let F::List(items) = v else { return None };
            let mut out = vec![];
            for item in items {
                let decoration = item.field("decoration").filter(|v| present(v))?;
                out.push(F::object([
                    ("date", date(item.at("date"))?),
                    ("decoration", decoration.clone()),
                ]))
            }
            Some(F::List(out))
        }
        "selectedFormat" | "shownFormat" => format::skeleton(v.text()?),
        "mode" if !v.items().is_empty() => v
            .items()
            .iter()
            .map(|x| (!word(x).is_empty()).then(|| text(word(x))))
            .collect::<Option<Vec<_>>>()
            .map(F::List),
        "mode" | "choice" | "columns" => v.text().map(|_| text(word(v))),
        "entered" => {
            let items = list(v);
            (!items.is_empty() && items.iter().all(|s| s.text().is_some()))
                .then(|| F::List(items.to_vec()))
        }
        "formatError" | "outsideError" | "orderError" | "timeError" | "zone" => v.text().map(text),
        "locale" | "weekLocale" => Some(F::Text(v.text()?.replace('_', "-"))),
        "words" => Some(v.clone()),
        _ => None,
    }
}

pub fn valid(parts: &F, locale: &Locale) -> bool {
    parts
        .pairs()
        .iter()
        .all(|(k, v)| read(k, v, "UTC", locale).is_some())
}

pub fn parse(given: &F, locale: &Locale) -> F {
    let zone = given.string("zone").unwrap_or("UTC");
    let mut out = F::object([]);
    for (k, v) in given.pairs() {
        if let Some(value) = read(k, v, zone, locale).filter(present) {
            out.put(k, value)
        }
    }
    if let Some(year) = int(out.at("year")) {
        let month = int(out.at("month")).unwrap_or_default().saturating_add(1);
        let day = int(out.at("day")).filter(|n| *n != 0).unwrap_or(1);
        out.put("selected", Date::utc(year, month, day).value())
    }
    out
}

/// Direct proof inputs already have normalized modes, week offsets and
/// seconds. Only their dates travelled as ISO strings.
pub fn proof(given: &F, locale: &Locale) -> F {
    let mut out = given.clone();
    for key in [
        "selected",
        "today",
        "end",
        "first",
        "last",
        "shown",
        "others",
        "decorations",
    ] {
        if let Some(value) = given.field(key) {
            out.assign(
                key,
                read(key, value, "UTC", locale).filter(present).as_ref(),
            )
        }
    }
    out
}

pub fn resolved(rule: &F, mut v: F, locale: &Locale) -> F {
    if !v.has("end")
        && v.string("choice") == Some("range")
        && let Some(start) = at(&v, "selected")
        && let Some(seconds) = v.at("interval").number()
    {
        v.put("end", num(start.0.saturating_add((seconds * 1000.) as i64)))
    }
    let tag = v.string("weekLocale").unwrap_or(locale.tag).to_owned();
    if !v.has("weekStart")
        && (v.has("weekLocale") || super::flag(rule, "localWeeks"))
        && let Some(start) = locale.first(&tag)
    {
        v.put("weekStart", num(start))
    }
    if v.has("week")
        && let Some((start, end)) = weeks::week(v.at("week"), &tag, int(v.at("weekStart")), locale)
    {
        v = merge(
            &v,
            &F::object([("selected", start.value()), ("end", end.value())]),
        )
    }
    v
}
