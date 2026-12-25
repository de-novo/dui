//! Device clocks show a supplied instant or elapsed duration.
use super::{Date, F, Locale, Tree, date, last, name, present, text};

fn token(letter: char, width: usize, day: Date, locale: &Locale) -> Option<String> {
    let f = day.fields();
    let width_name = match width {
        4 => "long",
        5 => "narrow",
        _ => "short",
    };
    let part = |kind: &str, options: &F| {
        locale
            .date(day, options)
            .at("parts")
            .items()
            .iter()
            .find(|p| p.string("type") == Some(kind))
            .and_then(|p| p.string("value"))
            .unwrap_or_default()
            .to_owned()
    };
    let number = match letter {
        'a' | 'A' => {
            return Some(part(
                "dayPeriod",
                &F::object([("hour", text("numeric")), ("hourCycle", text("h12"))]),
            ));
        }
        'E' | 'c' | 'M' | 'L' if matches!(letter, 'E' | 'c') || (3..=5).contains(&width) => {
            let key = if matches!(letter, 'E' | 'c') {
                "weekday"
            } else {
                "month"
            };
            let mut options = F::object([(key, text(width_name))]);
            if matches!(letter, 'E' | 'M') {
                options.put("day", text("numeric"))
            }
            return Some(part(key, &options));
        }
        'd' => f.day,
        'M' | 'L' => f.month,
        'h' => (f.hour + 11) % 12 + 1,
        'K' => f.hour % 12,
        'H' | 'k' => f.hour,
        'm' => f.minute,
        's' => f.second,
        'y' => {
            return Some(if width <= 2 {
                format!("{:02}", f.year % 100)
            } else {
                f.year.to_string()
            });
        }
        'z' => return None,
        _ => return Some(letter.to_string().repeat(width)),
    };
    Some(format!("{number:0width$}"))
}

pub fn formatted(pattern: &str, day: Date, locale: &Locale) -> Option<String> {
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.next_if_eq(&c).is_some() {
                out.push(c)
            } else {
                quoted = !quoted
            }
        } else if quoted || !c.is_ascii_alphabetic() {
            out.push(c)
        } else {
            let mut n = 1;
            while chars.next_if_eq(&c).is_some() {
                n += 1
            }
            out.push_str(&token(c, n, day, locale)?)
        }
    }
    Some(out)
}

fn time(rule: &F, args: &F, locale: &Locale) -> Result<String, String> {
    let value = |key: &str| rule.string(key).and_then(|k| args.field(k));
    let time = value("time").ok_or("the time on show")?;
    let zone = value("zone").and_then(F::text);
    if zone.is_some() && !date::instant(time) {
        return Err(format!(
            "the instant on show, which {} needs",
            rule.string("zone").unwrap_or_default()
        ));
    }
    let date = date::parse(time, zone.unwrap_or("UTC"), locale).ok_or("a time that can be read")?;
    let long = value("is24Hour");
    let short = value("twelve");
    let full = value("twentyFour");
    if long.is_none() && (short.is_none_or(|v| !present(v)) || short != full) {
        return Err(format!(
            "whether the device has a 24-hour clock ({})",
            rule.string("is24Hour").unwrap_or_default()
        ));
    }
    let long = long == Some(&F::Bool(true));
    let (wanted, other) = if long { (full, short) } else { (short, full) };
    let format = if wanted == Some(&F::Null) {
        other
    } else {
        wanted
    };
    if let Some(pattern) = format.and_then(F::text) {
        return formatted(pattern, date, locale).ok_or_else(|| "the name of the time zone".into());
    }
    let options = F::object([
        ("hour", text("numeric")),
        ("minute", text("2-digit")),
        ("hourCycle", text(if long { "h23" } else { "h12" })),
    ]);
    Ok(locale
        .date(date, &options)
        .string("text")
        .unwrap_or_default()
        .replace('\u{202f}', " "))
}

fn elapsed(rule: &F, args: &F) -> Result<String, String> {
    let value = rule
        .string("elapsed")
        .and_then(|key| args.field(key))
        .filter(|v| present(v));
    let seconds = value
        .map_or(Some(0.), date::seconds)
        .ok_or("a time that can be read")?
        .trunc() as i64;
    let total = seconds.unsigned_abs();
    let hours = total / 3600;
    let mut clock = if seconds < 0 { "−" } else { "" }.to_owned();
    if hours != 0 {
        clock.push_str(&format!("{hours}:"))
    }
    clock.push_str(&format!("{:02}:{:02}", total / 60 % 60, total % 60));
    Ok(rule
        .string("format")
        .and_then(|key| args.string(key))
        .map_or_else(|| clock.clone(), |s| s.replacen("%s", &clock, 1)))
}

impl Tree<'_> {
    pub(in crate::content::widgets) fn clock(&self, view: F, locale: &Locale) -> F {
        let Some(rule) = self.rules.at("clocks").field(last(name(&view))) else {
            return view;
        };
        let args = view.at("arguments");
        let keys = rule
            .pairs()
            .iter()
            .filter(|(k, _)| k != "writes")
            .filter_map(|(_, v)| v.text())
            .collect::<Vec<_>>();
        let mut rest = super::super::without(args, &keys);
        let shown = if rule.string("writes") == Some("elapsed") {
            elapsed(rule, args)
        } else {
            time(rule, args, locale)
        };
        match shown {
            Ok(value) => {
                rest.put("text", text(&value));
                super::super::with_args(&view, rest)
            }
            Err(reason) => super::super::reported(
                super::super::with_args(&view, rest),
                format!("The text of {} depends on {reason}", name(&view)),
            ),
        }
    }
}
