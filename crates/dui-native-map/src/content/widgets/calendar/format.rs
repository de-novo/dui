//! Translate calendar skeletons into fields before looking up the
//! localized parts. A placeholder and a selected range use different slots.
use super::{Date, F, Found, Locale, at, flag, merge, num, text};

pub fn skeleton(s: &str) -> Option<F> {
    let mut runs = s.chars().peekable();
    let mut out = F::object([]);
    while let Some(c) = runs.next() {
        let mut i = 0;
        while runs.next_if_eq(&c).is_some() {
            i += 1
        }
        let (key, style) = match c {
            'y' => ("year", Some(&"numeric")),
            'M' => (
                "month",
                ["numeric", "2-digit", "short", "long", "narrow"].get(i),
            ),
            'd' => ("day", ["numeric", "2-digit"].get(i)),
            'E' => (
                "weekday",
                ["short", "short", "short", "long", "narrow"].get(i),
            ),
            _ => return None,
        };
        if let Some(name) = style {
            out.put(key, text(name))
        }
    }
    (!s.is_empty()).then_some(out)
}

pub fn usual<'a>(rule: &'a F, v: &F) -> &'a F {
    if flag(v.at("words"), "isTranslated") && rule.has("translated") {
        rule.at("translated")
    } else {
        rule.at("format")
    }
}

fn with_hour(format: &F, locale: &Locale) -> F {
    if format.has("hour") {
        let early = locale.date(Date(0), &F::object([("timeStyle", text("short"))]));
        let parts = early.at("parts").items();
        let padded = parts.iter().any(|p| {
            p.string("type") == Some("hour")
                && p.string("value").is_some_and(|s| s.chars().count() > 1)
        });
        if padded && !parts.iter().any(|p| p.string("type") == Some("dayPeriod")) {
            return merge(format, &F::object([("hour", text("2-digit"))]));
        }
    }
    format.clone()
}

fn range(rule: &F, v: &F, locale: &Locale) -> Option<String> {
    let join = rule.string("join").unwrap_or(",");
    let (Some(start), Some(end)) = (at(v, "selected"), at(v, "end")) else {
        let names = v.at("words").at("unset").field(rule.string("unset")?)?;
        return Some(
            names
                .items()
                .iter()
                .filter_map(F::text)
                .collect::<Vec<_>>()
                .join(join),
        );
    };
    let same = start.fields().year == end.fields().year;
    let current = rule.string("current").and_then(|k| at(v, k));
    let format = |date, short| {
        locale
            .date(date, rule.at(if short { "format" } else { "dated" }))
            .string("text")
            .unwrap_or_default()
    };
    let short = same && current.is_some_and(|d| d.fields().year == end.fields().year);
    Some([format(start, same), format(end, short)].join(join))
}

pub fn label(rule: &F, v: &F, locale: &Locale) -> Option<String> {
    if rule.has("dated") {
        return range(rule, v, locale);
    }
    let of = rule.string("of")?;
    let date = at(v, if of == "start" { "selected" } else { of })?;
    let part = if matches!(of, "start" | "end") {
        "selected"
    } else {
        of
    };
    let format = with_hour(
        v.field(&format!("{part}Format"))
            .unwrap_or_else(|| usual(rule, v)),
        locale,
    );
    let mut s = if let Some(join) = rule.string("join") {
        super::locale::joined(locale.date(date, &format).at("parts").items(), join)
    } else {
        let result = if of == "selected"
            && let Some(end) = at(v, "end")
        {
            locale.range(date, end, &format)
        } else {
            locale.date(date, &format)
        };
        locale
            .period(result.at("parts").items())
            .iter()
            .filter_map(|p| p.string("value"))
            .collect()
    };
    if !flag(rule, "narrow") {
        s = s.replace('\u{202f}', " ")
    }
    Some(if flag(rule, "capital") {
        locale.capital(&s)
    } else {
        s
    })
}

fn fields(rule: &F, v: &F, locale: &Locale) -> Option<Vec<F>> {
    let d = at(v, rule.string("of")?)?;
    let writer = locale.date(d, &with_hour(rule.at("format"), locale));
    let parts = locale.period(writer.at("parts").items());
    Some(
        parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let next = parts.get(i + 1).and_then(|v| v.string("type"));
                let variant = match part.string("type").unwrap_or_default() {
                    "literal" if matches!(next, Some("minute" | "second")) => "time-mark",
                    "literal" => "mark",
                    "dayPeriod" => "period",
                    "hour" if !flag(writer, "hour12") => "hour-24",
                    name => name,
                };
                let control = F::object([
                    ("kind", rule.at("fields").clone()),
                    ("variant", text(variant)),
                ]);
                let slots = F::object([("content", F::List(vec![part.at("value").clone()]))]);
                F::object([("control", control), ("slots", slots)])
            })
            .collect(),
    )
}

pub fn labels(out: &mut Found, rule: &F, v: &F, locale: &Locale, entered: bool) {
    for (slot, label_rule) in rule.at("texts").pairs() {
        let len = if label_rule.has("fields") {
            let Some(items) = fields(label_rule, v, locale) else {
                continue;
            };
            let n = items.len();
            out.slots.put(slot, F::List(items));
            n
        } else {
            let Some(value) = label(label_rule, v, locale) else {
                continue;
            };
            let n = value.encode_utf16().count();
            out.slot(slot, value);
            n
        };
        if label_rule.has("unset") && (at(v, "selected").is_none() || at(v, "end").is_none()) {
            out.numbers.put(&format!("{slot}-unset"), num(1))
        }
        if flag(label_rule, "isSelected") && !entered {
            let ranges = F::List(vec![F::List(vec![num(0), num(len as i64)])]);
            out.other.put(
                "selected",
                F::object([("ranges", ranges), ("while", text("always"))]),
            );
            out.numbers.put("selecting", num(1))
        }
    }
}
