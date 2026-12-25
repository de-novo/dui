//! A valid entry dismisses the dialog. Only rejected input leaves
//! fields, failure states and localized messages on the screen.
use super::{Date, F, Found, Locale, at, flag, format, num};

pub fn date_in(input: &str, parts: &[F]) -> Option<Date> {
    let mut rest = input.trim();
    let (mut year, mut month, mut day) = (None, None, None);
    for part in parts {
        let kind = part.string("type")?;
        if kind == "literal" {
            rest = rest.strip_prefix(part.string("value")?)?;
            continue;
        }
        let size = rest.bytes().take_while(u8::is_ascii_digit).count();
        let value = rest.get(..size)?.parse::<i64>().ok()?;
        rest = &rest[size..];
        match kind {
            "year" => year = Some(value),
            "month" => month = Some(value),
            "day" => day = Some(value),
            _ => {}
        }
    }
    let (y, m, d) = (year?, month?, day?);
    let date = Date::civil(y, m, d);
    let actual = date.fields();
    (rest.is_empty() && y > 0 && actual.year == y && actual.month == m && actual.day == d)
        .then_some(date)
}

fn message(values: &F, key: &str, locale: &Locale) -> Option<F> {
    values
        .field(&format!("{key}Error"))
        .filter(|v| super::present(v))
        .cloned()
        .or_else(|| locale.label(values, "errors", key, None))
}

fn time(values: &F, locale: &Locale) -> Option<Found> {
    let mut out = Found::new();
    let long = flag(values, "is24Hour");
    let range = if long { 0..=23 } else { 1..=12 };
    let mut failed = false;
    for ((key, range), value) in [("hour", range), ("minute", 0..=59)]
        .into_iter()
        .zip(values.at("entered").items())
    {
        let s = value.text()?;
        if !s.bytes().all(|c| c.is_ascii_digit())
            || !s.parse::<i64>().is_ok_and(|v| range.contains(&v))
        {
            out.numbers.put(&format!("{key}-error"), num(1));
            failed = true
        }
        out.slot(key, s.to_owned())
    }
    if !failed {
        return None;
    }
    if let Some(m) = message(values, "time", locale) {
        out.slots.put("supporting-text", F::List(vec![m]))
    }
    Some(out)
}

pub fn check(rule: &F, v: &mut F, locale: &Locale) -> Option<Found> {
    let sort = rule.string("entered")?;
    let entered = v.at("entered").items();
    if entered.len() != if sort == "date" { 1 } else { 2 } {
        return None;
    }
    if sort == "time" {
        return time(v, locale);
    }
    let format = format::usual(rule.at("texts").at("text"), v);
    let writer = locale.date(Date(0), format);
    let dates = entered
        .iter()
        .map(|s| date_in(s.text()?, writer.at("parts").items()))
        .collect::<Vec<_>>();
    let mut out = Found::new();
    let mut errors = vec![];
    let mut failed = vec![];
    for d in &dates {
        let error = match d {
            None => message(v, "format", locale),
            Some(date)
                if at(v, "first").is_some_and(|a| *date < a)
                    || at(v, "last").is_some_and(|b| *date > b) =>
            {
                message(v, "outside", locale)
            }
            Some(_) => None,
        };
        failed.push(d.is_none() || error.is_some());
        errors.push(error)
    }
    if !failed.contains(&true) {
        if dates.len() < 2 || dates[0] <= dates[1] {
            return None;
        }
        failed[0] = true;
        errors[0] = message(v, "order", locale)
    }
    for (i, value) in entered.iter().enumerate() {
        let suffix = if i == 0 { "" } else { "-end" };
        out.slots
            .put(&format!("text{suffix}"), F::List(vec![value.clone()]));
        if failed[i] {
            out.numbers.put(&format!("error{suffix}"), num(1));
            if let Some(m) = &errors[i] {
                out.slots.put(
                    &format!("supporting-text{suffix}"),
                    F::List(vec![m.clone()]),
                )
            }
        }
    }
    if dates.len() == 2 {
        v.assign("selected", dates[0].map(Date::value).as_ref());
        v.assign("end", dates[1].map(Date::value).as_ref())
    }
    Some(out)
}
