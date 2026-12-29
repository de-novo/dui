//! Android clock patterns. Literal and numeric pieces are complete here.
//! Named months, weekdays and periods go back to the locale service.
use super::*;

fn padded(n: f64, width: usize) -> F {
    F::Text(format!("{:0>width$}", js_text(n)))
}
fn named(letter: char, width: usize) -> F {
    let kind = if matches!(letter, 'E' | 'c') {
        "weekday"
    } else {
        "month"
    };
    let width = match width {
        4 => "long",
        5 => "narrow",
        _ => "short",
    };
    let mut options = F::object([(kind, text(width))]);
    if matches!(letter, 'E' | 'M') {
        options.put("day", text("numeric"));
    }
    F::object([("type", text(kind)), ("options", options)])
}

fn piece(v: &F, letter: char, count: usize) -> Option<F> {
    let hour = v.at("hour").number()?;
    let year = v.at("year").number()?;
    Some(match letter {
        'a' | 'A' => F::object([
            ("type", text("dayPeriod")),
            (
                "options",
                F::object([("hour", text("numeric")), ("hourCycle", text("h12"))]),
            ),
        ]),
        'E' | 'c' => named(letter, count),
        'M' | 'L' if (3..=5).contains(&count) => named(letter, count),
        'M' | 'L' => padded(v.at("month").number()?, count),
        'd' => padded(v.at("day").number()?, count),
        'h' => padded(if hour % 12. == 0. { 12. } else { hour % 12. }, count),
        'K' => padded(hour % 12., count),
        'H' | 'k' => padded(hour, count),
        'm' => padded(v.at("minute").number()?, count),
        's' => padded(v.at("second").number()?, count),
        'y' if count <= 2 => padded(year % 100., 2),
        'y' => F::Text(js_text(year)),
        'z' => return None,
        _ => F::Text(letter.to_string().repeat(count)),
    })
}

pub(super) fn pattern(v: &F) -> Option<F> {
    let mut chars = v.string("format")?.chars().peekable();
    let mut parts = Vec::new();
    while let Some(first) = chars.next() {
        if first == '\'' {
            if chars.next_if_eq(&'\'').is_some() {
                parts.push(text("'"));
                continue;
            }
            let mut literal = String::new();
            while let Some(c) = chars.next() {
                if c == '\'' && chars.next_if_eq(&'\'').is_none() {
                    break;
                }
                literal.push(c);
            }
            parts.push(F::Text(literal));
        } else if first.is_ascii_alphabetic() {
            let mut count = 1;
            while chars.next_if_eq(&first).is_some() {
                count += 1;
            }
            parts.push(piece(v, first, count)?);
        } else {
            let mut literal = first.to_string();
            while let Some(c) = chars.next_if(|c| !c.is_ascii_alphabetic() && *c != '\'') {
                literal.push(c);
            }
            parts.push(F::Text(literal));
        }
    }
    Some(F::List(parts))
}

fn reason(why: &str) -> F {
    F::object([("reason", text(why))])
}

pub(super) fn select(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let args = v.at("args");
    let field = |key| rule.string(key).and_then(|name| args.field(name));
    if field("time").is_none() {
        return Some(reason("the time on show"));
    }
    if field("zone").is_some_and(|zone| *zone != F::Null) && !flag(v, "instant") {
        return Some(reason(&format!(
            "the instant on show, which {} needs",
            rule.string("zone")?
        )));
    }
    if !flag(v, "valid") {
        return Some(reason("a time that can be read"));
    }
    let (short, long) = (field("twelve"), field("twentyFour"));
    let clock = field("is24Hour");
    if clock.is_none() && (short.is_none_or(|s| *s == F::Null) || short != long) {
        return Some(reason(&format!(
            "whether the device has a 24-hour clock ({})",
            rule.string("is24Hour")?
        )));
    }
    let is_long = clock == Some(&F::Bool(true));
    let (wanted, other) = if is_long {
        (long, short)
    } else {
        (short, long)
    };
    let format = if wanted == Some(&F::Null) {
        other
    } else {
        wanted
    };
    let mut out = F::object([("long", F::Bool(is_long))]);
    out.assign("format", format);
    Some(out)
}

pub(super) fn elapsed(v: &F) -> Option<F> {
    let Some(seconds) = v.at("seconds").number() else {
        return Some(reason("a time that can be read"));
    };
    let total = seconds.trunc().abs();
    let hours = (total / 3600.).trunc();
    let minutes = (total % 3600. / 60.).trunc();
    let mut shown = if seconds.trunc() < 0. {
        "−".to_owned()
    } else {
        String::new()
    };
    if hours > 0. {
        shown.push_str(&format!("{}:", js_text(hours)));
    }
    shown.push_str(&format!("{minutes:02}:{:02}", total % 60.));
    let written = v
        .string("format")
        .map_or_else(|| shown.clone(), |fmt| fmt.replacen("%s", &shown, 1));
    Some(F::object([("text", F::Text(written))]))
}

pub(super) fn digits(v: &F) -> Option<F> {
    let first = u32::from(v.string("zero")?.chars().next()?);
    let translate = |word: &str| -> Option<F> {
        let chars = word.chars().map(|c| match c.to_digit(10) {
            Some(n) => char::from_u32(first + n),
            None => Some(c),
        });
        Some(F::Text(chars.collect::<Option<String>>()?))
    };
    let mut out = F::object([]);
    if let Some(days) = v.at("days").number().filter(|n| *n <= 31.) {
        for day in 1..=days as u8 {
            out.put(&format!("day-{day}"), slot(translate(&day.to_string())?));
        }
    }
    for key in ["hour", "minute"] {
        if let Some(words) = v.field(key) {
            let items = words
                .items()
                .iter()
                .map(|w| translate(w.text()?))
                .collect::<Option<Vec<_>>>()?;
            out.put(key, F::List(items));
        }
    }
    if flag(v, "dial") {
        let long = flag(v, "long");
        if long {
            out.put("dial-00", slot(translate("00")?));
        }
        for hour in 1..=if long { 23 } else { 12 } {
            out.put(&format!("dial-{hour}"), slot(translate(&hour.to_string())?));
        }
    }
    Some(out)
}
