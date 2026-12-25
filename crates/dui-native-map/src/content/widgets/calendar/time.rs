//! Numeric clock faces, timer columns and platform picker wheels.
use super::{Date, F, Found, Locale, at, flag, int, merge, num, present, text, wheels};

fn digits(s: &str, zero: char) -> String {
    s.chars()
        .map(|c| {
            c.to_digit(10)
                .and_then(|n| char::from_u32(zero as u32 + n))
                .unwrap_or(c)
        })
        .collect()
}

pub fn translate(out: &mut Found, rule: &F, v: &F) {
    let Some(zero) = v.at("words").string("zero").and_then(|s| s.chars().next()) else {
        return;
    };
    if flag(rule, "grid") {
        for n in 1..=int(out.numbers.at("days")).unwrap_or_default() {
            out.slot(&format!("day-{n}"), digits(&n.to_string(), zero))
        }
    }
    if rule.has("clock") {
        for k in ["hour", "minute"] {
            if let Some(slot) = out.slots.field(k) {
                let items = slot
                    .items()
                    .iter()
                    .filter_map(F::text)
                    .map(|s| F::Text(digits(s, zero)))
                    .collect();
                out.slots.put(k, F::List(items))
            }
        }
    }
    if out.numbers.has("hour") {
        let long = flag(v, "is24Hour");
        for n in if long { 0..=23 } else { 1..=12 } {
            let s = if n == 0 { "00".into() } else { n.to_string() };
            out.slot(&format!("dial-{s}"), digits(&s, zero))
        }
    }
}

pub fn clock(out: &mut Found, rule: &F, v: &F) {
    let (hour, minute) = if let Some(h) = int(v.at("hour")) {
        (h, int(v.at("minute")).unwrap_or_default())
    } else if let Some(d) = at(v, "selected") {
        let f = d.fields();
        (f.hour, f.minute)
    } else {
        return;
    };
    let long = flag(v, "is24Hour");
    let shown = if long { hour } else { (hour + 11) % 12 + 1 };
    let width = if long {
        2
    } else {
        int(rule.at("digits")).unwrap_or(1) as usize
    };
    out.slot("hour", format!("{shown:0width$}"));
    out.slot("minute", format!("{minute:02}"));
    if flag(rule, "columns") {
        for (step, edge) in [(-1, "before"), (1, "after")] {
            let h = if long {
                (hour + step).rem_euclid(24)
            } else {
                (hour + step - 1).rem_euclid(12) + 1
            };
            out.slot(&format!("hour-{edge}"), format!("{h:0width$}"))
        }
        for (step, edge) in [(-1, "before"), (1, "after")] {
            out.slot(
                &format!("minute-{edge}"),
                format!("{:02}", (minute + step).rem_euclid(60)),
            )
        }
    }
    match rule.string("period") {
        Some("slot") if !long => out.slot("period", if hour < 12 { "AM" } else { "PM" }.into()),
        Some("variant") if long || hour >= 12 => out
            .other
            .put("variant", text(if long { "twenty-four" } else { "pm" })),
        _ => {}
    }
    if let Some(dial) = rule.field("dial") {
        for key in dial.items().iter().filter_map(F::text) {
            out.numbers
                .put(key, num(if key == "hour" { shown } else { minute }))
        }
    } else {
        out.numbers.put("hour", num(shown))
    }
}

pub fn separators(out: &mut Found, v: &F) {
    if !v.has("hour") && !v.has("selected") {
        return;
    }
    let clock = v.at("words").at("clock");
    let sep = clock.string("separator").unwrap_or(":");
    if sep != ":" {
        out.slot("separator", sep.into())
    }
    if sep == "h" {
        out.numbers.put("wide-separator", num(1))
    }
    if flag(clock, "isPeriodFirst") {
        out.numbers.put("period-first", num(1))
    }
}

pub fn timer(out: &mut Found, rule: &F, v: &F, locale: &Locale) {
    let Some(seconds) = v.at("seconds").number() else {
        return;
    };
    let columns = v.string("columns").unwrap_or("hms");
    let usual = rule.at("timer");
    let unit = |key: &str, n: i64| {
        usual
            .string(if key == "hour" && n != 1 {
                "hours"
            } else {
                key
            })
            .unwrap_or_default()
    };
    let parts = [
        ("hour", (seconds / 3600.).floor()),
        ("minute", (seconds / 60.).floor() % 60.),
        ("second", seconds % 60.),
    ];
    if !rule.has("wheels") {
        for (name, n) in parts {
            if columns.contains(&name[..1]) {
                out.slot(name, format!("{n} {}", unit(name, n as i64)))
            }
        }
        return;
    }
    let shown = F::Record(
        rule.at("wheels")
            .pairs()
            .iter()
            .filter(|(key, _)| columns.contains(&key[..1]))
            .cloned()
            .collect(),
    );
    let selection = F::object([
        ("selected", num((seconds * 1000.) as i64)),
        ("is24Hour", F::Bool(true)),
    ]);
    wheels::fill(out, &shown, &merge(v, &selection), locale);
    let widest = v.at("words").at("timer").field("widest").unwrap_or(usual);
    for (key, _) in shown.pairs() {
        let n = parts
            .iter()
            .find(|(k, _)| k == key)
            .map_or(0, |(_, n)| *n as i64);
        let label = locale
            .label(v, "timer", key, Some(n))
            .unwrap_or_else(|| text(unit(key, n)));
        out.slots.put(&format!("{key}-label"), F::List(vec![label]));
        let size = widest.field(&format!("{key}s")).unwrap_or(widest.at(key));
        out.slots
            .put(&format!("{key}-widest"), F::List(vec![size.clone()]))
    }
}

fn date_wheels(out: &mut Found, rule: &F, v: &F, locale: &Locale) {
    let units = rule.at("units");
    let date = if present(units) {
        v.at("seconds").number().map(|n| Date((n * 1000.) as i64))
    } else {
        at(v, "selected")
    };
    let Some(date) = date else { return };
    let long = present(units)
        || v.field("is24Hour").map_or_else(
            || {
                let data = locale.date(Date(0), &F::object([("hour", text("numeric"))]));
                matches!(data.string("hourCycle"), Some("h23" | "h24"))
            },
            |x| x == &F::Bool(true),
        );
    let values = F::object([("selected", date.value()), ("is24Hour", F::Bool(long))]);
    let side = int(rule.at("side")).unwrap_or_default();
    for (key, kind) in rule.at("columns").pairs() {
        let Some(name) = kind.text() else { continue };
        let slot = format!("{key}-wheel");
        if name == "period" {
            if !long {
                out.slots.put(&slot, F::List(vec![text("AM"), text("PM")]));
                out.numbers
                    .put("period", num(i64::from(date.fields().hour >= 12)))
            }
            continue;
        }
        let spec = super::table().at("wheelColumns").at(name);
        let column = merge(spec, &F::object([("rows", num(side))]));
        let mut rows = Found::new();
        wheels::fill(&mut rows, &F::object([(name, column)]), &values, locale);
        out.slots.assign(&slot, rows.slots.field(name))
    }
    for (key, words) in units.pairs() {
        let one = out
            .slots
            .at(&format!("{key}-wheel"))
            .items()
            .get(side as usize)
            .and_then(F::text)
            .and_then(|s| s.parse::<i64>().ok())
            == Some(1);
        out.slots.put(
            &format!("{key}-unit"),
            F::List(vec![words.at(if one { "one" } else { "other" }).clone()]),
        )
    }
}

pub fn columns(out: &mut Found, rule: &F, v: &F, locale: &Locale) {
    let wheels = rule.at("wheels");
    if wheels.has("columns") {
        return date_wheels(out, wheels, v, locale);
    }
    if !present(wheels) || rule.has("timer") {
        return;
    }
    let mut values = v.clone();
    if !v.has("selected")
        && let Some(hour) = int(v.at("hour"))
    {
        values.put(
            "selected",
            Date(0)
                .time(hour, int(v.at("minute")).unwrap_or_default(), 0)
                .value(),
        )
    }
    wheels::fill(out, wheels, &values, locale);
    if let Some(order) = rule.field("order")
        && locale.tag != "en-US"
    {
        let writer = locale.date(Date(0), order);
        let keys = writer
            .at("parts")
            .items()
            .iter()
            .filter_map(|part| part.string("type"))
            .filter(|k| order.has(k));
        for (i, key) in keys.enumerate() {
            out.numbers.put(&format!("{key}-place"), num(i as i64))
        }
    }
}
