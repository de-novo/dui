//! Select the Date constructor input before the host reads an instant.
//! UTC fields are deliberately allowed to overflow into the next month.
//! Text entered into a form uses the stricter locale::entered path.
use super::*;

fn fields(v: &F) -> Option<F> {
    let field = |key: &str, default: f64| match v.field(key) {
        Some(value) => value.number().filter(|n| n.fract() == 0.),
        None => Some(default),
    };
    let year = n(v, "year").filter(|y| y.fract() == 0.)?;
    let args = [
        year,
        field("month", 1.)? - 1.,
        field("day", 1.)?,
        field("hour", 0.)?,
        field("minute", 0.)?,
        field("second", 0.)?,
    ];
    Some(F::object([(
        "utc",
        F::List(args.into_iter().map(num).collect()),
    )]))
}

fn american(value: &str) -> Option<F> {
    let mut parts = value.split('/');
    let digits = |s: &str, min, max| -> Option<f64> {
        if (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) {
            s.parse().ok()
        } else {
            None
        }
    };
    let month = digits(parts.next()?, 1, 2)?;
    let day = digits(parts.next()?, 1, 2)?;
    let year = digits(parts.next()?, 4, 4)?;
    if parts.next().is_some() {
        return None;
    }
    fields(&F::object([
        ("year", num(year)),
        ("month", num(month)),
        ("day", num(day)),
    ]))
}

fn zoned(value: &str) -> bool {
    let bytes = value.as_bytes();
    value.ends_with('Z')
        || matches!(
            bytes,
            [
                ..,
                b'+' | b'-',
                b'0'..=b'9',
                b'0'..=b'9',
                b'0'..=b'9',
                b'0'..=b'9'
            ] | [
                ..,
                b'+' | b'-',
                b'0'..=b'9',
                b'0'..=b'9',
                b':',
                b'0'..=b'9',
                b'0'..=b'9'
            ]
        )
}

pub(super) fn input(v: &F) -> Option<F> {
    if let Some(value) = v.text() {
        if let Some(date) = american(value) {
            return Some(date);
        }
        let instant = zoned(value);
        let input = if !instant && value.contains('T') {
            text(&format!("{value}Z"))
        } else {
            v.clone()
        };
        return Some(F::object([("input", input), ("instant", F::Bool(instant))]));
    }
    if v.number().is_some() {
        return Some(F::object([
            ("input", v.clone()),
            ("instant", F::Bool(true)),
        ]));
    }
    fields(v)
}

pub(super) fn entered_texts(v: &F) -> Option<F> {
    match v {
        F::Text(_) => Some(slot(v.clone())),
        F::List(list) if !list.is_empty() && list.iter().all(|item| item.text().is_some()) => {
            Some(v.clone())
        }
        F::Null | F::Bool(_) | F::Number(_) | F::List(_) | F::Record(_) => None,
    }
}

pub(super) fn clock_request(v: &F) -> Option<F> {
    let rule = v.at("rule");
    let mut out = F::object([]);
    let read = |key: &str| rule.string(key).and_then(|name| v.at("args").field(name));
    let elapsed = rule.string("writes") == Some("elapsed");
    out.put("elapsed", F::Bool(elapsed));
    if !elapsed {
        let time = read("time");
        let absolute = yes(v, "numeric")
            || time
                .is_some_and(|value| value.number().is_some() || value.text().is_some_and(zoned));
        out.put("instant", F::Bool(absolute));
        out.put(
            "parse",
            F::Bool(read("zone").is_none_or(|value| value == &F::Null) || absolute),
        );
    }
    let names = rule
        .pairs()
        .iter()
        .filter(|(key, _)| key != "writes")
        .map(|(_, value)| value.clone())
        .collect();
    out.put("remove", F::List(names));
    Some(out)
}

pub(super) fn clock_text(v: &F) -> Option<F> {
    let kind = v.string("name")?;
    if let Some(reason) = v.string("reason") {
        return Some(F::object([(
            "unknown",
            text(&format!("The text of {kind} depends on {reason}")),
        )]));
    }
    if let Some(word) = v.string("text") {
        return Some(F::object([(
            "text",
            text(&if yes(v, "plain") {
                word.replace('\u{202f}', " ")
            } else {
                word.to_owned()
            }),
        )]));
    }
    if yes(v, "pattern") {
        return Some(F::object([(
            "unknown",
            text(&format!(
                "The text of {kind} depends on the name of the time zone"
            )),
        )]));
    }
    Some(F::object([]))
}

pub(super) fn entry_request(v: &F) -> Option<F> {
    let kind = v.string("sort")?;
    if n(v, "length")? != if kind == "date" { 1. } else { 2. } {
        return None;
    }
    if kind == "time" {
        let result = presentation::entry(&F::object([
            ("time", v.at("entered").clone()),
            ("is24Hour", v.at("is24Hour").clone()),
        ]))?;
        if result.items().iter().all(|one| one == &F::Bool(true)) {
            return None;
        }
        return Some(F::object([("time", result)]));
    }
    Some(F::object([("dates", F::Bool(true))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_instants_take_the_selected_zone() {
        for s in [
            "2024-11-03T01:30-0400",
            "2024-11-03T01:30-04:00",
            "2024-11-03T01:30Z",
        ] {
            let plan = input(&text(s)).expect("plan");
            assert!(yes(&plan, "instant"));
            assert_eq!(plan.string("input"), Some(s));
        }
        let local = input(&text("2024-03-10T02:30")).expect("fields");
        assert!(!yes(&local, "instant"));
        assert_eq!(local.string("input"), Some("2024-03-10T02:30Z"));
        assert!(yes(&input(&num(0.)).expect("epoch"), "instant"));
    }
    #[test]
    fn utc_arguments_preserve_overflow_and_years_below_one_hundred() {
        assert_eq!(
            input(&text("2/29/1900")),
            fields(&F::object([
                ("year", num(1900.)),
                ("month", num(2.)),
                ("day", num(29.))
            ]))
        );
        let plan = input(&text("01/1/0001")).expect("plan");
        assert_eq!(
            plan.at("utc").items(),
            [num(1.), num(0.), num(1.), num(0.), num(0.), num(0.)]
        );
        assert!(input(&F::object([("year", num(2026.)), ("month", F::Null)])).is_none());
    }
}

#[test]
fn invalid_numbers_are_still_instant_arguments() {
    // JSON transports both Infinity and NaN as null.
    let input: F = serde_json::from_str(
        r#"{"rule":{"time":"t","zone":"z"},"args":{"t":null,"z":"UTC"},"numeric":true}"#,
    )
    .expect("input");
    assert!(yes(&clock_request(&input).expect("plan"), "instant"));
}
