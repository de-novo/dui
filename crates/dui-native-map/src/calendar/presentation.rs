//! Choose rule overlays and presentation inputs without consulting a clock,
//! a time zone or a locale service.
use super::*;

fn overlay(base: &mut F, patch: &F) {
    for (name, value) in patch.pairs() {
        base.put(name, value.clone());
    }
}

pub(super) fn rule(v: &F) -> Option<F> {
    static FORMATS: std::sync::LazyLock<serde_json::Result<F>> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../rules/input/calendar-formats.v1.json"
        ))
    });
    let control = v.field("control").or_else(|| {
        FORMATS
            .as_ref()
            .ok()?
            .at("controls")
            .at(v.string("group")?)
            .field(v.string("kind")?)
    })?;
    let out = v
        .string("variant")
        .and_then(|s| control.at("variants").field(s))
        .unwrap_or(control);
    let Some(modes) = out.field("modes") else {
        return Some(out.clone());
    };
    let mode = v
        .field("mode")
        .filter(|m| **m != F::Null)
        .or_else(|| out.field("mode"))?;
    let names = match mode {
        F::List(names) if names.len() > 1 && out.has("together") => {
            std::slice::from_ref(out.at("together"))
        }
        F::List(names) => names,
        F::Text(_) => std::slice::from_ref(mode),
        F::Null | F::Bool(_) | F::Number(_) | F::Record(_) => return None,
    };
    if names.is_empty() {
        return None;
    }
    let mut combined = out.clone();
    let mut texts = F::object([]);
    for name in names {
        let patch = modes.field(name.text()?)?;
        overlay(&mut combined, patch);
        if names.len() == 1 {
            return Some(combined);
        }
        for (slot, part) in patch.at("texts").pairs() {
            let mut entry = texts.field(slot).cloned().unwrap_or_else(|| F::object([]));
            let mut format = entry
                .field("format")
                .cloned()
                .unwrap_or_else(|| F::object([]));
            overlay(&mut format, part.at("format"));
            overlay(&mut entry, part);
            entry.put("format", format);
            texts.put(slot, entry);
        }
    }
    combined.put("texts", texts);
    Some(combined)
}

pub(super) fn range(v: &F) -> Option<F> {
    let same = n(v, "selected")? == n(v, "end")?;
    let current = same && n(v, "end") == n(v, "current");
    Some(F::List(vec![F::Bool(same), F::Bool(current)]))
}

// Return the field name so the host keeps the original Date, even at epoch zero.
pub(super) fn shown(v: &F) -> Option<F> {
    for key in ["shown", "selected"] {
        if v.has(key) {
            return Some(text(key));
        }
    }
    if let Some(today) = n(v, "today") {
        if n(v, "first").is_some_and(|t| today < t) {
            return Some(text("first"));
        }
        if n(v, "last").is_some_and(|t| today > t) {
            return Some(text("last"));
        }
    }
    ["today", "first"]
        .into_iter()
        .find(|key| v.has(key))
        .map(text)
}

pub(super) fn skeleton(s: &str) -> Option<F> {
    let mut out = F::object([]);
    let mut chars = s
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}'))
        .peekable();
    while let Some(letter) = chars.next() {
        let mut at = 0;
        while chars.next_if_eq(&letter).is_some() {
            at += 1;
        }
        let (key, style) = match letter {
            'y' => ("year", Some(&"numeric")),
            'M' => (
                "month",
                ["numeric", "2-digit", "short", "long", "narrow"].get(at),
            ),
            'd' => ("day", ["numeric", "2-digit"].get(at)),
            'E' => (
                "weekday",
                ["short", "short", "short", "long", "narrow"].get(at),
            ),
            _ => return None,
        };
        out.put(key, style.map_or(F::Null, |name| text(name)));
    }
    (!out.pairs().is_empty()).then_some(out)
}

pub(super) fn fields(v: &F) -> Option<F> {
    let parts = locale::normalized(
        v.field("parts")?.items(),
        v.string("language").unwrap_or_default(),
    );
    let mut rows = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let variant = match part.string("type")? {
            "literal" => match parts.get(at + 1).and_then(|next| next.string("type")) {
                Some("minute" | "second") => "time-mark",
                _ => "mark",
            },
            "dayPeriod" => "period",
            "hour" if yes(v, "long") => "hour-24",
            kind => kind,
        };
        let control = F::object([("kind", v.at("fields").clone()), ("variant", text(variant))]);
        let slots = F::object([("content", slot(part.at("value").clone()))]);
        rows.push(F::object([("control", control), ("slots", slots)]));
    }
    Some(F::List(rows))
}

pub(super) fn duration(v: &F) -> Option<F> {
    let seconds = n(v, "hours")? * 3600. + n(v, "minutes")? * 60. + n(v, "seconds")?;
    seconds.is_finite().then_some(num(seconds))
}

pub(super) fn parts(seconds: f64) -> F {
    F::object([
        ("hour", num((seconds / 3600.).floor())),
        ("minute", num((seconds / 60.).floor() % 60.)),
        ("second", num(seconds % 60.)),
    ])
}

fn twelve(h: f64) -> f64 {
    if h % 12. == 0. { 12. } else { h % 12. }
}

pub(super) fn clock(v: &F) -> Option<F> {
    let hour = n(v, "hour")?;
    let minute = n(v, "minute")?;
    let long = yes(v, "is24Hour");
    let shown = if long { hour } else { twelve(hour) };
    let digits = if long || n(v, "digits") == Some(2.) {
        2
    } else {
        1
    };
    let written = |h| slot(padded(h, digits));
    let mut slots = F::object([
        ("hour", written(shown)),
        ("minute", slot(padded(minute, 2))),
    ]);
    if yes(v, "columns") {
        let beside = |step| {
            written(if long {
                (hour + step + 24.) % 24.
            } else {
                twelve(hour + step + 12.)
            })
        };
        slots.put("hour-before", beside(-1.));
        slots.put("hour-after", beside(1.));
        slots.put("minute-before", slot(padded((minute - 1. + 60.) % 60., 2)));
        slots.put("minute-after", slot(padded((minute + 1. + 60.) % 60., 2)));
    }
    let pm = hour >= 12.;
    if !long && v.string("period") == Some("slot") {
        slots.put("period", slot(text(if pm { "PM" } else { "AM" })));
    }
    let mut numbers = F::object([]);
    if let Some(dial) = v.field("dial") {
        for key in dial.items() {
            let name = key.text()?;
            numbers.put(name, num(if name == "hour" { shown } else { minute }));
        }
    } else {
        numbers.put("hour", num(shown));
    }
    let mut out = F::object([("slots", slots), ("numbers", numbers)]);
    if v.string("period") == Some("variant") && (long || pm) {
        out.put("variant", text(if long { "twenty-four" } else { "pm" }));
    }
    Some(out)
}

// A message can come from an SDK callback. Return which ones to ask
// for, never execute or invent one here.
pub(super) fn entry(v: &F) -> Option<F> {
    if let Some(time) = v.field("time") {
        let valid = |at: usize, low: f64, high: f64| {
            time.items().get(at).and_then(F::text).is_some_and(|s| {
                s.bytes().all(|b| b.is_ascii_digit())
                    && s.parse::<f64>().is_ok_and(|x| (low..=high).contains(&x))
            })
        };
        let hour = if yes(v, "is24Hour") {
            valid(0, 0., 23.)
        } else {
            valid(0, 1., 12.)
        };
        return Some(F::List(vec![F::Bool(hour), F::Bool(valid(1, 0., 59.))]));
    }
    let dates = v.field("dates")?.items();
    let messages = dates
        .iter()
        .map(|date| {
            let Some(t) = date.number() else {
                return text("format");
            };
            if n(v, "first").is_some_and(|f| t < f) || n(v, "last").is_some_and(|l| t > l) {
                text("outside")
            } else {
                F::Null
            }
        })
        .collect();
    let reversed = dates
        .first()
        .and_then(F::number)
        .zip(dates.get(1).and_then(F::number))
        .is_some_and(|(a, b)| a > b);
    Some(F::object([
        ("messages", F::List(messages)),
        ("reversed", F::Bool(reversed)),
    ]))
}
