//! Calendar cells use zero-based day indices. Range sentinels just
//! outside the grid mean the selection continues in the adjacent month.
use super::{DAY, Date, F, Found, Locale, at, flag, int, merge, num, text};

pub fn week(value: &F, tag: &str, start: Option<i64>, locale: &Locale) -> Option<(Date, Date)> {
    let start = start.or_else(|| locale.first(tag))?;
    let new_year = Date::utc(int(value.at("yearForWeekOfYear"))?, 1, 1);
    let before = (new_year.weekday() - start).rem_euclid(7);
    let offset = if 7 - before < locale.minimum(tag) {
        7
    } else {
        0
    };
    let days = (int(value.at("weekOfYear"))?.checked_sub(1)?)
        .checked_mul(7)?
        .checked_add(offset - before)?;
    let selected = new_year.0.checked_add(days.checked_mul(DAY)?)?;
    Some((Date(selected), Date(selected.checked_add(6 * DAY)?)))
}

pub fn weekdays(start: i64, rule: &F, locale: &Locale) -> F {
    let lang = locale
        .info(locale.tag)
        .string("language")
        .unwrap_or_default();
    let count = int(rule.at("letters").at(lang));
    let style = if count.is_some() {
        "short"
    } else {
        rule.string("weekday").unwrap_or("narrow")
    };
    let options = F::object([("weekday", text(style))]);
    F::List(
        (0..7)
            .map(|i| {
                let d = Date((3 + start + i) * DAY);
                let s = locale.date(d, &options).string("text").unwrap_or_default();
                let value = s
                    .chars()
                    .take(count.unwrap_or(i64::MAX) as usize)
                    .collect::<String>();
                if flag(rule, "upper") {
                    F::Text(locale.upper(&value))
                } else {
                    F::Text(value)
                }
            })
            .collect(),
    )
}

pub fn days(v: &F, shown: Date, rows: bool, filled: bool) -> F {
    let start = shown.start();
    let next = shown.next();
    let count = (next.0 - start.0) / DAY;
    let first = (start.weekday() - int(v.at("weekStart")).unwrap_or_default()).rem_euclid(7);
    let mut out = F::object([("days", num(count)), ("firstWeekday", num(first))]);
    if rows {
        out.put("rows", num((first + count + 6) / 7))
    }
    let place = |date: Date| (start <= date && date < next).then(|| date.fields().day - 1);
    let selected = at(v, "selected");
    let end = at(v, "end");
    let others = v.at("others").items().iter().filter_map(Date::from);
    for (i, n) in selected
        .into_iter()
        .chain(others)
        .filter_map(place)
        .enumerate()
    {
        out.put(&super::indexed("index", i), num(n))
    }
    // Reserve the position of the end before writing a start sentinel.
    // A range may continue past both edges of the visible month.
    let range_end = end.and_then(place).or_else(|| {
        let (a, b) = (selected?, end?);
        (a < next && b >= next && (!filled || a >= start)).then_some(count - i64::from(filled))
    });
    if let Some(n) = range_end {
        out.put("range-end", num(n))
    }
    for (name, d) in [
        ("today", at(v, "today")),
        ("first-enabled", at(v, "first")),
        (
            "last-enabled",
            at(v, "last").filter(|date| date.0 < next.0 - DAY),
        ),
    ] {
        if let Some(n) = d.and_then(place)
            && !(name == "first-enabled" && n == 0)
        {
            out.put(name, num(n))
        }
    }
    if !filled && selected.is_some_and(|a| a < start) && end.is_some_and(|b| b >= start) {
        out.put("index", num(-1))
    }
    out
}

pub fn around(shown: Date, numbers: &F, weeks: i64, leads: bool) -> F {
    let start = shown.start();
    let days = int(numbers.at("days")).unwrap_or_default();
    let first = int(numbers.at("firstWeekday")).unwrap_or_default();
    let lead = if leads && first == 0 { 7 } else { first };
    let mut out = F::object([]);
    if lead > 0 {
        out.put(
            "before",
            F::List(
                (0..lead)
                    .map(|i| F::Text(Date(start.0 - (lead - i) * DAY).fields().day.to_string()))
                    .collect(),
            ),
        )
    }
    let length = weeks * 7 - lead - days;
    if length > 0 {
        out.put(
            "after",
            F::List((1..=length).map(|i| F::Text(i.to_string())).collect()),
        )
    }
    out
}

pub fn decorations(shown: Date, items: &F) -> F {
    let start = shown.start();
    let next = shown.next();
    let mut out = F::object([]);
    for item in items.items() {
        if let Some(d) = at(item, "date")
            && d >= start
            && d < next
        {
            out.put(
                &format!("decoration-{}", d.fields().day),
                F::List(vec![item.at("decoration").clone()]),
            )
        }
    }
    out
}

pub fn allowed(value: &F) -> Option<F> {
    if value == &F::Null || super::word(value) == "AllDates" {
        return Some(F::object([]));
    }
    let mut out = F::object([]);
    for (name, key) in [("days", "isSelectableDate"), ("years", "isSelectableYear")] {
        if let Some(code) = value.at("arguments").field(key) {
            let answers = super::super::layout::result(code)?;
            if !answers.is_object()
                || answers
                    .pairs()
                    .iter()
                    .any(|(_, v)| !matches!(v, F::Bool(_)))
            {
                return None;
            }
            out.put(name, answers.clone())
        }
    }
    (!out.pairs().is_empty()).then_some(out)
}

pub fn closed(allowed: &F, shown: Date, prefix: &str) -> Option<F> {
    let open = |group: &str, key: &str| {
        let Some(table) = allowed.field(group) else {
            return Some(true);
        };
        table.field(key).map(|v| v == &F::Bool(true))
    };
    let year = open("years", &shown.fields().year.to_string())?;
    let mut out = F::object([]);
    let mut day = shown.start();
    let end = shown.next();
    let mut i = 0;
    while day < end {
        if !year || !open("days", &day.iso())? {
            out.put(
                &format!("{prefix}{}", super::indexed("closed", i)),
                num(day.fields().day - 1),
            );
            i += 1;
        }
        day.0 += DAY;
    }
    Some(out)
}

pub(super) fn grid(out: &mut Found, rule: &F, v: &F, variant: &str, locale: &Locale) {
    let shown = at(v, "shown");
    let grid = flag(rule, "grid");
    let start = int(v.at("weekStart"));
    if grid && (start.is_some() || rule.has("weekdays") && locale.tag != "en-US") {
        let offset = start.unwrap_or_default();
        let labels = v.at("words").at("weekdays").items();
        let names = if labels.len() == 7 {
            F::List(
                (0..7)
                    .map(|i| labels[(i + offset as usize) % 7].clone())
                    .collect(),
            )
        } else {
            weekdays(offset, rule.at("weekdays"), locale)
        };
        out.slots.put("weekdays", names)
    }
    let Some(date) = shown else { return };
    if grid {
        out.numbers = merge(
            &out.numbers,
            &days(v, date, flag(rule, "rows"), rule.has("weeks")),
        )
    }
    let next = super::has(rule.at("following"), variant);
    if next {
        let mut other = v.clone();
        other.put("shown", date.next().value());
        for (k, value) in days(v, date.next(), false, false).pairs() {
            out.numbers.put(&format!("next-{k}"), value.clone())
        }
        if let Some(s) = super::format::label(rule.at("texts").at("month"), &other, locale) {
            out.slot("next-month", s)
        }
    }
    if grid && let Some(allowed) = v.field("allowed") {
        let first = closed(allowed, date, "");
        let second = if next {
            closed(allowed, date.next(), "next-")
        } else {
            Some(F::object([]))
        };
        if let (Some(a), Some(b)) = (first, second) {
            out.numbers = merge(&merge(&out.numbers, &a), &b)
        } else {
            out.other.put("open", F::List(vec![text("allowed")]))
        }
    }
    let weeks = int(rule.at("weeks")).or_else(|| {
        (flag(rule, "wholeWeeks") && v.string("choice") == Some("week"))
            .then(|| int(out.numbers.at("rows")))
            .flatten()
    });
    if let Some(count) = weeks {
        out.slots = merge(
            &out.slots,
            &around(date, &out.numbers, count, flag(rule, "leads")),
        )
    }
    if grid && v.has("decorations") {
        out.numbers.put("decorated", num(1));
        out.slots = merge(&out.slots, &decorations(date, v.at("decorations")))
    }
}
