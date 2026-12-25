//! Calendar input normalization, then independent writers for grids,
//! fields, dials and wheels. No reading of the current time.
use super::{F, Tree, has, last, layout::present, list, merge, name, text, word};
use std::sync::LazyLock;

pub mod clock;
pub mod date;
pub mod entered;
mod format;
mod locale;
mod time;
pub mod values;
pub mod weeks;
pub mod wheels;

use date::{DAY, Date};
pub use locale::Locale;

static FORMATS: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../../rules/input/calendar-formats.v1.json"
    ))
});

fn table() -> &'static F {
    FORMATS.as_ref().unwrap_or(&F::Null)
}

fn int(v: &F) -> Option<i64> {
    v.number().filter(|x| x.fract() == 0.).map(|x| x as i64)
}

fn num(n: i64) -> F {
    F::numeric(n as f64)
}

fn flag(v: &F, key: &str) -> bool {
    v.at(key) == &F::Bool(true)
}

fn at(v: &F, key: &str) -> Option<Date> {
    Date::from(v.at(key))
}

fn indexed(name: &str, i: usize) -> String {
    if i == 0 {
        name.into()
    } else {
        format!("{name}-{}", i + 1)
    }
}

pub struct Found {
    slots: F,
    numbers: F,
    other: F,
}

impl Default for Found {
    fn default() -> Self {
        Self::new()
    }
}

impl Found {
    pub fn new() -> Self {
        Self {
            slots: F::object([]),
            numbers: F::object([]),
            other: F::object([]),
        }
    }

    fn slot(&mut self, key: &str, value: String) {
        self.slots.put(key, F::List(vec![F::Text(value)]))
    }

    pub fn finish(self) -> F {
        merge(
            &F::object([("slots", self.slots), ("numbers", self.numbers)]),
            &self.other,
        )
    }
}

fn rules(control: &F, mode: &F) -> Option<F> {
    let platform = control.string("platform")?;
    let look = control.string("look")?;
    let usual = table()
        .at("controls")
        .at(&format!("{platform}/{look}"))
        .field(control.string("kind")?)?;
    let base = control
        .string("variant")
        .and_then(|k| usual.at("variants").field(k))
        .unwrap_or(usual);
    let Some(modes) = base.field("modes") else {
        return Some(base.clone());
    };
    let mut names = list(if present(mode) { mode } else { base.at("mode") });
    if names.len() > 1
        && let Some(together) = base.field("together")
    {
        names = list(together)
    }
    let mut result = base.clone();
    let mut texts = F::object([]);
    for name in names {
        let rule = modes.field(name.text()?)?;
        result = merge(&result, rule);
        if names.len() > 1 {
            for (key, value) in rule.at("texts").pairs() {
                let previous = texts.at(key);
                let mut combined = merge(previous, value);
                combined.put("format", merge(previous.at("format"), value.at("format")));
                texts.put(key, combined)
            }
        }
    }
    if names.len() > 1 {
        result.put("texts", texts)
    }
    (!names.is_empty()).then_some(result)
}

fn shown(v: &F) -> Option<Date> {
    let first = at(v, "first");
    let last = at(v, "last");
    let today = at(v, "today").map(|d| {
        if let Some(min) = first
            && d < min
        {
            min
        } else if let Some(max) = last
            && d > max
        {
            max
        } else {
            d
        }
    });
    at(v, "shown")
        .or_else(|| at(v, "selected"))
        .or(today)
        .or(first)
}

fn parts(out: &mut Found, rule: &F, v: &F, locale: &Locale) {
    let mut more = Found::new();
    if let Some(years) = rule.field("years") {
        wheels::years(&mut more, years, v, locale)
    }
    if let Some(clock) = rule.field("clock") {
        time::clock(&mut more, clock, v);
        time::separators(out, v)
    }
    time::columns(&mut more, rule, v, locale);
    if let Some(number) = rule.field("numbers") {
        wheels::numbers(&mut more, number, v)
    }
    if rule.has("timer") {
        time::timer(&mut more, rule, v, locale)
    }
    out.slots = merge(&out.slots, &more.slots);
    out.numbers = merge(&out.numbers, &more.numbers);
    out.other = merge(&out.other, &more.other)
}

pub fn facts(control: &F, given: F, locale: &Locale) -> Option<F> {
    let rule = rules(control, given.at("mode"))?;
    let mut v = values::resolved(&rule, given, locale);
    let entered = if rule.has("entered") && v.has("entered") {
        Some(entered::check(&rule, &mut v, locale)?)
    } else {
        None
    };
    v.assign("shown", shown(&v).map(Date::value).as_ref());
    let variant = control.string("variant").unwrap_or_default();
    let mut out = Found::new();
    out.other.assign("kind", rule.field("kind"));
    if let Some(suffix) = rule.string("variant") {
        let combined = if variant.is_empty() {
            suffix.into()
        } else {
            format!("{variant}-{suffix}")
        };
        out.other.put("variant", F::Text(combined))
    }
    format::labels(&mut out, &rule, &v, locale, entered.is_some());
    weeks::grid(&mut out, &rule, &v, variant, locale);
    parts(&mut out, &rule, &v, locale);
    time::translate(&mut out, &rule, &v);
    if rule.string("entered") == Some("time") && flag(&v, "isEmpty") {
        out.slots = super::without(&out.slots, &["hour", "minute"])
    }
    if let Some(entry) = entered {
        out.slots = merge(&out.slots, &entry.slots);
        if let Some(failure) = rule.field("fails") {
            out.other.put("states", F::List(vec![failure.clone()]))
        } else {
            out.numbers = merge(&out.numbers, &entry.numbers)
        }
    }
    Some(out.finish())
}
