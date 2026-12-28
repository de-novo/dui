//! Return ordinary digits immediately. Localized numbers and date strings
//! require Intl, so describe their format once for the entire column.
use super::*;

pub(super) fn places(v: &F) -> Option<F> {
    let format = v.field("format")?;
    let mut out = F::object([]);
    for (at, name) in v
        .at("types")
        .items()
        .iter()
        .filter_map(F::text)
        .filter(|name| format.field(name).is_some())
        .enumerate()
    {
        out.put(&format!("{name}-place"), index(at)?);
    }
    Some(out)
}

fn pattern(template: &str) -> F {
    for (at, _) in template.match_indices('{') {
        let rest = &template[at + 1..];
        let (digits, len) = match rest.as_bytes() {
            [b'}', ..] => (1, 1),
            [b @ b'0'..=b'9', b'}', ..] => (b - b'0', 2),
            _ => continue,
        };
        return F::object([
            ("prefix", text(&template[..at])),
            ("digits", num(f64::from(digits))),
            ("suffix", text(&rest[len..])),
        ]);
    }
    F::object([("literal", text(template))])
}
pub(super) fn year(v: &F) -> Option<F> {
    Some(pattern(v.string("year").unwrap_or("{}")))
}

pub(super) fn present(v: &F) -> Option<F> {
    let source = wheels::columns(v)?;
    let mut plan = F::object([]);
    let mut slots = F::object([]);
    let forms = v.at("forms");
    let alone = !v.at("columns").has("day");
    for (key, values) in source.at("slots").pairs() {
        let column = v.at("columns").at(key);
        let kind = column.string("of").unwrap_or(key);
        let mut style = F::object([]);
        let mut rows = values.clone();
        let localized = forms.is_object();
        if let Some(format) = column.field("format") {
            style.put("format", format.clone());
            if !localized && let Some(join) = column.field("join") {
                style.put("join", join.clone());
            }
            if !yes(column, "fixed") {
                style.put("widest", text(&format!("{key}-widest")));
            }
        }
        match kind {
            "date" => {
                style.put("date", F::Bool(true));
            }
            "month" => {
                let months = if alone {
                    forms.field("monthsAlone").filter(|a| *a != &F::Null)
                } else {
                    None
                }
                .or_else(|| forms.field("months"));
                if let Some(words) = months {
                    style.put("months", words.clone());
                    style.put("capital", F::Bool(alone));
                }
            }
            "period" => {
                let periods = v.at("periods").items();
                rows = F::List(
                    values
                        .items()
                        .iter()
                        .map(|n| {
                            let at = usize::from(n.number() == Some(1.));
                            periods
                                .get(at)
                                .cloned()
                                .unwrap_or_else(|| text(["AM", "PM"][at]))
                        })
                        .collect(),
                );
            }
            _ => {
                let digits = match kind {
                    "hour" if localized => 2.,
                    "hour" if !yes(v, "is24Hour") => 1.,
                    "year" => 1.,
                    _ => n(column, "digits").unwrap_or(1.),
                };
                if localized {
                    let format = if matches!(kind, "day" | "year") {
                        pattern(forms.string(kind).unwrap_or("{}"))
                    } else {
                        F::object([("digits", num(digits))])
                    };
                    style.put("number", format);
                } else if digits > 255. {
                    // Keep oversized strings out of the Wasm transfer buffer.
                    // V8 enforces its own maximum string length at padStart.
                    style.put("pad", num(digits));
                } else {
                    rows = F::List(
                        values
                            .items()
                            .iter()
                            .map(|n| padded(n.number().unwrap_or_default(), digits as usize))
                            .collect(),
                    );
                }
            }
        }
        slots.put(key, rows);
        plan.put(key, style);
    }
    Some(F::object([
        ("slots", slots),
        ("numbers", source.at("numbers").clone()),
        ("styles", plan),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_first_single_digit_placeholder_is_substituted() {
        let form = pattern("year {2} ({})");
        assert_eq!(form.string("prefix"), Some("year "));
        assert_eq!(form.string("suffix"), Some(" ({})"));
        assert_eq!(n(&form, "digits"), Some(2.));
        assert_eq!(pattern("year {12}").string("literal"), Some("year {12}"));
    }
}
